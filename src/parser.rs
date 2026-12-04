use crate::Error;

fn error(name: &str, source: &str, pos: usize, msg: &str) -> Error {
    let prefix = &source[..pos];
    Error::Syntax {
        template: name.into(),
        line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
        column: prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
        message: msg.into(),
    }
}

fn argument<'a>(name: &str, source: &'a str, pos: usize) -> Result<(&'a str, usize), Error> {
    let bytes = source.as_bytes();
    let mut i = pos;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if bytes.get(i) != Some(&b'(') {
        return Err(error(name, source, i, "expected '('"));
    }
    let start = i + 1;
    let mut depth = 1usize;
    let mut quote = None;
    let mut escaped = false;
    i += 1;
    while i < bytes.len() {
        let c = bytes[i];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
        } else {
            match c {
                b'\'' | b'"' => quote = Some(c),
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok((&source[start..i], i + 1));
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    Err(error(name, source, pos, "unclosed directive argument"))
}

// Sword deliberately excludes calls, filters and backend control tags. The remaining
// expression tokens are portable data lookup, literals, arithmetic and comparisons.
fn expression(name: &str, source: &str, pos: usize, value: &str) -> Result<(), Error> {
    let pos = source
        .get(pos..)
        .and_then(|tail| tail.find(value))
        .map_or(pos, |offset| pos + offset);
    let mut chars = value.char_indices().peekable();
    let mut previous_value = false;
    let mut found = false;
    while let Some((offset, c)) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        found = true;
        if c == '\'' || c == '"' {
            let mut escaped = false;
            let mut closed = false;
            for (_, next) in chars.by_ref() {
                if escaped {
                    escaped = false;
                } else if next == '\\' {
                    escaped = true;
                } else if next == c {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err(error(name, source, pos + offset, "unclosed string"));
            }
            previous_value = true;
        } else if c.is_ascii_alphanumeric() || c == '_' {
            let mut end = offset + c.len_utf8();
            while let Some(&(i, next)) = chars.peek() {
                if next.is_ascii_alphanumeric() || next == '_' {
                    chars.next();
                    end = i + next.len_utf8();
                } else {
                    break;
                }
            }
            let word = &value[offset..end];
            if word.starts_with("__sword_") {
                return Err(error(
                    name,
                    source,
                    pos + offset,
                    "reserved expression name",
                ));
            }
            previous_value = !matches!(word, "and" | "or" | "not" | "in" | "is");
        } else {
            match c {
                '(' if previous_value => {
                    return Err(error(
                        name,
                        source,
                        pos + offset,
                        "function calls are not supported",
                    ));
                }
                '(' | '[' | ',' | '+' | '-' | '*' | '/' | '%' | '=' | '!' | '<' | '>' => {
                    previous_value = false
                }
                ')' | ']' => previous_value = true,
                '.' => previous_value = false,
                _ => {
                    return Err(error(
                        name,
                        source,
                        pos + offset,
                        "unsupported expression token",
                    ));
                }
            }
        }
    }
    if !found {
        return Err(error(name, source, pos, "empty expression"));
    }
    Ok(())
}

fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let prefix = &source[..offset];
    (
        prefix.bytes().filter(|b| *b == b'\n').count() + 1,
        prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
    )
}

/// Include the component named by the validated `__sword_dyn` binding.
fn include_dynamic(line: usize, column: usize) -> String {
    format!(
        "{{% set __sword_depth = __sword_enter(__sword_dyn, {line}, {column}) %}}{{% include __sword_dyn %}}{{{{ __sword_exit(__sword_depth) }}}}"
    )
}

fn include(name: &str, line: usize, column: usize) -> String {
    format!(
        "{{% set __sword_depth = __sword_enter(\"{name}\", {line}, {column}) %}}{{% include \"{name}\" %}}{{{{ __sword_exit(__sword_depth) }}}}"
    )
}

/// A quoted view name such as `'partials.card'`.
fn view_name<'a>(name: &str, source: &str, pos: usize, literal: &'a str) -> Result<&'a str, Error> {
    let literal = literal.trim();
    let quoted = literal.len() >= 2
        && ((literal.starts_with('\'') && literal.ends_with('\''))
            || (literal.starts_with('"') && literal.ends_with('"')));
    if !quoted {
        return Err(error(name, source, pos, "expected a quoted view name"));
    }
    let value = &literal[1..literal.len() - 1];
    if value.is_empty()
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(error(name, source, pos, "invalid template or section name"));
    }
    Ok(value)
}

