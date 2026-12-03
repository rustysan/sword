use crate::{Error, cache::Cache};
use minijinja::{AutoEscape, Environment, UndefinedBehavior, Value};
use serde::Serialize;
use std::sync::Arc;

/// What to render: one template, and optionally only one of its fragments.
pub(crate) struct Job<'a> {
    pub name: &'a str,
    pub source: &'a str,
    pub root_path: Option<std::path::PathBuf>,
    /// View data names whose string values are trusted markup.
    pub trusted: &'a [String],
    /// Return only this `@fragment` instead of the whole page.
    pub fragment: Option<&'a str>,
    /// The environment, session and context of the host application.
    pub host: Arc<dyn crate::host::Host>,
    /// Whether `@dump` may run in this render.
    pub dump: bool,
}

pub(crate) fn render(
    job: Job<'_>,
    data: &impl Serialize,
    roots: &[std::path::PathBuf],
    cache: Arc<Cache>,
) -> Result<String, Error> {
    let roots = roots.to_vec();
    render_with_loader(job, data, cache, move |name| {
        if !crate::valid_name(name) {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "invalid template name",
            ));
        }
        let relative = format!("{}.sword.html", name.replace('.', "/"));
        for root in &roots {
            let path = root.join(&relative);
            match std::fs::read_to_string(&path) {
                Ok(source) => {
                    return Ok(Some(TemplateSource {
                        text: source,
                        path: Some(path),
                    }));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(minijinja::Error::new(
                        minijinja::ErrorKind::InvalidOperation,
                        e.to_string(),
                    ));
                }
            }
        }
        Ok(None)
    })
}

