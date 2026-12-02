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
    let mut templates = std::collections::HashMap::new();
    collect(name, source, &loader, &mut Vec::new(), &mut templates)?;
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_keep_trailing_newline(true);
    env.add_function("__sword_render_attributes", render_attributes);
    env.add_global(
        "errors",
        Value::from_iter(std::iter::empty::<(String, Value)>()),
    );
    let translated = templates
        .remove(name)
        .ok_or_else(|| Error::NotFound(name.to_owned()))?;
    env.set_loader(move |name| Ok(templates.get(name).cloned()));
    let fail = |e: minijinja::Error| Error::Render {
        template: e.name().unwrap_or(name).into(),
        line: e.line().unwrap_or(1),
        message: e.to_string(),
    };
    env.add_template(name, &translated).map_err(&fail)?;
    let data = to_value(serde_json::to_value(data)?)?;
    env.get_template(name)
        .map_err(&fail)?
        .render(data)
        .map_err(fail)
}

fn collect(
    name: &str,
    source: &str,
    loader: &impl Fn(&str) -> Result<Option<String>, minijinja::Error>,
    active: &mut Vec<String>,
    templates: &mut std::collections::HashMap<String, String>,
) -> Result<(), Error> {
    if let Some(start) = active.iter().position(|current| current == name) {
        let mut cycle = active[start..].to_vec();
        cycle.push(name.to_owned());
        return Err(Error::Cycle(cycle.join(" -> ")));
    }
    if templates.contains_key(name) {
        return Ok(());
    }
    if active.len() >= 64 {
        return Err(Error::DependencyDepth(name.to_owned()));
    }
    let (translated, dependencies) = parser::translate(name, source)?;
    active.push(name.to_owned());
    for dependency in dependencies {
        if active.iter().any(|current| current == &dependency) {
            let mut cycle = active.clone();
            cycle.push(dependency);
            return Err(Error::Cycle(cycle.join(" -> ")));
        }
        if !templates.contains_key(&dependency) {
            let dependency_source = loader(&dependency)
                .map_err(|error| Error::Render {
                    template: dependency.clone(),
                    line: 1,
                    message: error.to_string(),
                })?
                .ok_or_else(|| Error::NotFound(dependency.clone()))?;
            collect(&dependency, &dependency_source, loader, active, templates)?;
        }
    }
    active.pop();
    templates.insert(name.to_owned(), translated);
    Ok(())
}

fn render_attributes(
    supplied: Value,
    declared: Value,
    defaults: Value,
) -> Result<Value, minijinja::Error> {
    fn map(value: &Value) -> Result<std::collections::BTreeMap<String, Value>, minijinja::Error> {
        value
            .try_iter()?
            .map(|key| Ok((key.to_string(), value.get_item(&key)?)))
            .collect()
    }
    let declared = declared
        .try_iter()?
        .map(|key| key.to_string())
        .collect::<Vec<_>>();
    let mut defaults = map(&defaults)?;
    for (name, value) in map(&supplied)? {
        if declared.contains(&name) {
            continue;
        }
        if name == "class"
            && let Some(existing) = defaults.get(&name).filter(|v| !v.is_none())
        {
            defaults.insert(name, Value::from(format!("{} {}", existing, value)));
            continue;
        }
        defaults.insert(name, value);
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