/// An identifier that template code may bind: not reserved, not a digit start.
fn is_binding_name(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with("__sword")
        && value != "loop"
        && !value.as_bytes()[0].is_ascii_digit()
        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Parse the optional include data, a literal object such as `{'title': page.title}`.
///
/// Keys are quoted names and are fixed when the template is translated; values are
/// ordinary expressions evaluated in the including template's scope.
fn include_data(
    name: &str,
    source: &str,
    pos: usize,
    data: &str,
) -> Result<Vec<(String, String)>, Error> {
    let data = data.trim();
    let inner = data
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or_else(|| {
            error(
                name,
                source,
                pos,
                "include data must be an object such as {'key': value}",
            )
        })?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    let items =
        split_list(inner).ok_or_else(|| error(name, source, pos, "unbalanced include data"))?;
    let last = items.len().saturating_sub(1);
    for (index, item) in items.into_iter().enumerate() {
        let item = item.trim();
        if item.is_empty() && (index == last) {
            continue; // trailing comma, or `{}`
        }
        let quote = item
            .chars()
            .next()
            .filter(|c| matches!(c, '\'' | '"'))
            .ok_or_else(|| error(name, source, pos, "include data keys must be quoted"))?;
        let close = item[1..]
            .find(quote)
            .ok_or_else(|| error(name, source, pos, "include data keys must be quoted"))?
            + 1;
        let key = &item[1..close];
        let value = item[close + 1..]
            .trim_start()
            .strip_prefix(':')
            .ok_or_else(|| error(name, source, pos, "include data needs `'key': value`"))?
            .trim();
        if !is_binding_name(key) {
            return Err(error(name, source, pos, "invalid include data key"));
        }
        if pairs.iter().any(|(existing, _)| existing == key) {
            return Err(error(name, source, pos, "duplicate include data key"));
        }
        expression(name, source, pos, value)?;
        pairs.push((key.to_owned(), value.to_owned()));
    }
    Ok(pairs)
}

fn with_bindings(pairs: &[(String, String)]) -> (String, &'static str) {
    match pairs {
        [] => (String::new(), ""),
        [(key, value)] => (format!("{{% with {key} = ({value}) %}}"), "{% endwith %}"),
        _ => {
            // `with` binds left to right, so evaluate every value first, in the including
            // scope, and only then bind the names.
            let temps = pairs
                .iter()
                .enumerate()
                .map(|(index, (_, value))| format!("__sword_d{index} = ({value})"))
                .collect::<Vec<_>>()
                .join(", ");
            let names = pairs
                .iter()
                .enumerate()
                .map(|(index, (key, _))| format!("{key} = __sword_d{index}"))
                .collect::<Vec<_>>()
                .join(", ");
            (
                format!("{{% with {temps} %}}{{% with {names} %}}"),
                "{% endwith %}{% endwith %}",
            )
        }
    }
}

/// Openers whose branch may continue with `@else`, `@elseif` and the `@else...` forms.
const BRANCHING: &[&str] = &[
    "if",
    "isset",
    "empty_check",
    "unless",
    "auth",
    "guest",
    "can",
    "cannot",
    "canany",
    "env",
    "production",
];

/// The source of `@foreach`, `@forelse` and `@each`: an expression, or an integer range
/// written like Rust's, `a..b` (without `b`) or `a..=b` (with `b`).
///
/// Each end is an ordinary expression, so `1..count` and `0..items.length - 1` work. A range
/// whose start is not below its end is empty, and MiniJinja refuses ranges of more than
/// 100,000 elements, which keeps a runaway bound from allocating without limit.
fn iteration_source(name: &str, source: &str, pos: usize, text: &str) -> Result<String, Error> {
    let text = text.trim();
    if text.contains("...") && split_range(text).is_none() && !text.contains(['\'', '"']) {
        return Err(error(
            name,
            source,
            pos,
            "a range is written `a..b` or `a..=b`",
        ));
    }
    let Some((start, end, inclusive)) = split_range(text) else {
        expression(name, source, pos, text)?;
        return Ok(text.to_owned());
    };
    let (start, end) = (start.trim(), end.trim());
    if start.is_empty() || end.is_empty() {
        return Err(error(
            name,
            source,
            pos,
            "a range needs a start and an end, as in 0..5",
        ));
    }
    if split_range(end).is_some() || end.starts_with('=') {
        return Err(error(name, source, pos, "a range has exactly one `..`"));
    }
    expression(name, source, pos, start)?;
    expression(name, source, pos, end)?;
    let upper = if inclusive {
        format!("({end}) + 1")
    } else {
        format!("({end})")
    };
    Ok(format!("range(({start}), {upper})"))
}

/// Split `a..b` or `a..=b` at the first top-level `..`.
fn split_range(text: &str) -> Option<(&str, &str, bool)> {
    let bytes = text.as_bytes();
    let (mut depth, mut quote, mut escaped) = (0usize, None, false);
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
        } else {
            match c {
                b'\'' | b'"' => quote = Some(c),
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'.' if depth == 0 && bytes.get(i + 1) == Some(&b'.') => {
                    // `...` is not a range.
                    if bytes.get(i + 2) == Some(&b'.') {
                        return None;
                    }
                    let inclusive = bytes.get(i + 2) == Some(&b'=');
                    let rest = i + if inclusive { 3 } else { 2 };
                    return Some((&text[..i], &text[rest..], inclusive));
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn component_tag(
    name: &str,
    source: &str,
    start: usize,
    registry: &crate::component::Components,
) -> Result<(String, String, usize, Option<String>), Error> {
    let bytes = source.as_bytes();
    let mut i = start + 3; // <x-
    let tag_start = i;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'-' | b'.' | b'_'))
    {
        i += 1;
    }
    let tag = &source[tag_start..i];
    if tag.is_empty() || !crate::valid_name(tag) {
        return Err(error(name, source, start, "invalid component name"));
    }
    let mut props = Vec::new();
    let mut deferred = Vec::new();
    let mut prop_names = Vec::new();
    let mut attributes = Vec::new();
    let mut paired = false;
    // `<x-dynamic-component :component="name">` picks its component at render time.
    let dynamic_tag = tag == "dynamic-component";
    let mut dynamic: Option<String> = None;
    // The literal name of `<x-dynamic-component component="...">`, when it is one.
    let mut dynamic_literal: Option<String> = None;
    let mut given: Vec<(String, String, String, usize)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if source[i..].starts_with("/>") {
            i += 2;
            break;
        }
        if i < bytes.len() && bytes[i] == b'>' {
            i += 1;
            paired = true;
            break;
        }
        if i >= bytes.len() {
            return Err(error(name, source, i, "unclosed component tag"));
        }
        let bound = bytes[i] == b':';
        if bound {
            i += 1;
        }
        let prop_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-' | b':'))
        {
            i += 1;
        }
        let attribute_name = &source[prop_start..i];
        let prop = attribute_name.replace(['-', ':'], "_");
        if prop.is_empty()
            || prop.as_bytes()[0].is_ascii_digit()
            || prop == "slot"
            || prop.starts_with("__sword")
            || !seen.insert(if attribute_name.contains(':') {
                attribute_name.to_owned()
            } else {
                prop.clone()
            })
        {
            return Err(error(
                name,
                source,
                prop_start,
                "invalid or duplicate component prop",
            ));
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if bytes.get(i) != Some(&b'=') {
            return Err(error(
                name,
                source,
                i,
                "component props require quoted values",
            ));
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let quote = *bytes
            .get(i)
            .ok_or_else(|| error(name, source, i, "missing component prop value"))?;
        if !matches!(quote, b'\'' | b'"') {
            return Err(error(
                name,
                source,
                i,
                "component props require quoted values",
            ));
        }
        i += 1;
        let value_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i == bytes.len() {
            return Err(error(name, source, value_start, "unclosed component prop"));
        }
        let value = &source[value_start..i];
        let value = if bound {
            expression(name, source, value_start, value)?;
            format!("__sword_require(({value}))")
        } else {
            serde_json::to_string(value)?
        };
        if dynamic_tag && prop == "component" {
            if !bound {
                dynamic_literal = Some(source[value_start..i].to_owned());
            }
            dynamic = Some(value);
            i += 1; // the closing quote
            continue;
        }
        attributes.push(format!(
            "{}: {value}",
            serde_json::to_string(attribute_name)?
        ));
        let temporary = format!("__sword_prop_{}", given.len());
        given.push((
            prop.clone(),
            temporary.clone(),
            attribute_name.to_owned(),
            prop_start,
        ));
        props.push(format!("{temporary} = {value}"));
        if !attribute_name.contains(':') {
            prop_names.push(serde_json::to_string(&prop)?);
            deferred.push(format!("{prop} = {temporary}"));
        }
        i += 1;
    }
    props.push(format!("__sword_props = [{}]", prop_names.join(", ")));
    // Props passed to this component, nearest first, for `@aware` in descendants.
    let passed = given
        .iter()
        .filter(|(_, _, attribute, _)| !attribute.contains(':'))
        .map(|(prop, temporary, _, _)| Ok(format!("{}: {temporary}", serde_json::to_string(prop)?)))
        .collect::<Result<Vec<_>, serde_json::Error>>()?
        .join(", ");
    props.push(format!(
        "__sword_aware = __sword_aware_chain({{{passed}}}, (__sword_aware if __sword_aware is defined else none))"
    ));
    props.push(format!("__sword_attrs = {{{}}}", attributes.join(", ")));
    // A typed component's fields are not attributes; the rest of the tag's attributes are.
    let typed_tag = match (&dynamic, &dynamic_literal) {
        (None, _) => Some(tag),
        (Some(_), Some(literal)) => Some(literal.as_str()),
        (Some(_), None) => None,
    };
    let typed = typed_tag.and_then(|tag| registry.get(tag).map(|typed| (tag, typed)));
    if let Some((typed_name, typed)) = typed {
        let mut supplied = Vec::new();
        for (prop, temporary, attribute, position) in &given {
            if attribute.contains(':') {
                if typed.strict {
                    return Err(error(
                        name,
                        source,
                        *position,
                        &format!("<x-{typed_name}> has no prop `{attribute}`"),
                    ));
                }
                continue;
            }
            if typed.fields.contains(&prop.as_str()) {
                supplied.push(format!("{}: {temporary}", serde_json::to_string(prop)?));
            } else if typed.strict {
                return Err(error(
                    name,
                    source,
                    *position,
                    &format!("<x-{typed_name}> has no prop `{attribute}`"),
                ));
            }
        }
        let declared = typed
            .fields
            .iter()
            .map(|field| serde_json::to_string(&field.replace('_', "-")))
            .collect::<Result<Vec<_>, _>>()?;
        props.push(format!("__sword_declared = [{}]", declared.join(", ")));
        props.push(format!(
            "__sword_typed_out = __sword_typed({}, {{{}}})",
            serde_json::to_string(typed_name)?,
            supplied.join(", ")
        ));
        deferred.retain(|binding| {
            let bound_name = binding.split(" = ").next().unwrap_or_default();
            !typed.fields.contains(&bound_name)
        });
        for field in &typed.fields {
            deferred.push(format!("{field} = __sword_typed_out[\"{field}\"]"));
        }
    } else {
        props.push("__sword_declared = []".to_owned());
    }
    let component_name = format!("components.{tag}");
    // A typed component named literally is included directly, even through the dynamic tag.
    let include_name = typed.map_or_else(
        || component_name.clone(),
        |(typed_name, _)| format!("components.{typed_name}"),
    );
    let runtime_dynamic = if typed.is_some() {
        None
    } else {
        dynamic.clone()
    };
    let (line, column) = line_column(source, start);
    let include_view = |name: &str| match &runtime_dynamic {
        Some(_) => include_dynamic(line, column),
        None => include(name, line, column),
    };
    if dynamic_tag {
        let value = dynamic.as_ref().ok_or_else(|| {
            error(
                name,
                source,
                start,
                "<x-dynamic-component> requires a component attribute",
            )
        })?;
        if typed.is_none() {
            props.insert(0, format!("__sword_dyn = __sword_component_name({value})"));
        }
    }
    let compiled = if paired {
        props.push("__sword_slot = \"\"".to_owned());
        format!("{{% with {} %}}{{% set slot %}}", props.join(", "))
    } else {
        props.push("slot = \"\"".to_owned());
        format!(
            "{{% with {} %}}{{% with {} %}}{}{{% endwith %}}{{% endwith %}}",
            props.join(", "),
            deferred.join(", "),
            include_view(&include_name)
        )
    };
    let close = paired.then(|| format!("{{% endset %}}{{% set slot = (__sword_slot ~ slot)|safe %}}{{% with {} %}}{}{{% endwith %}}{{% endwith %}}", deferred.join(", "), include_view(&include_name)));
    Ok((compiled, component_name, i, close))
}

/// Parse the `['name' => default, 'other']` list of `@props` and `@aware`.
fn prop_list<'a>(
    name: &str,
    source: &str,
    pos: usize,
    directive: &str,
    argument: &'a str,
) -> Result<Vec<(&'a str, Option<&'a str>)>, Error> {
    if !name.starts_with("components.") {
        return Err(error(
            name,
            source,
            pos,
            &format!("@{directive} is only valid in components"),
        ));
    }
    let list = argument
        .trim()
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .ok_or_else(|| error(name, source, pos, &format!("@{directive} expects a list")))?;
    let entries = split_list(list)
        .ok_or_else(|| error(name, source, pos, &format!("malformed @{directive} list")))?;
    let mut seen = std::collections::HashSet::new();
    let mut parsed = Vec::new();
    for item in entries {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (key, default) = item
            .split_once("=>")
            .map_or((item, None), |(a, b)| (a.trim(), Some(b.trim())));
        if key.len() < 2
            || !((key.starts_with('\'') && key.ends_with('\''))
                || (key.starts_with('"') && key.ends_with('"')))
        {
            return Err(error(name, source, pos, "prop name must be quoted"));
        }
        let prop = &key[1..key.len() - 1];
        if prop.is_empty()
            || prop == "slot"
            || prop.starts_with("__sword")
            || prop.as_bytes()[0].is_ascii_digit()
            || !prop.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || !seen.insert(prop)
        {
            return Err(error(
                name,
                source,
                pos,
                &format!("invalid or duplicate @{directive} prop"),
            ));
        }
        if let Some(default) = default {
            expression(name, source, pos, default)?;
        }
        parsed.push((prop, default));
    }
    Ok(parsed)
}

fn prop_defaults(name: &str, source: &str, pos: usize, argument: &str) -> Result<String, Error> {
    let mut output = String::new();
    let mut declared = Vec::new();
    for (prop, default) in prop_list(name, source, pos, "props", argument)? {
        declared.push(serde_json::to_string(&prop.replace('_', "-"))?);
        if let Some(default) = default {
            output.push_str(&format!("{{% if \"{prop}\" not in __sword_props %}}{{% set {prop} = {default} %}}{{% endif %}}"));
        }
    }
    Ok(format!(
        "{{% set __sword_declared = [{}] %}}{output}",
        declared.join(", ")
    ))
}

/// `@aware`: read props from the nearest enclosing components, then fall back to the
/// default, or to `none` when there is none.
fn aware_props(name: &str, source: &str, pos: usize, argument: &str) -> Result<String, Error> {
    let mut output = String::new();
    for (prop, default) in prop_list(name, source, pos, "aware", argument)? {
        let fallback = default.unwrap_or("none");
        output.push_str(&format!(
            "{{% set {prop} = __sword_aware_get(__sword_aware, \"{prop}\") %}}{{% if {prop} is not defined %}}{{% set {prop} = {fallback} %}}{{% endif %}}"
        ));
    }
    Ok(output)
}

fn attribute_expression(
    name: &str,
    source: &str,
    pos: usize,
    input: &str,
) -> Result<Option<String>, Error> {
    let value = input.trim();
    if value == "attributes" {
        return Ok(Some(
            "{{ __sword_render_attributes(__sword_attrs, __sword_declared, {}) }}".to_owned(),
        ));
    }
    let Some(body) = value
        .strip_prefix("attributes.merge(")
        .and_then(|v| v.strip_suffix(')'))
    else {
        return Ok(None);
    };
    let body = body
        .trim()
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .ok_or_else(|| {
            error(
                name,
                source,
                pos,
                "attribute merge expects a list of defaults",
            )
        })?;
    let mut pairs = Vec::new();
    let items =
        split_list(body).ok_or_else(|| error(name, source, pos, "malformed attribute list"))?;
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (key, default) = item
            .split_once("=>")
            .ok_or_else(|| error(name, source, pos, "invalid attribute default"))?;
        let key = key.trim();
        if key.len() < 2
            || !((key.starts_with('\'') && key.ends_with('\''))
                || (key.starts_with('"') && key.ends_with('"')))
        {
            return Err(error(name, source, pos, "attribute name must be quoted"));
        }
        let key = &key[1..key.len() - 1];
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(error(name, source, pos, "invalid attribute name"));
        }
        let default = default.trim();
        expression(name, source, pos, default)?;
        pairs.push(format!("{}: {default}", serde_json::to_string(key)?));
    }
    Ok(Some(format!(
        "{{{{ __sword_render_attributes(__sword_attrs, __sword_declared, {{{}}}) }}}}",
        pairs.join(", ")
    )))
}