pub(crate) fn render_with_loader(
    job: Job<'_>,
    data: &impl Serialize,
    cache: Arc<Cache>,
    loader: impl Fn(&str) -> Result<Option<TemplateSource>, minijinja::Error> + Send + Sync + 'static,
) -> Result<String, Error> {
    use std::sync::{Arc, Mutex};
    let Job {
        name,
        source,
        root_path,
        trusted,
        fragment,
        host,
        dump,
    } = job;
    struct Runtime {
        active: Vec<Frame>,
        failure: Option<Error>,
        maps: std::collections::HashMap<String, MappedTemplate>,
        stacks: std::collections::HashMap<String, Vec<(usize, String)>>,
        sections: std::collections::HashMap<String, String>,
        fragments: std::collections::HashMap<String, String>,
        once: std::collections::HashSet<(String, usize)>,
        once_keys: std::collections::HashSet<String>,
        prepends: std::collections::HashMap<String, Vec<(usize, String)>>,
        /// Per-render token that makes `@parent` markers unforgeable by view data.
        parent_token: u64,
    }
    let loader = Arc::new(loader);
    let translated = cache
        .translation(name, root_path.as_deref(), source)
        .map_err(|error| annotate_syntax_path(error, root_path.as_deref()))?;
    let cache_path = root_path.clone();
    let mut maps = std::collections::HashMap::new();
    maps.insert(
        name.to_owned(),
        MappedTemplate {
            text: translated.text.clone(),
            map: translated.map.clone(),
            path: root_path,
        },
    );
    let state = Arc::new(Mutex::new(Runtime {
        active: vec![Frame {
            name: name.to_owned(),
            caller: None,
        }],
        failure: None,
        maps,
        stacks: Default::default(),
        sections: Default::default(),
        fragments: Default::default(),
        once: Default::default(),
        once_keys: Default::default(),
        prepends: Default::default(),
        parent_token: {
            use std::hash::{BuildHasher, Hasher};
            std::collections::hash_map::RandomState::new()
                .build_hasher()
                .finish()
        },
    }));
    let mut env = if let Some(env) = cache.root_env(name, cache_path.as_deref(), source) {
        env
    } else {
        let mut env = Environment::new();
        env.set_auto_escape_callback(|_| AutoEscape::Html);
        env.set_debug(true);
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        env.set_keep_trailing_newline(true);
        env.set_recursion_limit(1024);
        env.add_template_owned(name.to_owned(), translated.text.clone())
            .map_err(|error| {
                let runtime = state.lock().unwrap_or_else(|e| e.into_inner());
                map_backend_error(&error, name, &runtime.maps, &runtime.active)
            })?;
        cache.store_root(name, cache_path.as_deref(), source, &env);
        env
    };
    env.add_function("__sword_render_attributes", render_attributes);
    env.add_function("__sword_require", require_value);
    env.add_function("__sword_csrf_token", csrf_token);
    env.add_function("__sword_each", each_pairs);
    let typed = cache.components();
    let named = Arc::clone(&typed);
    env.add_function(
        "__sword_component_name",
        move |value: Value| -> Result<String, minijinja::Error> {
            let view = component_name(value)?;
            let tag = view.strip_prefix("components.").unwrap_or(&view);
            if named.get(tag).is_some() {
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    format!(
                        "<x-{tag}> is a typed component; name it literally, as in component=\"{tag}\""
                    ),
                ));
            }
            Ok(view)
        },
    );
    env.add_function(
        "__sword_typed",
        move |name: String, given: Value| -> Result<Value, minijinja::Error> {
            typed.build(&name, given)
        },
    );
    env.add_function("__sword_loop_meta", loop_meta);
    env.add_function("__sword_aware_chain", aware_chain);
    env.add_function("__sword_aware_get", aware_get);
    env.add_function("__sword_none_exist", none_exist);
    let environment = Arc::clone(&host);
    env.add_function(
        "__sword_env",
        move |patterns: minijinja::value::Rest<Value>| -> Result<bool, minijinja::Error> {
            environment_matches(environment.environment(), &patterns)
        },
    );
    let session_host = Arc::clone(&host);
    env.add_function(
        "__sword_session",
        move |key: String| -> Result<Value, minijinja::Error> {
            host_value(session_host.session(&key))
        },
    );
    let context_host = Arc::clone(&host);
    env.add_function(
        "__sword_context",
        move |key: String| -> Result<Value, minijinja::Error> {
            host_value(context_host.context(&key))
        },
    );
    let vite_host = Arc::clone(&host);
    env.add_function(
        "__sword_vite",
        move |entries: Value| -> Result<Value, minijinja::Error> {
            let entries = match entries.as_str() {
                Some(entry) => vec![entry.to_owned()],
                None => entries
                    .try_iter()
                    .ok()
                    .and_then(|items| {
                        items
                            .map(|item| item.as_str().map(str::to_owned))
                            .collect::<Option<Vec<_>>>()
                    })
                    .ok_or_else(|| {
                        auth_error("@vite expects an entry path or a list of entry paths")
                    })?,
            };
            let tags = vite_host
                .vite(&entries)
                .map_err(|message| auth_error(&message))?;
            Ok(Value::from_safe_string(tags))
        },
    );
    let refresh_host = Arc::clone(&host);
    env.add_function(
        "__sword_vite_refresh",
        move || -> Result<Value, minijinja::Error> {
            let markup = refresh_host
                .vite_react_refresh()
                .map_err(|message| auth_error(&message))?;
            Ok(Value::from_safe_string(markup))
        },
    );
    env.add_function("__sword_dump_enabled", move || dump);
    #[cfg(feature = "dump")]
    env.add_function(
        "__sword_dump",
        |value: Value, allowed: Option<Vec<String>>| -> String {
            crate::dump::render(&value, &allowed.unwrap_or_default())
        },
    );
    env.add_function("__sword_auth_check", auth_check);
    env.add_function("__sword_can", can);
    env.add_function("__sword_can_any", can_any);
    let existing = Arc::clone(&loader);
    env.add_function(
        "__sword_exists",
        move |view: String| -> Result<bool, minijinja::Error> { Ok((*existing)(&view)?.is_some()) },
    );
    env.add_global(
        "errors",
        Value::from_iter(std::iter::empty::<(String, Value)>()),
    );
    env.add_global(
        "form_errors",
        Value::from_iter(std::iter::empty::<(String, Value)>()),
    );
    fn lock_state<T>(state: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, minijinja::Error> {
        state.lock().map_err(|_| {
            minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "template state unavailable",
            )
        })
    }
    let setting_section = Arc::clone(&state);
    env.add_function(
        "__sword_section",
        move |name: String, content: String, mode: String| -> Result<String, minijinja::Error> {
            let mut state = lock_state(&setting_section)?;
            let marker = parent_marker(state.parent_token, &name);
            let merged = match (state.sections.get(&name), mode.as_str()) {
                (Some(existing), "stop") => existing.replace(&marker, &content),
                (Some(existing), "append") => format!("{existing}{content}"),
                _ => content,
            };
            state.sections.insert(name, merged);
            Ok(String::new())
        },
    );
    let yielding_section = Arc::clone(&state);
    env.add_function(
        "__sword_yield",
        move |name: String, default: Option<Value>| -> Result<Value, minijinja::Error> {
            let state = lock_state(&yielding_section)?;
            let marker = parent_marker(state.parent_token, &name);
            Ok(match state.sections.get(&name) {
                // An unresolved `@parent` has nothing above it to show.
                Some(content) => Value::from_safe_string(content.replace(&marker, "")),
                // The default is escaped when it is printed, like Blade's `e($default)`.
                None => default.unwrap_or_else(|| Value::from("")),
            })
        },
    );
    let parent_state = Arc::clone(&state);
    env.add_function(
        "__sword_parent",
        move |name: String| -> Result<Value, minijinja::Error> {
            let state = lock_state(&parent_state)?;
            Ok(Value::from_safe_string(parent_marker(
                state.parent_token,
                &name,
            )))
        },
    );
    let has_state = Arc::clone(&state);
    env.add_function(
        "__sword_has_section",
        move |name: String| -> Result<bool, minijinja::Error> {
            let state = lock_state(&has_state)?;
            let marker = parent_marker(state.parent_token, &name);
            Ok(state
                .sections
                .get(&name)
                .is_some_and(|content| !content.replace(&marker, "").trim().is_empty()))
        },
    );
    // Blade groups stack content by render depth: a view nested deeper pushes into its
    // own group, and groups print in the order they were first used.
    fn render_depth(state: &Runtime, current: &str) -> usize {
        let mut depth = 1;
        let mut index = state.active.iter().rposition(|frame| frame.name == current);
        while let Some(at) = index {
            let Some((caller, _, _)) = state.active[at].caller.as_ref() else {
                break;
            };
            index = state.active[..at]
                .iter()
                .rposition(|frame| &frame.name == caller);
            if index.is_some() {
                depth += 1;
            }
        }
        depth
    }
    let capturing = Arc::clone(&state);
    env.add_function(
        "__sword_fragment",
        move |name: String, content: String| -> Result<Value, minijinja::Error> {
            // The fragment also stays in the page. A repeated name keeps the last capture.
            lock_state(&capturing)?
                .fragments
                .insert(name, content.clone());
            Ok(Value::from_safe_string(content))
        },
    );
    let pushing = Arc::clone(&state);
    env.add_function(
        "__sword_push",
        move |current: &minijinja::State<'_, '_>,
              name: String,
              content: String|
              -> Result<String, minijinja::Error> {
            let mut state = lock_state(&pushing)?;
            let depth = render_depth(&state, current.name());
            let groups = state.stacks.entry(name).or_default();
            if let Some((_, existing)) = groups.iter_mut().find(|(level, _)| *level == depth) {
                existing.push_str(&content);
            } else {
                groups.push((depth, content));
            }
            Ok(String::new())
        },
    );
    let prepending = Arc::clone(&state);
    env.add_function(
        "__sword_prepend",
        move |current: &minijinja::State<'_, '_>,
              name: String,
              content: String|
              -> Result<String, minijinja::Error> {
            let mut state = lock_state(&prepending)?;
            let depth = render_depth(&state, current.name());
            let groups = state.prepends.entry(name).or_default();
            if let Some((_, existing)) = groups.iter_mut().find(|(level, _)| *level == depth) {
                existing.insert_str(0, &content);
            } else {
                groups.push((depth, content));
            }
            Ok(String::new())
        },
    );
    let stacking = Arc::clone(&state);
    env.add_function(
        "__sword_stack",
        move |name: String, default: Option<String>| -> Result<Value, minijinja::Error> {
            let state = lock_state(&stacking)?;
            let pushed = state.stacks.get(&name);
            let prepended = state.prepends.get(&name);
            if pushed.is_none() && prepended.is_none() {
                // The default is template text written by the author, printed raw as in Blade.
                return Ok(Value::from_safe_string(default.unwrap_or_default()));
            }
            // Prepended groups print newest first, then the pushed groups in order.
            let mut output = String::new();
            for (_, content) in prepended.into_iter().flatten().rev() {
                output.push_str(content);
            }
            for (_, content) in pushed.into_iter().flatten() {
                output.push_str(content);
            }
            Ok(Value::from_safe_string(output))
        },
    );
    let keyed_once = Arc::clone(&state);
    env.add_function(
        "__sword_once_key",
        move |key: String| -> Result<bool, minijinja::Error> {
            Ok(lock_state(&keyed_once)?.once_keys.insert(key))
        },
    );
    let once = Arc::clone(&state);
    env.add_function(
        "__sword_once",
        move |current: &minijinja::State<'_, '_>,
              offset: usize|
              -> Result<bool, minijinja::Error> {
            let mut state = once.lock().map_err(|_| {
                minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "template state unavailable",
                )
            })?;
            Ok(state.once.insert((current.name().to_owned(), offset)))
        },
    );
    let entering = Arc::clone(&state);
    env.add_function(
        "__sword_enter",
        move |current: &minijinja::State<'_, '_>,
              dependency: String,
              line: usize,
              column: usize|
              -> Result<usize, minijinja::Error> {
            let mut state = entering.lock().map_err(|_| {
                minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "template state unavailable",
                )
            })?;
            let failure = if let Some(start) = state
                .active
                .iter()
                .position(|current| current.name == dependency)
            {
                let mut cycle = state.active[start..]
                    .iter()
                    .map(|frame| frame.name.clone())
                    .collect::<Vec<_>>();
                cycle.push(dependency.clone());
                Some(Error::Cycle(cycle.join(" -> ")))
            } else if state.active.len() >= 64 {
                Some(Error::DependencyDepth(dependency.clone()))
            } else {
                None
            };
            if let Some(failure) = failure {
                let message = failure.to_string();
                state.failure = Some(failure);
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    message,
                ));
            }
            let depth = state.active.len();
            state.active.push(Frame {
                name: dependency,
                caller: Some((current.name().to_owned(), line, column)),
            });
            Ok(depth)
        },
    );
    let leaving = Arc::clone(&state);
    env.add_function(
        "__sword_exit",
        move |depth: usize| -> Result<String, minijinja::Error> {
            let mut state = leaving.lock().map_err(|_| {
                minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "template state unavailable",
                )
            })?;
            state.active.truncate(depth);
            Ok(String::new())
        },
    );
    let loading = Arc::clone(&state);
    let dependency_cache = Arc::clone(&cache);
    env.set_loader(move |name| {
        let loaded = (*loader)(name)?;
        tracing::debug!(
            view = name,
            found = loaded.is_some(),
            "sword dependency lookup"
        );
        match loaded {
            Some(source) => {
                match dependency_cache.translation(name, source.path.as_deref(), &source.text) {
                    Ok(translated) => {
                        if let Ok(mut state) = loading.lock() {
                            state.maps.insert(
                                name.to_owned(),
                                MappedTemplate {
                                    text: translated.text.clone(),
                                    map: translated.map.clone(),
                                    path: source.path,
                                },
                            );
                        }
                        Ok(Some(translated.text.clone()))
                    }
                    Err(error) => {
                        let error = annotate_syntax_path(error, source.path.as_deref());
                        let message = error.to_string();
                        if let Ok(mut state) = loading.lock() {
                            state.failure = Some(error);
                        }
                        Err(minijinja::Error::new(
                            minijinja::ErrorKind::SyntaxError,
                            message,
                        ))
                    }
                }
            }
            None => {
                if let Ok(mut state) = loading.lock() {
                    state.failure = Some(Error::NotFound(name.to_owned()));
                }
                Ok(None)
            }
        }
    });
    let fail = |e: minijinja::Error| {
        if let Ok(mut state) = state.lock() {
            let mapped = map_backend_error(&e, name, &state.maps, &state.active);
            if let Some(mut error) = state.failure.take() {
                if let Error::Syntax { message, .. } = &mut error
                    && let Error::Render {
                        message: backend_message,
                        ..
                    }
                    | Error::RenderUnlocated {
                        message: backend_message,
                        ..
                    } = &mapped
                    && let Some((_, callers)) = backend_message.split_once("\n  called from ")
                {
                    message.push_str("\n  called from ");
                    message.push_str(callers);
                }
                return error;
            }
            return mapped;
        }
        Error::RenderUnlocated {
            template: e.name().unwrap_or(name).into(),
            message: e.kind().to_string(),
        }
    };
    let mut data = serde_json::to_value(data)?;
    // Reserved names belong to the translated template and its helpers; caller data
    // must not shadow them. `__sword_csrf` is the one reserved value supplied as data.
    if let Some(map) = data.as_object_mut() {
        map.retain(|key, _| key == "__sword_csrf" || !key.starts_with("__sword_"));
    }
    let data = top_level_value(data, trusted)?;
    let page = env
        .get_template(name)
        .map_err(&fail)?
        .render(data)
        .map_err(&fail)?;
    let Some(wanted) = fragment else {
        return Ok(page);
    };
    let captured = state
        .lock()
        .ok()
        .and_then(|mut state| state.fragments.remove(wanted));
    captured.ok_or_else(|| Error::FragmentNotFound {
        template: name.to_owned(),
        fragment: wanted.to_owned(),
    })
}

