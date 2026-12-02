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

fn component_tag(
    name: &str,
    source: &str,
    start: usize,
) -> Result<(String, String, usize, bool), Error> {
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
    let mut paired = false;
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
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-'))
        {
            i += 1;
        }
        let prop = source[prop_start..i].replace('-', "_");
        if prop.is_empty()
            || prop.as_bytes()[0].is_ascii_digit()
            || prop == "slot"
            || prop.starts_with("__sword")
            || !seen.insert(prop.clone())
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
            value.to_owned()
        } else {
            serde_json::to_string(value)?
        };
        props.push(format!("{prop} = {value}"));
        i += 1;
    }
    let component_name = format!("components.{tag}");
    let compiled = if paired {
        props.push("__sword_slot = \"\"".to_owned());
        format!("{{% with {} %}}{{% set slot %}}", props.join(", "))
    } else {
        props.push("slot = \"\"".to_owned());
        format!(
            "{{% with {} %}}{{% include \"{component_name}\" %}}{{% endwith %}}",
            props.join(", ")
        )
    };
    Ok((compiled, component_name, i, paired))
}

pub(crate) fn translate(name: &str, source: &str) -> Result<(String, Vec<String>), Error> {
    let mut dependencies = Vec::new();
    let mut out = String::new();
    let mut stack: Vec<(&str, bool)> = Vec::new();
    let mut components: Vec<(String, bool)> = Vec::new();
    let mut i = 0;
    while i < source.len() {
        let rest = &source[i..];
        if rest.starts_with("{{--") {
            let end = rest
                .find("--}}")
                .ok_or_else(|| error(name, source, i, "unclosed comment"))?
                + 4;
            for c in rest[..end].chars() {
                if c == '\n' {
                    out.push('\n');
                }
            }
            i += end;
            continue;
        }
        if rest.starts_with("<x-slot") {
            let end = rest
                .find('>')
                .ok_or_else(|| error(name, source, i, "unclosed slot tag"))?;
            let tag = rest[..=end].trim();
            let value = tag
                .strip_prefix("<x-slot")
                .and_then(|v| v.strip_suffix('>'))
                .unwrap_or("")
                .trim();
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
            let slot = &value[1..value.len() - 1];
            if slot.is_empty()
                || slot == "slot"
                || slot.starts_with("__sword")
                || !slot.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                || slot.as_bytes()[0].is_ascii_digit()
            {
                return Err(error(name, source, i, "invalid slot name"));
            }
            match components.last_mut() {
                Some((_, active)) if !*active => *active = true,
                _ => {
                    return Err(error(
                        name,
                        source,
                        i,
                        "slot outside a component or nested directly in a slot",
                    ));
                }
            }
            out.push_str(&format!("{{% endset %}}{{% set __sword_slot = (__sword_slot ~ slot)|safe %}}{{% set {slot} %}}"));
            i += end + 1;
            continue;
        }
        if rest.starts_with("</x-slot>") {
            match components.last_mut() {
                Some((_, active)) if *active => *active = false,
                _ => return Err(error(name, source, i, "unexpected slot closing tag")),
            }
            out.push_str("{% endset %}{% set slot %}");
            i += "</x-slot>".len();
            continue;
        }
        if let Some(closing) = rest.strip_prefix("</x-") {
            let end = closing
                .find('>')
                .ok_or_else(|| error(name, source, i, "unclosed component closing tag"))?;
            let tag = &closing[..end];
            match components.pop() {
                Some((component, false)) if component == format!("components.{tag}") => {
                    out.push_str(&format!("{{% endset %}}{{% set slot = (__sword_slot ~ slot)|safe %}}{{% include \"{component}\" %}}{{% endwith %}}"));
                }
                _ => return Err(error(name, source, i, "mismatched component closing tag")),
            }
            i += end + 5;
            continue;
        }
        if rest.starts_with("<x-") {
            let (compiled, component, end, paired) = component_tag(name, source, i)?;
            dependencies.push(component.clone());
            if paired {
                components.push((component, false));
            }
            out.push_str(&compiled);
            i = end;
            continue;
        }
        if rest.starts_with("{{") {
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
            expression(name, source, i + 2, &rest[2..end])?;
            out.push_str(&rest[..end + 2]);
            i += end + 2;
            continue;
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
            out.push('@');
            i += 2;
            continue;
        }
        if let Some(stripped) = rest.strip_prefix('@') {
            let len = stripped
                .bytes()
                .take_while(|b| b.is_ascii_alphabetic())
                .count();
            let dir = &rest[1..1 + len];
            let mut end = i + 1 + len;
            match dir {
                "if" | "elseif" | "foreach" | "forelse" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    match dir {
                        "if" => {
                            expression(name, source, i, arg)?;
                            stack.push(("if", false));
                            out.push_str(&format!("{{% if {arg} %}}"));
                        }
                        "elseif" => {
                            expression(name, source, i, arg)?;
                            if !matches!(stack.last(), Some(("if", false))) {
                                return Err(error(name, source, i, "unexpected @elseif"));
                            }
                            out.push_str(&format!("{{% elif {arg} %}}"));
                        }
                        _ => {
                            let (iter, var) = arg.rsplit_once(" as ").ok_or_else(|| {
                                error(name, source, i, "expected 'collection as item'")
                            })?;
                            expression(name, source, i, iter)?;
                            if var.trim().is_empty() || !var.trim().chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || var.trim().chars().next().is_some_and(|c| c.is_ascii_digit()) {
                                return Err(error(name, source, i, "missing loop variable"));
                            }
                            stack.push((
                                if dir == "forelse" {
                                    "forelse"
                                } else {
                                    "foreach"
                                },
                                false,
                            ));
                            out.push_str(&format!("{{% for {} in {} %}}", var.trim(), iter.trim()));
                        }
                    }
                }
                "error" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    let field = arg.trim();
                    if field.len() < 2 || !((field.starts_with('\'') && field.ends_with('\'')) || (field.starts_with('"') && field.ends_with('"'))) {
                        return Err(error(name, source, i, "expected a quoted validation field"));
                    }
                    let field = &field[1..field.len() - 1];
                    if field.is_empty() || !field.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
                        return Err(error(name, source, i, "invalid validation field"));
                    }
                    stack.push(("error", false));
                    out.push_str(&format!("{{% if errors[\"{field}\"] is defined and errors[\"{field}\"] %}}{{% with message = errors[\"{field}\"][0] %}}"));
                }
                "enderror" => {
                    if !matches!(stack.pop(), Some(("error", _))) { return Err(error(name, source, i, "unexpected @enderror")); }
                    out.push_str("{% endwith %}{% endif %}");
                }
                "csrf" => out.push_str(
                    "<input type=\"hidden\" name=\"_token\" value=\"{{ __sword_csrf }}\" autocomplete=\"off\">",
                ),
                "method" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    expression(name, source, i, arg)?;
                    out.push_str(&format!(
                        "<input type=\"hidden\" name=\"_method\" value=\"{{{{ {arg} }}}}\">"
                    ));
                }
                "include" | "extends" | "section" | "yield" => {
                    let (arg, next) = argument(name, source, end)?;
                    end = next;
                    let literal = arg.trim();
                    if literal.len() < 2
                        || !((literal.starts_with('\'') && literal.ends_with('\''))
                            || (literal.starts_with('"') && literal.ends_with('"')))
                    {
                        return Err(error(name, source, i, "expected a quoted name"));
                    }
                    let value = &literal[1..literal.len() - 1];
                    if value.is_empty()
                        || !value.chars().all(|c| {
                            c.is_ascii_alphanumeric()
                                || c == '_'
                                || c == '-'
                                || (matches!(dir, "include" | "extends") && c == '.')
                        })
                    {
                        return Err(error(name, source, i, "invalid template or section name"));
                    }
                    match dir {
                        "include" | "extends" => {
                            dependencies.push(value.to_owned());
                            out.push_str(&format!("{{% {dir} \"{value}\" %}}"))
                        }
                        "section" => {
                            stack.push(("section", false));
                            out.push_str(&format!("{{% block {value} %}}"));
                        }
                        _ => out.push_str(&format!("{{% block {value} %}}{{% endblock %}}")),
                    }
                }
                "endsection" => {
                    if !matches!(stack.pop(), Some(("section", _))) {
                        return Err(error(name, source, i, "unexpected @endsection"));
                    }
                    out.push_str("{% endblock %}");
                }
                "else" | "empty" => {
                    let expected = if dir == "else" { "if" } else { "forelse" };
                    match stack.last_mut() {
                        Some((kind, seen)) if *kind == expected && !*seen => *seen = true,
                        _ => return Err(error(name, source, i, "unexpected branch")),
                    };
                    out.push_str("{% else %}");
                }
                "endif" | "endforeach" | "endforelse" => {
                    let expected = match dir {
                        "endif" => "if",
                        "endforeach" => "foreach",
                        _ => "forelse",
                    };
                    match stack.pop() {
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
                    out.push_str(if dir == "endif" {
                        "{% endif %}"
                    } else {
                        "{% endfor %}"
                    });
                }
                _ => {
                    out.push('@');
                    i += 1;
                    continue;
                }
            }
            i = end;
            continue;
        }
        let ch = rest.chars().next().expect("nonempty");
        out.push(ch);
        i += ch.len_utf8();
    }
    if !components.is_empty() {
        return Err(error(name, source, source.len(), "unclosed component tag"));
    }
    if !stack.is_empty() {
        return Err(error(name, source, source.len(), "unclosed directive"));
    }
    Ok((out, dependencies))
}