/// Split a list at top-level commas, ignoring commas in quotes or brackets.
fn split_list(list: &str) -> Option<Vec<&str>> {
    let mut items = Vec::new();
    let (mut start, mut depth, mut quote, mut escaped) = (0, 0usize, None, false);
    for (i, c) in list.char_indices() {
        match quote {
            Some(q) => {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '\'' | '"' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.checked_sub(1)?,
                ',' if depth == 0 => {
                    items.push(&list[start..i]);
                    start = i + 1;
                }
                _ => {}
            },
        }
    }
    (quote.is_none() && depth == 0).then(|| {
        items.push(&list[start..]);
        items
    })
}

/// Translate `@class([...])` or `@style([...])` into an escaped attribute.
///
/// Each item is a quoted literal, optionally followed by `=> condition`; an item is kept
/// when it has no condition or its condition is truthy. Styles end with `;` and are
/// separated by a space.
fn css_attribute(
    name: &str,
    source: &str,
    pos: usize,
    attribute: &str,
    argument: &str,
) -> Result<String, Error> {
    let list = argument
        .trim()
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .ok_or_else(|| error(name, source, pos, "expected a list"))?;
    let items = split_list(list).ok_or_else(|| error(name, source, pos, "malformed list"))?;
    let mut pieces = Vec::new();
    for item in items
        .into_iter()
        .map(str::trim)
        .filter(|item| !item.is_empty())
    {
        let quote = item.chars().next().filter(|c| matches!(c, '\'' | '"'));
        let close = quote.and_then(|q| item[1..].find(q));
        let (Some(_), Some(close)) = (quote, close) else {
            return Err(error(
                name,
                source,
                pos,
                "list items must start with a quoted string",
            ));
        };
        let literal = &item[1..1 + close];
        if literal.contains('\\') || literal.is_empty() {
            return Err(error(name, source, pos, "invalid quoted string in list"));
        }
        let rest = item[close + 2..].trim();
        let condition = match rest.strip_prefix("=>") {
            Some(condition) => {
                expression(name, source, pos, condition)?;
                Some(condition.trim())
            }
            None if rest.is_empty() => None,
            None => {
                return Err(error(
                    name,
                    source,
                    pos,
                    "expected '=>' after the quoted string",
                ));
            }
        };
        let mut text = literal.to_owned();
        if attribute == "style" && !text.ends_with(';') {
            text.push(';');
        }
        let text = serde_json::to_string(&text)?;
        pieces.push(match condition {
            Some(condition) => format!("({text} if ({condition}) else none)"),
            None => text,
        });
    }
    let separator = " ";
    Ok(format!(
        "{attribute}=\"{{{{ [{}]|select|join(\"{separator}\") }}}}\"",
        pieces.join(", ")
    ))
}

fn after_directive(source: &str, end: usize) -> usize {
    if source[end..].starts_with("\r\n") {
        end + 2
    } else if source[end..].starts_with('\n') {
        end + 1
    } else {
        end
    }
}

// Keep backend line numbers aligned without adding rendered whitespace: line breaks
// removed by translation are inserted inside the emitted template tag.
fn preserve_lines(source: &str, from: usize, to: usize, output: &mut String, output_from: usize) {
    let original = source[from..to].bytes().filter(|b| *b == b'\n').count();
    let emitted = output[output_from..]
        .bytes()
        .filter(|b| *b == b'\n')
        .count();
    if original <= emitted {
        return;
    }
    let segment = &output[output_from..];
    let insertion = segment.rfind("%}").or_else(|| segment.rfind("}}"));
    if let Some(insertion) = insertion {
        output.insert_str(output_from + insertion, &"\n".repeat(original - emitted));
    }
}

/// Translation state for one open `@switch`.
struct Switch {
    /// Source offset of the `@switch`, which names its generated variables.
    id: usize,
    /// Source offset just after the `@switch(...)` argument list.
    after: usize,
    /// A `@case` or `@default` has begun.
    started: bool,
    /// Generated `{% if %}` blocks open in the current case body.
    open: usize,
    default_seen: bool,
}

/// One `@name` found in the source, with the lookahead the dispatcher computed.
#[derive(Clone, Copy)]
struct Directive<'d> {
    name: &'d str,
    start: usize,
    /// Offset just after the directive name.
    end: usize,
    has_args: bool,
    glued: bool,
}