fn annotate_syntax_path(mut error: Error, path: Option<&std::path::Path>) -> Error {
    if let (
        Error::Syntax {
            line,
            column,
            message,
            ..
        },
        Some(path),
    ) = (&mut error, path)
    {
        message.push_str(&format!("\n  source: {}:{line}:{column}", path.display()));
    }
    error
}

struct Frame {
    name: String,
    caller: Option<(String, usize, usize)>,
}

pub(crate) struct TemplateSource {
    pub text: String,
    pub path: Option<std::path::PathBuf>,
}

struct MappedTemplate {
    text: String,
    map: crate::source_map::SourceMap,
    path: Option<std::path::PathBuf>,
}

fn map_backend_error(
    error: &minijinja::Error,
    fallback: &str,
    maps: &std::collections::HashMap<String, MappedTemplate>,
    active: &[Frame],
) -> Error {
    let mut chain = Vec::new();
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(err) = current {
        if let Some(err) = err.downcast_ref::<minijinja::Error>() {
            chain.push(err);
        }
        current = err.source();
    }
    let index = chain
        .iter()
        .rposition(|err| err.name().is_some())
        .unwrap_or(0);
    let primary = chain[index];
    let template = primary.name().unwrap_or(fallback);
    let location = maps.get(template).and_then(|source| {
        source
            .map
            .locate(&source.text, primary.range(), primary.line())
    });
    let mut message = primary.kind().to_string();
    if let Some(detail) = primary.detail() {
        message.push_str(": ");
        message.push_str(detail);
    }
    if let Some(column) = location.and_then(|loc| loc.column) {
        message.push_str(&format!(" (column {column})"));
    }
    if let Some(path) = maps.get(template).and_then(|source| source.path.as_ref()) {
        message.push_str(&format!("\n  source: {}", path.display()));
        if let Some(location) = location {
            message.push_str(&format!(":{}", location.line));
            if let Some(column) = location.column {
                message.push_str(&format!(":{column}"));
            }
        }
    }
    if let (Some(source), Some(location)) = (maps.get(template), location)
        && let Some((slot_line, slot_column)) = source.map.component_call(location.offset)
    {
        let display = source
            .path
            .as_ref()
            .map_or_else(|| template.to_owned(), |path| path.display().to_string());
        message.push_str(&format!(
            "\n  component slot in {display}:{slot_line}:{slot_column}"
        ));
    }
    let mut callsites = Vec::new();
    for (name, line, column) in active
        .iter()
        .rev()
        .filter_map(|frame| frame.caller.as_ref())
    {
        if !callsites.contains(&(name.clone(), *line)) {
            let display = maps
                .get(name)
                .and_then(|source| source.path.as_ref())
                .map_or_else(|| name.to_owned(), |path| path.display().to_string());
            message.push_str(&format!("\n  called from {display}:{line}:{column}"));
            callsites.push((name.clone(), *line));
        }
    }
    for caller in chain[..index].iter().rev() {
        if let Some(name) = caller.name()
            && let Some(source) = maps.get(name)
        {
            let Some(loc) = source
                .map
                .locate(&source.text, caller.range(), caller.line())
            else {
                continue;
            };
            if callsites.contains(&(name.to_owned(), loc.line)) {
                continue;
            }
            message.push_str(&format!("\n  called from {name}:{}", loc.line));
            if let Some(column) = loc.column {
                message.push_str(&format!(":{column}"));
            }
            callsites.push((name.to_owned(), loc.line));
        }
    }
    if let Some(location) = location {
        Error::Render {
            template: template.to_owned(),
            line: location.line,
            message,
        }
    } else {
        Error::RenderUnlocated {
            template: template.to_owned(),
            message,
        }
    }
}

