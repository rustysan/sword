use crate::{Error, parser};
use minijinja::{AutoEscape, Environment, UndefinedBehavior, Value};
use serde::Serialize;

pub(crate) fn render(
    name: &str,
    source: &str,
    data: &impl Serialize,
    roots: &[std::path::PathBuf],
) -> Result<String, Error> {
    let roots = roots.to_vec();
    render_with_loader(name, source, data, move |name| {
        if !crate::valid_name(name) {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "invalid template name",
            ));
        }
        let relative = format!("{}.sword.html", name.replace('.', "/"));
        for root in &roots {
            match std::fs::read_to_string(root.join(&relative)) {
                Ok(source) => return Ok(Some(source)),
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
    name: &str,
    source: &str,
    data: &impl Serialize,
    loader: impl Fn(&str) -> Result<Option<String>, minijinja::Error> + Send + Sync + 'static,
) -> Result<String, Error> {
    use std::sync::{Arc, Mutex};
    struct Runtime {
        active: Vec<String>,
        failure: Option<Error>,
    }
    let translated = parser::translate(name, source)?;
    let state = Arc::new(Mutex::new(Runtime {
        active: vec![name.to_owned()],
        failure: None,
    }));
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_keep_trailing_newline(true);
    env.set_recursion_limit(1024);
    env.add_function("__sword_render_attributes", render_attributes);
    env.add_function("__sword_require", require_value);
    env.add_global(
        "errors",
        Value::from_iter(std::iter::empty::<(String, Value)>()),
    );
    let entering = Arc::clone(&state);
    env.add_function(
        "__sword_enter",
        move |dependency: String| -> Result<usize, minijinja::Error> {
            let mut state = entering.lock().map_err(|_| {
                minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "template state unavailable",
                )
            })?;
            let failure = if let Some(start) = state
                .active
                .iter()
                .position(|current| current == &dependency)
            {
                let mut cycle = state.active[start..].to_vec();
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
            state.active.push(dependency);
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
    env.set_loader(move |name| match loader(name)? {
        Some(source) => match parser::translate(name, &source) {
            Ok(translated) => Ok(Some(translated)),
            Err(error) => {
                let message = error.to_string();
                if let Ok(mut state) = loading.lock() {
                    state.failure = Some(error);
                }
                Err(minijinja::Error::new(
                    minijinja::ErrorKind::SyntaxError,
                    message,
                ))
            }
        },
        None => {
            if let Ok(mut state) = loading.lock() {
                state.failure = Some(Error::NotFound(name.to_owned()));
            }
            Ok(None)
        }
    });
    let fail = |e: minijinja::Error| {
        if let Ok(mut state) = state.lock()
            && let Some(error) = state.failure.take()
        {
            return error;
        }
        Error::Render {
            template: e.name().unwrap_or(name).into(),
            line: e.line().unwrap_or(1),
            message: e.to_string(),
        }
    };
    env.add_template(name, &translated).map_err(&fail)?;
    let mut data = serde_json::to_value(data)?;
    if let Some(map) = data.as_object_mut() {
        for key in [
            "__sword_enter",
            "__sword_exit",
            "__sword_render_attributes",
            "__sword_require",
        ] {
            map.remove(key);
        }
    }
    let data = to_value(data)?;
    env.get_template(name)
        .map_err(&fail)?
        .render(data)
        .map_err(fail)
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