/// Translation state for one template. `step` consumes one construct and moves `i`.
struct Translator<'a> {
    name: &'a str,
    source: &'a str,
    out: String,
    map: crate::source_map::SourceMap,
    i: usize,
    stack: Vec<(&'static str, bool)>,
    slot_names: Vec<String>,
    switches: Vec<Switch>,
    pushes: Vec<(String, usize, &'static str)>,
    fragments: Vec<(String, usize)>,
    sections: Vec<(String, usize)>,
    components: Vec<(String, bool, String, usize, usize)>,
    typed: &'a crate::component::Components,
}

pub(crate) fn translate(
    name: &str,
    source: &str,
    typed: &crate::component::Components,
) -> Result<crate::source_map::Translation, Error> {
    Translator {
        name,
        source,
        out: String::new(),
        map: crate::source_map::SourceMap::new(source),
        i: 0,
        stack: Vec::new(),
        slot_names: Vec::new(),
        switches: Vec::new(),
        pushes: Vec::new(),
        fragments: Vec::new(),
        sections: Vec::new(),
        components: Vec::new(),
        typed,
    }
    .run()
}

impl<'a> Translator<'a> {
    /// Whether this template is the view of a registered typed component.
    fn typed_here(&self) -> bool {
        self.name
            .strip_prefix("components.")
            .is_some_and(|tag| self.typed.get(tag).is_some())
    }
    fn run(mut self) -> Result<crate::source_map::Translation, Error> {
        while self.i < self.source.len() {
            let input_start = self.i;
            let output_start = self.out.len();
            self.step()?;
            preserve_lines(
                self.source,
                input_start,
                self.i,
                &mut self.out,
                output_start,
            );
            self.map
                .record(input_start, self.i, &self.out, output_start);
        }
        if !self.components.is_empty() {
            return Err(error(
                self.name,
                self.source,
                self.source.len(),
                "unclosed component tag",
            ));
        }
        if !self.stack.is_empty() {
            return Err(error(
                self.name,
                self.source,
                self.source.len(),
                "unclosed directive",
            ));
        }
        self.map.rewrite_loop_fields(&mut self.out);
        Ok(crate::source_map::Translation {
            text: self.out,
            map: self.map,
        })
    }

    /// Translate the construct at `self.i`, in the same priority order as before.
    fn step(&mut self) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let rest = &source[i..];
        if let Some(body) = rest
            .strip_prefix("@verbatim")
            .filter(|body| !body.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
        {
            return self.verbatim(body);
        }
        if let Some(body) = rest.strip_prefix("@{{") {
            return self.escaped_interpolation(rest, body);
        }
        if rest.starts_with("{{--") {
            return self.comment(rest);
        }
        // `<x-slotted>` is a component, so the slot tag name must end here.
        if rest.strip_prefix("<x-slot").is_some_and(|tail| {
            tail.starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == ':')
        }) {
            return self.slot_open(rest);
        }
        if rest.starts_with("</x-slot>") || rest.starts_with("</x-slot:") {
            return self.slot_close(rest);
        }
        if let Some(closing) = rest
            .strip_prefix("</x-")
            .filter(|tail| tail.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            return self.component_close(closing);
        }
        // Component names start with a letter, so text such as `a<x-1` stays literal.
        if rest
            .strip_prefix("<x-")
            .is_some_and(|tail| tail.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            return self.component_open();
        }
        if rest.starts_with("{!!") {
            return Err(error(
                name,
                source,
                i,
                "raw output `{!! !!}` is not supported",
            ));
        }
        if rest.starts_with("{{") {
            return self.interpolation(rest);
        }
        if rest.starts_with("{%") || rest.starts_with("{#") {
            return Err(error(
                name,
                source,
                i,
                "backend template tags are not Sword syntax",
            ));
        }
        if rest.starts_with("@@") {
            self.out.push('@');
            self.i += 2;
            return Ok(());
        }
        if rest.starts_with('@') {
            return self.directive(rest);
        }
        let ch = rest.chars().next().expect("nonempty");
        self.out.push(ch);
        self.i += ch.len_utf8();
        Ok(())
    }

    fn verbatim(&mut self, body: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let close = body
            .find("@endverbatim")
            .ok_or_else(|| error(name, source, i, "unclosed @verbatim"))?;
        let literal = &body[..close];
        let encoded = serde_json::to_string(literal).expect("string serialization is infallible");
        self.out.push_str(&format!("{{{{ {encoded}|safe }}}}"));
        self.i = i + "@verbatim".len() + close + "@endverbatim".len();
        Ok(())
    }

    fn escaped_interpolation(&mut self, rest: &str, body: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let close = body
            .find("}}")
            .ok_or_else(|| error(name, source, i, "unclosed escaped interpolation"))?;
        let literal = &rest[1..3 + close + 2];
        let encoded = serde_json::to_string(literal).expect("string serialization is infallible");
        self.out.push_str(&format!("{{{{ {encoded}|safe }}}}"));
        self.i = i + 3 + close + 2;
        Ok(())
    }

    fn comment(&mut self, rest: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let end = rest
            .find("--}}")
            .ok_or_else(|| error(name, source, i, "unclosed comment"))?
            + 4;
        for c in rest[..end].chars() {
            if c == '\n' {
                self.out.push('\n');
            }
        }
        self.i = i + end;
        Ok(())
    }

    fn slot_open(&mut self, rest: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let end = rest
            .find('>')
            .ok_or_else(|| error(name, source, i, "unclosed slot tag"))?;
        let tag = rest[..=end].trim();
        let value = tag
            .strip_prefix("<x-slot")
            .and_then(|v| v.strip_suffix('>'))
            .unwrap_or("")
            .trim();
        let slot = if let Some(short) = value.strip_prefix(':') {
            if short.contains(char::is_whitespace) {
                return Err(error(name, source, i, "invalid slot shorthand"));
            }
            short
        } else {
            let value = value
                .strip_prefix("name=")
                .ok_or_else(|| error(name, source, i, "slot requires a name"))?
                .trim();
            if value.len() < 2
                || !((value.starts_with('\'') && value.ends_with('\''))
                    || (value.starts_with('"') && value.ends_with('"')))
            {
                return Err(error(name, source, i, "slot name must be quoted"));
            }
            &value[1..value.len() - 1]
        };
        if slot.is_empty()
            || slot == "slot"
            || slot.starts_with("__sword")
            || !slot.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || slot.as_bytes()[0].is_ascii_digit()
        {
            return Err(error(name, source, i, "invalid slot name"));
        }
        match self.components.last_mut() {
            Some((_, active, _, _, _)) if !*active => *active = true,
            _ => {
                return Err(error(
                    name,
                    source,
                    i,
                    "slot outside a component or nested directly in a slot",
                ));
            }
        }
        self.slot_names.push(slot.to_owned());
        self.out.push_str(&format!(
            "{{% endset %}}{{% set __sword_slot = (__sword_slot ~ slot)|safe %}}{{% set {slot} %}}"
        ));
        self.i = after_directive(source, i + end + 1);
        Ok(())
    }

    fn slot_close(&mut self, rest: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let end = rest
            .find('>')
            .ok_or_else(|| error(name, source, i, "unclosed slot closing tag"))?;
        let closing = &rest[..=end];
        let open = self
            .slot_names
            .pop()
            .ok_or_else(|| error(name, source, i, "unexpected slot closing tag"))?;
        if closing != "</x-slot>" && closing != format!("</x-slot:{open}>") {
            return Err(error(name, source, i, "mismatched slot closing tag"));
        }
        match self.components.last_mut() {
            Some((_, active, _, _, _)) if *active => *active = false,
            _ => return Err(error(name, source, i, "unexpected slot closing tag")),
        }
        self.out.push_str("{% endset %}{% set slot %}");
        self.i = after_directive(source, i + end + 1);
        Ok(())
    }

    fn component_close(&mut self, closing: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let end = closing
            .find('>')
            .ok_or_else(|| error(name, source, i, "unclosed component closing tag"))?;
        let tag = &closing[..end];
        match self.components.pop() {
            Some((component, false, close, start, content_start))
                if component == format!("components.{tag}") =>
            {
                self.map.context(content_start..i, start);
                self.out.push_str(&close);
            }
            _ => return Err(error(name, source, i, "mismatched component closing tag")),
        }
        self.i = after_directive(source, i + end + 5);
        Ok(())
    }

    fn component_open(&mut self) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let (compiled, component, end, close) = component_tag(name, source, i, self.typed)?;
        if let Some(close) = close {
            self.components.push((component, false, close, i, end));
        }
        self.out.push_str(&compiled);
        self.i = after_directive(source, end);
        Ok(())
    }

    fn interpolation(&mut self, rest: &str) -> Result<(), Error> {
        let (name, source) = (self.name, self.source);
        let i = self.i;
        let inner = &rest[2..];
        // `{{--` comments were handled earlier; MiniJinja would read `{{-` and `-}}` as
        // whitespace control, which Sword does not have.
        if inner.starts_with(['-', '+']) {
            return Err(error(
                name,
                source,
                i,
                "whitespace control markers are not supported",
            ));
        }
        let bytes = rest.as_bytes();
        let mut end = 2;
        let mut quote = None;
        let mut escaped = false;
        while end < bytes.len() {
            let c = bytes[end];
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if c == b'\\' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
            } else if c == b'\'' || c == b'"' {
                quote = Some(c);
            } else if c == b'}' && bytes.get(end + 1) == Some(&b'}') {
                break;
            }
            end += 1;
        }
        if end >= bytes.len() {
            return Err(error(name, source, i, "unclosed interpolation"));
        }
        if rest[..end].ends_with(['-', '+']) {
            return Err(error(
                name,
                source,
                i + end - 1,
                "whitespace control markers are not supported",
            ));
        }
        if let Some(translated) = attribute_expression(name, source, i + 2, &rest[2..end])? {
            self.out.push_str(&translated);
        } else {
            expression(name, source, i + 2, &rest[2..end])?;
            self.out.push_str(&rest[..end + 2]);
        }
        self.i = i + end + 2;
        Ok(())
    }

    fn directive(&mut self, rest: &str) -> Result<(), Error> {
        let source = self.source;
        let i = self.i;
        let len = rest[1..]
            .bytes()
            .take_while(|b| b.is_ascii_alphabetic())
            .count();
        let dir = &rest[1..1 + len];
        let end = i + 1 + len;
        let has_args = source[end..].trim_start().starts_with('(');
        // `me@default.org` is an address, not a directive: a name glued to a preceding
        // word and continued by an identifier character or dot stays text.
        let glued = source[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
            && source[end..]
                .starts_with(|c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
        let d = Directive {
            name: dir,
            start: i,
            end,
            has_args,
            glued,
        };
        let end = match dir {
            "if" | "elseif" | "foreach" | "forelse" | "else" | "endif" | "endforeach"
            | "endforelse" => self.branching(d)?,
            "empty" if !has_args => self.branching(d)?,
            "break" | "continue" => self.loop_control(d)?,
            "switch" if has_args => self.switch(d)?,
            "case" | "default" if (dir == "case" && has_args) || (dir == "default" && !glued) => {
                self.switch(d)?
            }
            "endswitch" if !glued => self.switch(d)?,
            // Without an argument list these are ordinary text, such as `me@required.dev`.
            "checked" | "selected" | "disabled" | "readonly" | "required" | "class" | "style"
                if has_args =>
            {
                self.attribute(d)?
            }
            "isset" | "endisset" | "endempty" | "unless" | "endunless" => self.conditions(d)?,
            "env" | "endenv" | "production" | "endproduction" | "endsession" | "endcontext"
                if !d.glued =>
            {
                self.host_values(d)?
            }
            "session" | "context" | "vite" | "dump" | "dd" if d.has_args => self.host_values(d)?,
            "viteReactRefresh" if !d.glued => self.host_values(d)?,
            "auth" | "guest" | "elseauth" | "elseguest" | "endauth" | "endguest" | "endcan"
            | "endcannot" | "endcanany"
                if !d.glued =>
            {
                self.access(d)?
            }
            "can" | "cannot" | "canany" | "elsecan" | "elsecannot" | "elsecanany" if d.has_args => {
                self.access(d)?
            }
            "empty" => self.conditions(d)?,
            "include" => self.includes(d)?,
            "includeIf" | "includeWhen" | "includeUnless" | "includeFirst" | "each"
                if d.has_args =>
            {
                self.includes(d)?
            }
            "props" | "error" | "enderror" | "csrf" | "method" => self.forms(d)?,
            "aware" if d.has_args => self.forms(d)?,
            "extends" => self.layout(d)?,
            "fragment" if d.has_args => self.fragment(d)?,
            "endfragment" => self.fragment(d)?,
            "push" | "stack" | "endpush" | "once" | "endonce" | "endprepend" | "endPushOnce"
            | "endPrependOnce" => self.stacks(d)?,
            "prepend" | "pushOnce" | "prependOnce" if d.has_args => self.stacks(d)?,
            "section" | "yield" | "endsection" | "stop" | "show" | "append" | "overwrite" => {
                self.sections(d)?
            }
            "hasSection" | "sectionMissing" if d.has_args => self.sections(d)?,
            "parent" if !d.glued => self.sections(d)?,
            _ => {
                self.out.push('@');
                self.i += 1;
                return Ok(());
            }
        };
        self.i = after_directive(source, end);
        Ok(())
    }

    fn branching(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
            "if" | "elseif" | "foreach" | "forelse" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                match dir {
                    "if" => {
                        expression(name, source, i, arg)?;
                        self.stack.push(("if", false));
                        self.out.push_str(&format!("{{% if {arg} %}}"));
                    }
                    "elseif" => {
                        expression(name, source, i, arg)?;
                        if !matches!(
                            self.stack.last(),
                            Some((kind, false)) if BRANCHING.contains(kind)
                        ) {
                            return Err(error(name, source, i, "unexpected @elseif"));
                        }
                        self.out.push_str(&format!("{{% elif {arg} %}}"));
                    }
                    _ => {
                        let (iter, var) = arg.rsplit_once(" as ").ok_or_else(|| {
                            error(name, source, i, "expected 'collection as item'")
                        })?;
                        let iter = iteration_source(name, source, i, iter)?;
                        if var.trim().is_empty()
                            || var.trim().starts_with("__sword_")
                            || !var
                                .trim()
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '_')
                            || var
                                .trim()
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_ascii_digit())
                        {
                            return Err(error(name, source, i, "missing loop variable"));
                        }
                        self.stack.push((
                            if dir == "forelse" {
                                "forelse"
                            } else {
                                "foreach"
                            },
                            false,
                        ));
                        // Sword's own loop metadata lets `loop.index` outside a loop keep
                        // meaning caller data; `__sword_loop_meta` takes `loop` itself, so it is not rewritten.
                        self.out.push_str(&format!("{{% for {} in {} %}}{{% set __sword_loop = __sword_loop_meta(loop, (__sword_loop if __sword_loop is defined else none)) %}}", var.trim(), iter));
                    }
                }
            }
            "else" | "empty" => {
                // `@else` may follow `@if`, `@isset`, `@empty(...)` and `@unless`.
                let allowed: &[&str] = if dir == "else" {
                    BRANCHING
                } else {
                    &["forelse"]
                };
                match self.stack.last_mut() {
                    Some((kind, seen)) if allowed.contains(kind) && !*seen => *seen = true,
                    _ => return Err(error(name, source, i, "unexpected branch")),
                };
                self.out.push_str("{% else %}");
            }
            "endif" | "endforeach" | "endforelse" => {
                let expected = match dir {
                    "endif" => "if",
                    "endforeach" => "foreach",
                    _ => "forelse",
                };
                match self.stack.pop() {
                    Some((kind, seen)) if kind == expected && (kind != "forelse" || seen) => {}
                    _ => {
                        return Err(error(
                            name,
                            source,
                            i,
                            "unexpected or incomplete closing directive",
                        ));
                    }
                };
                self.out.push_str(if dir == "endif" {
                    "{% endif %}"
                } else {
                    "{% endfor %}"
                });
            }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }

    fn loop_control(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
            "break" | "continue" => {
                let is_loop = |(kind, empty): &&(&str, bool)| {
                    *kind == "foreach" || (*kind == "forelse" && !*empty)
                };
                // `@break` ends the nearest loop or `@switch`; `@continue` always
                // continues the nearest loop, even from inside a `@switch`.
                let nearest = self
                    .stack
                    .iter()
                    .rev()
                    .find(|entry| is_loop(entry) || entry.0 == "switch")
                    .map(|entry| entry.0);
                let condition = if d.has_args {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    expression(name, source, i, arg)?;
                    Some(arg)
                } else {
                    None
                };
                if dir == "break" && nearest == Some("switch") {
                    if !matches!(self.stack.last(), Some(("switch", _))) {
                        return Err(error(
                            name,
                            source,
                            i,
                            "@break in a @switch must be directly inside a @case or @default",
                        ));
                    }
                    let state = self
                        .switches
                        .last_mut()
                        .expect("switch state matches stack");
                    if !state.started {
                        return Err(error(name, source, i, "@break before the first @case"));
                    }
                    state.open += 1;
                    let id = state.id;
                    if let Some(condition) = condition {
                        self.out.push_str(&format!("{{% if {condition} %}}{{% set __sword_sd_{id} = true %}}{{% endif %}}{{% if not __sword_sd_{id} %}}"));
                    } else {
                        self.out.push_str(&format!(
                            "{{% set __sword_sd_{id} = true %}}{{% if not __sword_sd_{id} %}}"
                        ));
                    }
                } else {
                    if !self.stack.iter().any(|entry| is_loop(&entry)) {
                        return Err(error(name, source, i, "loop control outside a loop"));
                    }
                    match condition {
                        Some(condition) => self
                            .out
                            .push_str(&format!("{{% if {condition} %}}{{% {dir} %}}{{% endif %}}")),
                        None => self.out.push_str(&format!("{{% {dir} %}}")),
                    }
                }
            }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }

    fn switch(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
            "switch" if d.has_args => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                expression(name, source, i, arg)?;
                self.stack.push(("switch", false));
                self.switches.push(Switch {
                    id: i,
                    after: end,
                    started: false,
                    open: 0,
                    default_seen: false,
                });
                // Whitespace before the first case is rendered inside a block that never runs.
                self.out.push_str(&format!("{{% set __sword_sv_{i} = ({arg}) %}}{{% set __sword_sm_{i} = false %}}{{% set __sword_sd_{i} = false %}}{{% if false %}}"));
            }
            "case" | "default"
                if (dir == "case" && d.has_args) || (dir == "default" && !d.glued) =>
            {
                if !matches!(self.stack.last(), Some(("switch", _))) {
                    return Err(error(
                        name,
                        source,
                        i,
                        "@case and @default must be directly inside a @switch",
                    ));
                }
                let argument = if dir == "case" {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    expression(name, source, i, arg)?;
                    Some(arg)
                } else {
                    None
                };
                let state = self
                    .switches
                    .last_mut()
                    .expect("switch state matches stack");
                if state.default_seen {
                    return Err(error(name, source, i, "@default must be the last case"));
                }
                if state.started {
                    self.out.push_str(&"{% endif %}".repeat(state.open));
                } else {
                    if !source[state.after..i].trim().is_empty() {
                        return Err(error(
                            name,
                            source,
                            i,
                            "only whitespace may appear between @switch and its first @case",
                        ));
                    }
                    self.out.push_str("{% endif %}");
                    state.started = true;
                }
                state.open = 1;
                let id = state.id;
                match argument {
                        Some(arg) => self.out.push_str(&format!("{{% if not __sword_sd_{id} and (__sword_sm_{id} or __sword_sv_{id} == ({arg})) %}}{{% set __sword_sm_{id} = true %}}")),
                        None => {
                            state.default_seen = true;
                            self.out.push_str(&format!("{{% if not __sword_sd_{id} %}}"));
                        }
                    }
            }
            "endswitch" if !d.glued => {
                if !matches!(self.stack.last(), Some(("switch", _))) {
                    return Err(error(name, source, i, "unexpected @endswitch"));
                }
                self.stack.pop();
                let state = self.switches.pop().expect("switch state matches stack");
                if state.started {
                    self.out.push_str(&"{% endif %}".repeat(state.open));
                } else {
                    if !source[state.after..i].trim().is_empty() {
                        return Err(error(
                            name,
                            source,
                            i,
                            "only whitespace may appear between @switch and its first @case",
                        ));
                    }
                    self.out.push_str("{% endif %}");
                }
            }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }

    fn attribute(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
            "checked" | "selected" | "disabled" | "readonly" | "required" if d.has_args => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                expression(name, source, i, arg)?;
                self.out
                    .push_str(&format!("{{% if {arg} %}}{dir}{{% endif %}}"));
            }
            "class" | "style" if d.has_args => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                self.out
                    .push_str(&css_attribute(name, source, i, dir, arg)?);
            }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }

    fn conditions(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
            "isset" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                expression(name, source, i, arg)?;
                self.stack.push(("isset", false));
                self.out
                    .push_str(&format!("{{% if {arg} is defined and {arg} != none %}}"));
            }
            "endisset" | "endempty" => {
                let expected = if dir == "endisset" {
                    "isset"
                } else {
                    "empty_check"
                };
                if !matches!(self.stack.pop(), Some((kind, _)) if kind == expected) {
                    return Err(error(name, source, i, "unexpected closing directive"));
                }
                self.out.push_str("{% endif %}");
            }
            "empty" if source[end..].trim_start().starts_with('(') => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                expression(name, source, i, arg)?;
                self.stack.push(("empty_check", false));
                self.out
                    .push_str(&format!("{{% if {arg} is not defined or not ({arg}) %}}"));
            }
            "unless" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                expression(name, source, i, arg)?;
                self.stack.push(("unless", false));
                self.out.push_str(&format!("{{% if not ({arg}) %}}"));
            }
            "endunless" => {
                if !matches!(self.stack.pop(), Some(("unless", _))) {
                    return Err(error(name, source, i, "unexpected @endunless"));
                }
                self.out.push_str("{% endif %}");
            }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }

    /// `@env`, `@production`, `@session` and `@context`: values only the host can supply.
    fn host_values(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
            "env" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                let patterns = split_list(arg)
                    .filter(|parts| !parts.iter().all(|part| part.trim().is_empty()))
                    .ok_or_else(|| error(name, source, i, "@env expects environment names"))?;
                for pattern in &patterns {
                    expression(name, source, i, pattern.trim())?;
                }
                self.stack.push(("env", false));
                self.out
                    .push_str(&format!("{{% if __sword_env({}) %}}", arg.trim()));
            }
            "vite" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                let parts = split_list(arg)
                    .filter(|parts| parts.len() == 1 && !parts[0].trim().is_empty())
                    .ok_or_else(|| {
                        error(
                            name,
                            source,
                            i,
                            "@vite takes an entry or a list of entries; a build directory is not supported",
                        )
                    })?;
                expression(name, source, i, parts[0].trim())?;
                self.out
                    .push_str(&format!("{{{{ __sword_vite({}) }}}}", parts[0].trim()));
            }
            "viteReactRefresh" => self.out.push_str("{{ __sword_vite_refresh() }}"),
            "dd" => {
                return Err(error(
                    name,
                    source,
                    i,
                    "@dd is not supported because it would stop a render halfway; use @dump",
                ));
            }
            "dump" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                let parts = split_list(arg)
                    .filter(|parts| matches!(parts.len(), 1 | 2) && !parts[0].trim().is_empty())
                    .ok_or_else(|| {
                        error(
                            name,
                            source,
                            i,
                            "@dump takes a value and an optional list of field names to show",
                        )
                    })?;
                for part in &parts {
                    expression(name, source, i, part.trim())?;
                }
                // Without the `dump` feature the directive is compiled out entirely. With it,
                // the value is evaluated only inside the eligibility check.
                #[cfg(feature = "dump")]
                {
                    let fields = parts.get(1).map_or("none", |part| part.trim());
                    self.out.push_str(&format!(
                        "{{% if __sword_dump_enabled() %}}<pre class=\"sword-dump\">{{{{ __sword_dump({}, {fields}) }}}}</pre>{{% endif %}}",
                        parts[0].trim()
                    ));
                }
            }
            "production" => {
                self.stack.push(("production", false));
                self.out.push_str("{% if __sword_env(\"production\") %}");
            }
            "session" | "context" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                expression(name, source, i, arg.trim())?;
                self.stack.push((
                    if dir == "session" {
                        "session"
                    } else {
                        "context"
                    },
                    false,
                ));
                self.out.push_str(&format!(
                    "{{% with value = __sword_{dir}({}) %}}{{% if value is defined %}}",
                    arg.trim()
                ));
            }
            closing => {
                let expected = closing.trim_start_matches("end");
                if !matches!(self.stack.pop(), Some((kind, _)) if kind == expected) {
                    return Err(error(name, source, i, &format!("unexpected @{closing}")));
                }
                self.out
                    .push_str(if matches!(expected, "session" | "context") {
                        "{% endif %}{% endwith %}"
                    } else {
                        "{% endif %}"
                    });
            }
        }
        Ok(end)
    }

    /// `@auth`, `@guest` and the `@can` family, read from the `auth` view data.
    fn access(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        let arguments = if d.has_args && !dir.starts_with("end") {
            let (arg, next) = argument(name, source, end)?;
            end = next;
            Some(arg)
        } else {
            None
        };
        let split = |arg: &str, most: usize| -> Result<Vec<String>, Error> {
            let parts =
                split_list(arg).ok_or_else(|| error(name, source, i, "malformed argument list"))?;
            if parts.len() > most {
                return Err(error(name, source, i, "too many arguments"));
            }
            parts
                .into_iter()
                .map(|part| {
                    let part = part.trim();
                    expression(name, source, i, part)?;
                    Ok(part.to_owned())
                })
                .collect()
        };
        // The condition each opener or `@else...` form tests.
        let condition = match dir {
            "auth" | "guest" | "elseauth" | "elseguest" => {
                let guard = match arguments {
                    Some(arg) => split(arg, 1)?.pop().ok_or_else(|| {
                        error(name, source, i, &format!("@{dir} expects a guard name"))
                    })?,
                    None => "none".to_owned(),
                };
                let check = format!("__sword_auth_check(auth, {guard})");
                Some(if dir.ends_with("guest") {
                    format!("not {check}")
                } else {
                    check
                })
            }
            "can" | "cannot" | "elsecan" | "elsecannot" | "canany" | "elsecanany" => {
                let arg = arguments.unwrap_or_default();
                let parts = split(arg, 2)?;
                let (subject, first) = match parts.as_slice() {
                    [first] => ("none", first.as_str()),
                    [first, subject] => (subject.as_str(), first.as_str()),
                    _ => {
                        return Err(error(
                            name,
                            source,
                            i,
                            &format!("@{dir} expects an ability"),
                        ));
                    }
                };
                let any = dir.ends_with("any");
                let check = if any {
                    format!("__sword_can_any(auth, {first}, {subject})")
                } else {
                    format!("__sword_can(auth, {first}, {subject})")
                };
                Some(if dir.ends_with("cannot") {
                    format!("not {check}")
                } else {
                    check
                })
            }
            _ => None,
        };
        match (dir, condition) {
            ("auth" | "guest" | "can" | "cannot" | "canany", Some(condition)) => {
                self.stack.push((
                    match dir {
                        "auth" => "auth",
                        "guest" => "guest",
                        "can" => "can",
                        "cannot" => "cannot",
                        _ => "canany",
                    },
                    false,
                ));
                self.out.push_str(&format!("{{% if {condition} %}}"));
            }
            (_, Some(condition)) => {
                if !matches!(self.stack.last(), Some((kind, false)) if BRANCHING.contains(kind)) {
                    return Err(error(name, source, i, &format!("unexpected @{dir}")));
                }
                self.out.push_str(&format!("{{% elif {condition} %}}"));
            }
            (closing, None) => {
                let expected = closing.trim_start_matches("end");
                if !matches!(self.stack.pop(), Some((kind, _)) if kind == expected) {
                    return Err(error(name, source, i, &format!("unexpected @{closing}")));
                }
                self.out.push_str("{% endif %}");
            }
        }
        Ok(end)
    }

    fn forms(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        match dir {
                "aware" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                self.out.push_str(&aware_props(name, source, i, arg)?);
            }
            "props" if self.typed_here() => {
                return Err(error(
                    name,
                    source,
                    i,
                    "@props is not allowed in a typed component; declare props in Rust",
                ));
            }
            "props" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    self.out.push_str(&prop_defaults(name, source, i, arg)?);
                }
                "error" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    let mut args = arg.split(',').map(str::trim);
                    let field = args.next().unwrap_or_default();
                    let bag = args.next();
                    if args.next().is_some() {
                        return Err(error(name, source, i, "expected a field and optional validation bag"));
                    }
                    let literal = |value: &str| -> Option<String> {
                        if value.len() < 2 || !((value.starts_with('\'') && value.ends_with('\'')) || (value.starts_with('"') && value.ends_with('"'))) {
                            return None;
                        }
                        let value = &value[1..value.len()-1];
                        (!value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).then(|| value.to_owned())
                    };
                    let field = literal(field).ok_or_else(|| error(name, source, i, "invalid quoted validation field"))?;
                    let bag = bag.map(|value| literal(value).ok_or_else(|| error(name, source, i, "invalid quoted validation bag"))).transpose()?;
                    let values = match bag.as_deref() {
                        None | Some("default") => format!("errors[\"{field}\"]"),
                        Some(bag) => format!("form_errors[\"{bag}\"][\"{field}\"]"),
                    };
                    let bag_guard = bag.as_deref().filter(|bag| *bag != "default").map(|bag| format!("form_errors[\"{bag}\"] is defined and ")).unwrap_or_default();
                    self.stack.push(("error", false));
                    self.out.push_str(&format!("{{% if {bag_guard}{values} is defined and {values} %}}{{% with message = {values}[0] %}}"));
                }
                "enderror" => {
                    if !matches!(self.stack.pop(), Some(("error", _))) { return Err(error(name, source, i, "unexpected @enderror")); }
                    self.out.push_str("{% endwith %}{% endif %}");
                }
                "csrf" => self.out.push_str(
                    "<input type=\"hidden\" name=\"_token\" value=\"{{ __sword_csrf_token(__sword_csrf) }}\" autocomplete=\"off\">",
                ),
                "method" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    expression(name, source, i, arg)?;
                    self.out.push_str(&format!(
                        "<input type=\"hidden\" name=\"_method\" value=\"{{{{ {arg} }}}}\">"
                    ));
                }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }

    /// `@include` and its conditional forms, and `@each`.
    ///
    /// The included view shares the including template's scope; any data object adds to
    /// it and shadows it, with values evaluated in the including scope. Dependencies in
    /// branches that do not run are never opened.
    fn includes(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        let (arg, next) = argument(name, source, end)?;
        end = next;
        let (line, column) = line_column(source, i);
        let parts =
            split_list(arg).ok_or_else(|| error(name, source, i, "unbalanced arguments"))?;
        let expect = |count: std::ops::RangeInclusive<usize>, shape: &str| {
            if count.contains(&parts.len()) {
                Ok(())
            } else {
                Err(error(name, source, i, shape))
            }
        };
        let bind = |data: Option<&&str>| -> Result<(String, &'static str), Error> {
            Ok(with_bindings(&match data {
                Some(data) => include_data(name, source, i, data)?,
                None => Vec::new(),
            }))
        };
        match dir {
            "include" => {
                expect(
                    1..=2,
                    "expected @include('view') or @include('view', {...})",
                )?;
                let view = view_name(name, source, i, parts[0])?;
                let (open, close) = bind(parts.get(1))?;
                self.out
                    .push_str(&format!("{open}{}{close}", include(view, line, column)));
            }
            "includeIf" => {
                expect(
                    1..=2,
                    "expected @includeIf('view') or @includeIf('view', {...})",
                )?;
                let view = view_name(name, source, i, parts[0])?;
                let (open, close) = bind(parts.get(1))?;
                self.out.push_str(&format!(
                    "{{% if __sword_exists(\"{view}\") %}}{open}{}{close}{{% endif %}}",
                    include(view, line, column)
                ));
            }
            "includeWhen" | "includeUnless" => {
                expect(2..=3, "expected a condition, a view name and optional data")?;
                expression(name, source, i, parts[0])?;
                let view = view_name(name, source, i, parts[1])?;
                let (open, close) = bind(parts.get(2))?;
                let test = if dir == "includeWhen" { "" } else { "not " };
                self.out.push_str(&format!(
                    "{{% if {test}({}) %}}{open}{}{close}{{% endif %}}",
                    parts[0].trim(),
                    include(view, line, column)
                ));
            }
            "includeFirst" => {
                expect(
                    1..=2,
                    "expected @includeFirst(['a', 'b']) with optional data",
                )?;
                let list = parts[0]
                    .trim()
                    .strip_prefix('[')
                    .and_then(|rest| rest.strip_suffix(']'))
                    .ok_or_else(|| error(name, source, i, "expected a list of view names"))?;
                let mut views = Vec::new();
                for item in split_list(list)
                    .ok_or_else(|| error(name, source, i, "unbalanced arguments"))?
                {
                    if item.trim().is_empty() && !views.is_empty() {
                        continue; // trailing comma
                    }
                    views.push(view_name(name, source, i, item)?);
                }
                if views.is_empty() {
                    return Err(error(name, source, i, "expected at least one view name"));
                }
                let (open, close) = bind(parts.get(1))?;
                let mut chain = String::new();
                for (index, view) in views.iter().enumerate() {
                    let keyword = if index == 0 { "if" } else { "elif" };
                    chain.push_str(&format!(
                        "{{% {keyword} __sword_exists(\"{view}\") %}}{}",
                        include(view, line, column)
                    ));
                }
                let names = views.join(", ");
                chain.push_str(&format!(
                    "{{% else %}}{{{{ __sword_none_exist(\"{names}\") }}}}{{% endif %}}"
                ));
                self.out.push_str(&format!("{open}{chain}{close}"));
            }
            _ => {
                expect(
                    3..=4,
                    "expected @each('view', items, 'item') with an optional empty view",
                )?;
                let view = view_name(name, source, i, parts[0])?;
                let items = iteration_source(name, source, i, parts[1])?;
                let item = parts[2].trim();
                let item = item
                    .len()
                    .checked_sub(2)
                    .filter(|_| {
                        (item.starts_with('\'') && item.ends_with('\''))
                            || (item.starts_with('"') && item.ends_with('"'))
                    })
                    .map(|_| &item[1..item.len() - 1])
                    .filter(|item| is_binding_name(item) && *item != "key")
                    .ok_or_else(|| {
                        error(
                            name,
                            source,
                            i,
                            "@each needs a quoted item name other than `key`",
                        )
                    })?;
                let empty = match parts.get(3) {
                    None => String::new(),
                    Some(empty) => {
                        let literal = empty.trim();
                        let text = literal
                            .strip_prefix('\'')
                            .and_then(|rest| rest.strip_suffix('\''))
                            .or_else(|| {
                                literal
                                    .strip_prefix('"')
                                    .and_then(|rest| rest.strip_suffix('"'))
                            })
                            .ok_or_else(|| {
                                error(name, source, i, "expected a quoted empty view")
                            })?;
                        if let Some(raw) = text.strip_prefix("raw|") {
                            let encoded = serde_json::to_string(raw)
                                .expect("string serialization is infallible");
                            format!("{{{{ {encoded}|safe }}}}")
                        } else {
                            include(view_name(name, source, i, literal)?, line, column)
                        }
                    }
                };
                self.out.push_str(&format!(
                    "{{% set __sword_each_{i} = __sword_each({items}) %}}{{% if __sword_each_{i} %}}{{% for __sword_ek_{i}, __sword_ev_{i} in __sword_each_{i} %}}{{% with {item} = __sword_ev_{i}, key = __sword_ek_{i} %}}{}{{% endwith %}}{{% endfor %}}{{% else %}}{empty}{{% endif %}}",
                    include(view, line, column)
                ));
            }
        }
        Ok(end)
    }

    /// Each definition replaces the `@parent` marker left by an
    /// earlier one, so a child's section wraps the layout's default.
    fn sections(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        let section_name = |literal: &str| -> Result<String, Error> {
            let literal = literal.trim();
            let quoted = literal.len() >= 2
                && ((literal.starts_with('\'') && literal.ends_with('\''))
                    || (literal.starts_with('"') && literal.ends_with('"')));
            if !quoted {
                return Err(error(name, source, i, "expected a quoted name"));
            }
            let value = &literal[1..literal.len() - 1];
            if value.is_empty()
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err(error(name, source, i, "invalid template or section name"));
            }
            Ok(value.to_owned())
        };
        match dir {
            "section" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                let parts = split_list(arg)
                    .ok_or_else(|| error(name, source, i, "unbalanced arguments"))?;
                match parts.as_slice() {
                    [only] => {
                        let value = section_name(only)?;
                        self.stack.push(("section", false));
                        self.sections.push((value, i));
                        self.out
                            .push_str(&format!("{{% set __sword_section_{i} %}}"));
                    }
                    [first, content] => {
                        // The inline form has no closing tag; its content is escaped.
                        let value = section_name(first)?;
                        expression(name, source, i, content)?;
                        self.out.push_str(&format!(
                            "{{% set __sword_section_result_{i} = __sword_section(\"{value}\", (({})|e), \"stop\") %}}",
                            content.trim()
                        ));
                    }
                    _ => {
                        return Err(error(
                            name,
                            source,
                            i,
                            "expected @section('name') or @section('name', content)",
                        ));
                    }
                }
            }
            "yield" => {
                let (arg, next) = argument(name, source, end)?;
                end = next;
                let parts = split_list(arg)
                    .ok_or_else(|| error(name, source, i, "unbalanced arguments"))?;
                match parts.as_slice() {
                    [only] => {
                        let value = section_name(only)?;
                        self.out
                            .push_str(&format!("{{{{ __sword_yield(\"{value}\") }}}}"));
                    }
                    [first, default] => {
                        let value = section_name(first)?;
                        expression(name, source, i, default)?;
                        self.out.push_str(&format!(
                            "{{{{ __sword_yield(\"{value}\", {}) }}}}",
                            default.trim()
                        ));
                    }
                    _ => {
                        return Err(error(
                            name,
                            source,
                            i,
                            "expected @yield('name') or @yield('name', default)",
                        ));
                    }
                }
            }
            "endsection" | "stop" | "show" | "append" | "overwrite" => {
                if !matches!(self.stack.last(), Some(("section", _))) {
                    return Err(error(name, source, i, &format!("unexpected @{dir}")));
                }
                self.stack.pop();
                let (section, id) = self
                    .sections
                    .pop()
                    .expect("section stack matches directives");
                let mode = match dir {
                    "overwrite" => "overwrite",
                    "append" => "append",
                    _ => "stop",
                };
                self.out.push_str(&format!("{{% endset %}}{{% set __sword_section_result_{id} = __sword_section(\"{section}\", __sword_section_{id}, \"{mode}\") %}}"));
                if dir == "show" {
                    self.out
                        .push_str(&format!("{{{{ __sword_yield(\"{section}\") }}}}"));
                }
            }
            "parent" => {
                let Some((section, _)) = self.sections.last() else {
                    return Err(error(name, source, i, "@parent outside a section"));
                };
                self.out
                    .push_str(&format!("{{{{ __sword_parent(\"{section}\") }}}}"));
            }
            _ => {
                // `@hasSection` and `@sectionMissing`, closed by `@endif`.
                let (arg, next) = argument(name, source, end)?;
                end = next;
                let value = section_name(arg)?;
                let test = if dir == "hasSection" { "" } else { "not " };
                self.stack.push(("if", false));
                self.out.push_str(&format!(
                    "{{% if {test}__sword_has_section(\"{value}\") %}}"
                ));
            }
        }
        Ok(end)
    }

    fn layout(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        debug_assert_eq!(dir, "extends");
        let (arg, next) = argument(name, source, end)?;
        end = next;
        let value = view_name(name, source, i, arg)?;
        let (line, column) = line_column(source, i);
        self.out.push_str(&format!("{{% set __sword_extends = __sword_enter(\"{value}\", {line}, {column}) %}}{{% extends \"{value}\" %}}"));
        Ok(end)
    }

    /// `@fragment('name')` ... `@endfragment` prints its body in place and also records it,
    /// so a caller can ask for the fragment alone.
    fn fragment(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        if dir == "fragment" {
            let (arg, next) = argument(name, source, end)?;
            end = next;
            let literal = arg.trim();
            let quoted = literal.len() >= 2
                && ((literal.starts_with('\'') && literal.ends_with('\''))
                    || (literal.starts_with('"') && literal.ends_with('"')));
            let value = if quoted {
                &literal[1..literal.len() - 1]
            } else {
                ""
            };
            if !quoted {
                return Err(error(name, source, i, "expected a quoted fragment name"));
            }
            if value.is_empty()
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err(error(name, source, i, "invalid fragment name"));
            }
            self.stack.push(("fragment", false));
            self.fragments.push((value.to_owned(), i));
            self.out
                .push_str(&format!("{{% set __sword_fragment_{i} %}}"));
        } else {
            if !matches!(self.stack.last(), Some(("fragment", _))) {
                return Err(error(name, source, i, "unexpected @endfragment"));
            }
            self.stack.pop();
            let (value, id) = self
                .fragments
                .pop()
                .expect("fragment stack matches directives");
            self.out.push_str(&format!(
                "{{% endset %}}{{{{ __sword_fragment(\"{value}\", __sword_fragment_{id}) }}}}"
            ));
        }
        Ok(end)
    }

    /// Stacks: `@push`, `@prepend`, their `Once` forms, `@stack` and `@once`.
    ///
    /// A once key is a quoted literal shared by every template in the render; without
    /// one the block is keyed by its position in its own template.
    fn stacks(&mut self, d: Directive) -> Result<usize, Error> {
        let (name, source) = (self.name, self.source);
        let (dir, i, mut end) = (d.name, d.start, d.end);
        let literal = |text: &str, what: &str, extra: &[char]| -> Result<String, Error> {
            let text = text.trim();
            let quoted = text.len() >= 2
                && ((text.starts_with('\'') && text.ends_with('\''))
                    || (text.starts_with('"') && text.ends_with('"')));
            if !quoted {
                return Err(error(name, source, i, &format!("expected a quoted {what}")));
            }
            let value = &text[1..text.len() - 1];
            if value.is_empty()
                || !value.chars().all(|c| {
                    c.is_ascii_alphanumeric() || c == '_' || c == '-' || extra.contains(&c)
                })
            {
                return Err(error(name, source, i, &format!("invalid {what}")));
            }
            Ok(value.to_owned())
        };
        let arguments = |end: &mut usize| -> Result<Vec<String>, Error> {
            let (arg, next) = argument(name, source, *end)?;
            *end = next;
            split_list(arg)
                .map(|parts| parts.into_iter().map(str::to_owned).collect())
                .ok_or_else(|| error(name, source, i, "unbalanced arguments"))
        };
        match dir {
            "push" | "prepend" | "pushOnce" | "prependOnce" => {
                let parts = arguments(&mut end)?;
                let once = dir.ends_with("Once");
                let max = if once { 2 } else { 1 };
                if parts.is_empty() || parts.len() > max {
                    let shape = if once {
                        format!("expected @{dir}('stack') or @{dir}('stack', 'key')")
                    } else {
                        format!("expected @{dir}('stack')")
                    };
                    return Err(error(name, source, i, &shape));
                }
                let stack = literal(&parts[0], "stack name", &[])?;
                let kind = match dir {
                    "push" => "push",
                    "prepend" => "prepend",
                    "pushOnce" => "pushonce",
                    _ => "prependonce",
                };
                if once {
                    let test = match parts.get(1) {
                        Some(key) => format!(
                            "__sword_once_key(\"{}\")",
                            literal(key, "once key", &['.', ':'])?
                        ),
                        None => format!("__sword_once({i})"),
                    };
                    self.out.push_str(&format!("{{% if {test} %}}"));
                }
                self.stack.push((kind, false));
                self.pushes.push((stack, i, kind));
                self.out.push_str(&format!("{{% set __sword_push_{i} %}}"));
            }
            "endpush" | "endprepend" | "endPushOnce" | "endPrependOnce" => {
                let expected = match dir {
                    "endpush" => "push",
                    "endprepend" => "prepend",
                    "endPushOnce" => "pushonce",
                    _ => "prependonce",
                };
                if !matches!(self.stack.last(), Some((kind, _)) if *kind == expected) {
                    return Err(error(name, source, i, &format!("unexpected @{dir}")));
                }
                self.stack.pop();
                let (value, id, kind) = self.pushes.pop().expect("push stack matches directives");
                let function = if kind.starts_with("prepend") {
                    "__sword_prepend"
                } else {
                    "__sword_push"
                };
                self.out.push_str(&format!("{{% endset %}}{{% set __sword_result_{id} = {function}(\"{value}\", __sword_push_{id}) %}}"));
                if kind.ends_with("once") {
                    self.out.push_str("{% endif %}");
                }
            }
            "stack" => {
                let parts = arguments(&mut end)?;
                match parts.as_slice() {
                    [only] => {
                        let stack = literal(only, "stack name", &[])?;
                        self.out
                            .push_str(&format!("{{{{ __sword_stack(\"{stack}\") }}}}"));
                    }
                    [first, default] => {
                        let stack = literal(first, "stack name", &[])?;
                        let default = default.trim();
                        let text = default
                            .strip_prefix('\'')
                            .and_then(|rest| rest.strip_suffix('\''))
                            .or_else(|| {
                                default
                                    .strip_prefix('"')
                                    .and_then(|rest| rest.strip_suffix('"'))
                            })
                            .ok_or_else(|| {
                                error(
                                    name,
                                    source,
                                    i,
                                    "the @stack default must be a quoted literal",
                                )
                            })?;
                        let encoded = serde_json::to_string(text)
                            .expect("string serialization is infallible");
                        self.out
                            .push_str(&format!("{{{{ __sword_stack(\"{stack}\", {encoded}) }}}}"));
                    }
                    _ => {
                        return Err(error(
                            name,
                            source,
                            i,
                            "expected @stack('name') or @stack('name', 'default')",
                        ));
                    }
                }
            }
            "once" => {
                let test = if d.has_args {
                    let parts = arguments(&mut end)?;
                    match parts.as_slice() {
                        [key] => format!(
                            "__sword_once_key(\"{}\")",
                            literal(key, "once key", &['.', ':'])?
                        ),
                        _ => return Err(error(name, source, i, "expected @once or @once('key')")),
                    }
                } else {
                    format!("__sword_once({i})")
                };
                self.stack.push(("once", false));
                self.out.push_str(&format!("{{% if {test} %}}"));
            }
            "endonce" => {
                if !matches!(self.stack.pop(), Some(("once", _))) {
                    return Err(error(name, source, i, "unexpected @endonce"));
                }
                self.out.push_str("{% endif %}");
            }
            _ => unreachable!("routed by directive()"),
        }
        Ok(end)
    }
}