/// Convert render data. Top-level string values named in `trusted` are markup the host
/// marked as safe, so they are displayed without escaping.
fn top_level_value(data: serde_json::Value, trusted: &[String]) -> Result<Value, Error> {
    let serde_json::Value::Object(map) = data else {
        return to_value(data);
    };
    let entries = map
        .into_iter()
        .map(|(key, value)| match value {
            serde_json::Value::String(markup) if trusted.contains(&key) => {
                Ok((key, Value::from_safe_string(markup)))
            }
            other => Ok((key, to_value(other)?)),
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(Value::from_iter(entries))
}

fn csrf_token(value: Value) -> Result<Value, minijinja::Error> {
    if value.is_undefined() {
        Err(minijinja::Error::new(
            minijinja::ErrorKind::InvalidOperation,
            "@csrf needs a session token: render through a route with a session, or supply `__sword_csrf` when rendering standalone",
        ))
    } else {
        Ok(value)
    }
}

/// Resolve the value of `<x-dynamic-component :component="...">` to a view name.
///
/// Only components can be chosen: the name is a string of dotted identifier parts and is
/// always placed under `components.`, so view data cannot reach other views.
fn component_name(value: Value) -> Result<String, minijinja::Error> {
    let invalid = |message: &str| {
        minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, message.to_owned())
    };
    let name = value
        .as_str()
        .ok_or_else(|| invalid("dynamic component name must be a string"))?;
    if !crate::valid_name(name) {
        return Err(invalid(
            "dynamic component name may only contain letters, digits, `_`, `-` and `.` between names",
        ));
    }
    Ok(format!("components.{name}"))
}

/// The props passed to each enclosing component, nearest first, for `@aware`.
fn aware_chain(own: Value, outer: Value) -> Result<Value, minijinja::Error> {
    let mut chain = vec![own];
    if !outer.is_none() && !outer.is_undefined() {
        chain.extend(outer.try_iter()?);
    }
    Ok(Value::from(chain))
}

/// The nearest enclosing component's value for `key`, or undefined.
fn aware_get(chain: Value, key: String) -> Result<Value, minijinja::Error> {
    if chain.is_none() || chain.is_undefined() {
        return Ok(Value::UNDEFINED);
    }
    for props in chain.try_iter()? {
        if let Ok(value) = props.get_item(&Value::from(key.as_str()))
            && !value.is_undefined()
        {
            return Ok(value);
        }
    }
    Ok(Value::UNDEFINED)
}

/// Blade's `$loop` for one iteration: zero-based `index`, one-based `iteration`,
/// `remaining`, `count`, `first`, `last`, `even`, `odd`, `depth` and `parent`.
#[derive(Debug)]
struct LoopMeta {
    index0: usize,
    count: Option<usize>,
    last: bool,
    depth: usize,
    parent: Value,
}

impl minijinja::value::Object for LoopMeta {
    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let iteration = self.index0 + 1;
        Some(match key.as_str()? {
            "index" => Value::from(self.index0),
            "iteration" => Value::from(iteration),
            "first" => Value::from(self.index0 == 0),
            "last" => Value::from(self.last),
            "odd" => Value::from(!iteration.is_multiple_of(2)),
            "even" => Value::from(iteration.is_multiple_of(2)),
            "count" => self.count.map_or(Value::from(()), Value::from),
            "remaining" => self
                .count
                .map_or(Value::from(()), |count| Value::from(count - iteration)),
            "depth" => Value::from(self.depth),
            "parent" => self.parent.clone(),
            _ => return None,
        })
    }

    fn enumerate(self: &Arc<Self>) -> minijinja::value::Enumerator {
        minijinja::value::Enumerator::Str(&[
            "index",
            "iteration",
            "remaining",
            "count",
            "first",
            "last",
            "even",
            "odd",
            "depth",
            "parent",
        ])
    }
}

