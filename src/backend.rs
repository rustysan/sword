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
    let translated = parser::translate(name, source)?;
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_keep_trailing_newline(true);
    env.add_global(
        "errors",
        Value::from_iter(std::iter::empty::<(String, Value)>()),
    );
    env.set_loader(move |name| {
        loader(name)?
            .map(|source| {
                parser::translate(name, &source).map_err(|e| {
                    minijinja::Error::new(minijinja::ErrorKind::SyntaxError, e.to_string())
                })
            })
            .transpose()
    });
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