fn loop_meta(current: Value, parent: Value) -> Result<Value, minijinja::Error> {
    let number = |name: &str| {
        current
            .get_attr(name)
            .ok()
            .and_then(|value| usize::try_from(value).ok())
    };
    let depth = if parent.is_none() || parent.is_undefined() {
        1
    } else {
        parent
            .get_attr("depth")
            .ok()
            .and_then(|value| usize::try_from(value).ok())
            .map_or(1, |depth| depth + 1)
    };
    Ok(Value::from_object(LoopMeta {
        index0: number("index0").unwrap_or(0),
        count: number("length"),
        last: current.get_attr("last").is_ok_and(|value| value.is_true()),
        depth,
        parent: if parent.is_undefined() {
            Value::from(())
        } else {
            parent
        },
    }))
}

fn parent_marker(token: u64, section: &str) -> String {
    format!("\u{e000}sword-parent:{token:x}:{section}\u{e001}")
}

/// `@each` input as `(key, value)` pairs: positions for a sequence, keys for a map.
fn each_pairs(value: Value) -> Result<Vec<Value>, minijinja::Error> {
    use minijinja::value::ValueKind;
    match value.kind() {
        ValueKind::Seq | ValueKind::Iterable => Ok(value
            .try_iter()?
            .enumerate()
            .map(|(index, item)| Value::from(vec![Value::from(index), item]))
            .collect()),
        ValueKind::Map => {
            let mut pairs = Vec::new();
            for key in value.try_iter()? {
                let item = value.get_item(&key)?;
                pairs.push(Value::from(vec![key, item]));
            }
            Ok(pairs)
        }
        _ => Err(minijinja::Error::new(
            minijinja::ErrorKind::InvalidOperation,
            "@each needs a sequence or a map",
        )),
    }
}

fn none_exist(views: String) -> Result<String, minijinja::Error> {
    Err(minijinja::Error::new(
        minijinja::ErrorKind::InvalidOperation,
        format!("none of the views exist: {views}"),
    ))
}

fn require_value(value: Value) -> Result<Value, minijinja::Error> {
    if value.is_undefined() {
        Err(minijinja::Error::new(
            minijinja::ErrorKind::UndefinedError,
            "undefined value in bound component prop",
        ))
    } else {
        Ok(value)
    }
}

fn render_attributes(
    supplied: Value,
    declared: Value,
    defaults: Value,
) -> Result<Value, minijinja::Error> {
    fn pairs(value: &Value) -> Result<Vec<(String, Value)>, minijinja::Error> {
        value
            .try_iter()?
            .map(|key| Ok((key.to_string(), value.get_item(&key)?)))
            .collect()
    }
    let declared = declared
        .try_iter()?
        .map(|key| key.to_string())
        .collect::<Vec<_>>();
    let mut defaults = pairs(&defaults)?;
    for (name, value) in pairs(&supplied)? {
        if declared.contains(&name) {
            continue;
        }
        if let Some((_, existing)) = defaults.iter_mut().find(|(key, _)| key == &name) {
            if name == "class" && !existing.is_none() {
                *existing = Value::from(format!("{} {}", existing, value));
            } else {
                *existing = value;
            }
        } else {
            defaults.push((name, value));
        }
    }
    let mut output = String::new();
    for (name, value) in defaults {
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "invalid attribute name",
            ));
        }
        if value.is_none()
            || (value.kind() == minijinja::value::ValueKind::Bool && !value.is_true())
        {
            continue;
        }
        if !output.is_empty() {
            output.push(' ');
        }
        output.push_str(&name);
        if value.kind() == minijinja::value::ValueKind::Bool {
            continue;
        }
        output.push_str("=\"");
        for c in value.to_string().chars() {
            match c {
                '&' => output.push_str("&amp;"),
                '<' => output.push_str("&lt;"),
                '>' => output.push_str("&gt;"),
                '"' => output.push_str("&quot;"),
                '\'' => output.push_str("&#39;"),
                _ => output.push(c),
            }
        }
        output.push('"');
    }
    Ok(Value::from_safe_string(output))
}

fn to_value(value: serde_json::Value) -> Result<Value, Error> {
    Ok(match value {
        serde_json::Value::Null => Value::from(()),
        serde_json::Value::Bool(v) => Value::from(v),
        serde_json::Value::Number(v) => {
            if let Some(n) = v.as_i64() {
                Value::from(n)
            } else if let Some(n) = v.as_u64() {
                Value::from(n)
            } else if let Some(n) = v.as_f64().filter(|n| n.is_finite()) {
                Value::from(n)
            } else {
                return Err(Error::Number(v.to_string()));
            }
        }
        serde_json::Value::String(v) => Value::from(v),
        serde_json::Value::Array(v) => {
            Value::from_iter(v.into_iter().map(to_value).collect::<Result<Vec<_>, _>>()?)
        }
        serde_json::Value::Object(v) => Value::from_iter(
            v.into_iter()
                .map(|(k, v)| Ok((k, to_value(v)?)))
                .collect::<Result<Vec<_>, Error>>()?,
        ),
    })
}

/// `@env` and `@production`: does the environment match any pattern? A pattern is a name,
/// possibly with `*` wildcards, and patterns may be given as strings or lists of strings.
fn environment_matches(current: &str, patterns: &[Value]) -> Result<bool, minijinja::Error> {
    let mut matched = false;
    for pattern in patterns {
        let items = match pattern.as_str() {
            Some(text) => vec![text.to_owned()],
            None => pattern
                .try_iter()
                .ok()
                .and_then(|items| {
                    items
                        .map(|item| item.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                })
                .ok_or_else(|| auth_error("@env expects environment names or lists of names"))?,
        };
        matched |= items.iter().any(|item| wildcard(item, current));
    }
    Ok(matched)
}

/// Match `text` against a pattern whose only special character is `*`.
fn wildcard(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !text.starts_with(first) || text.len() < first.len() + last.len() || !text.ends_with(last) {
        return false;
    }
    let mut rest = &text[first.len()..text.len() - last.len()];
    for middle in &parts[1..parts.len() - 1] {
        match rest.find(middle) {
            Some(at) => rest = &rest[at + middle.len()..],
            None => return false,
        }
    }
    true
}

/// A session or context value, or undefined when it is absent or null, as Laravel's `has`.
fn host_value(found: Result<Option<serde_json::Value>, String>) -> Result<Value, minijinja::Error> {
    match found.map_err(|message| auth_error(&message))? {
        None | Some(serde_json::Value::Null) => Ok(Value::UNDEFINED),
        Some(value) => Ok(crate::component::to_value(value)),
    }
}

fn auth_error(message: &str) -> minijinja::Error {
    minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, message.to_owned())
}

/// Read one boolean the handler recorded in the `auth` view data. A missing context or entry
/// is an error, never a default, so a forgotten check cannot open or close a section.
fn recorded(auth: &Value, path: &[&str], what: &str) -> Result<bool, minijinja::Error> {
    if auth.is_undefined() || auth.is_none() {
        return Err(auth_error(
            "no auth context: pass a rust_avel_sword::AuthContext as the view data `auth`",
        ));
    }
    if auth.kind() != minijinja::value::ValueKind::Map {
        return Err(auth_error("the view data `auth` is not an AuthContext"));
    }
    let mut value = auth.clone();
    for key in path {
        if value.is_undefined() {
            break;
        }
        value = value
            .get_item(&Value::from(*key))
            .map_err(|_| auth_error("the view data `auth` is not an AuthContext"))?;
    }
    if value.is_undefined() {
        return Err(auth_error(&format!(
            "{what} was not recorded in the auth context"
        )));
    }
    match value.kind() {
        minijinja::value::ValueKind::Bool => Ok(value.is_true()),
        _ => Err(auth_error("the view data `auth` is not an AuthContext")),
    }
}

/// `@auth` and `@guest`: the default guard, or a named one.
fn auth_check(auth: Value, guard: Option<String>) -> Result<bool, minijinja::Error> {
    match guard {
        None => recorded(&auth, &["authenticated"], "authentication"),
        Some(guard) => recorded(&auth, &["guards", &guard], &format!("guard `{guard}`")),
    }
}

/// A subject is the string or integer a template passes to `@can('ability', subject)`.
fn subject_key(subject: &Value) -> Result<String, minijinja::Error> {
    if let Some(text) = subject.as_str() {
        return Ok(text.to_owned());
    }
    subject
        .as_i64()
        .map(|number| number.to_string())
        .ok_or_else(|| auth_error("an ability's subject must be a string or an integer"))
}

fn ability_allowed(
    auth: &Value,
    ability: &str,
    subject: &Option<Value>,
) -> Result<bool, minijinja::Error> {
    match subject {
        None => recorded(
            auth,
            &["abilities", ability],
            &format!("ability `{ability}`"),
        ),
        Some(subject) if subject.is_none() => recorded(
            auth,
            &["abilities", ability],
            &format!("ability `{ability}`"),
        ),
        Some(subject) => {
            let key = subject_key(subject)?;
            recorded(
                auth,
                &["subjects", ability, &key],
                &format!("ability `{ability}` for that subject"),
            )
        }
    }
}

/// `@can`, `@cannot`, `@elsecan` and `@elsecannot`.
fn can(auth: Value, ability: String, subject: Option<Value>) -> Result<bool, minijinja::Error> {
    ability_allowed(&auth, &ability, &subject)
}

/// `@canany` and `@elsecanany`: true when any listed ability is allowed. Every ability must
/// have been recorded, even after one that allows.
fn can_any(
    auth: Value,
    abilities: Vec<String>,
    subject: Option<Value>,
) -> Result<bool, minijinja::Error> {
    let mut any = false;
    for ability in &abilities {
        any |= ability_allowed(&auth, ability, &subject)?;
    }
    Ok(any)
}

#[cfg(test)]
mod tests {
    use super::{Error, map_backend_error};
    use std::collections::HashMap;

    #[test]
    fn backend_error_without_location_is_not_assigned_a_line() {
        let backend = minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, "problem");
        let error = map_backend_error(&backend, "example", &HashMap::new(), &[]);
        assert!(
            matches!(error, Error::RenderUnlocated { ref template, .. } if template == "example")
        );
    }
}
