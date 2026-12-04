use std::ops::Range;

#[derive(Debug, Clone)]
struct Span {
    generated: Range<usize>,
    original: usize,
    exact: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct SourceMap {
    original: String,
    spans: Vec<Span>,
    contexts: Vec<(Range<usize>, usize)>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Location {
    pub line: usize,
    pub column: Option<usize>,
    pub offset: usize,
}

impl SourceMap {
    pub fn new(source: &str) -> Self {
        Self {
            original: source.to_owned(),
            spans: Vec::new(),
            contexts: Vec::new(),
        }
    }

    pub fn rewrite_loop_fields(&mut self, text: &mut String) {
        let mut edits = Vec::new();
        let mut i = 0;
        let mut tag = false;
        let mut quote = None;
        let mut escaped = false;
        while i < text.len() {
            let tail = &text[i..];
            if !tag && (tail.starts_with("{{") || tail.starts_with("{%")) {
                tag = true;
                i += 2;
                continue;
            }
            if tag && quote.is_none() && (tail.starts_with("}}") || tail.starts_with("%}")) {
                tag = false;
                i += 2;
                continue;
            }
            let c = tail.chars().next().unwrap();
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
            } else if tag && (c == '\'' || c == '"') {
                quote = Some(c);
            } else if tag {
                let mut replaced = false;
                // Inside a Sword loop (including includes it reaches) use its metadata;
                // elsewhere `loop` is ordinary caller data.
                for (from, to) in [
                    (
                        "loop.iteration",
                        "(__sword_loop if __sword_loop is defined else loop).iteration",
                    ),
                    (
                        "loop.index",
                        "(__sword_loop if __sword_loop is defined else loop).index",
                    ),
                    (
                        "loop.remaining",
                        "(__sword_loop if __sword_loop is defined else loop).remaining",
                    ),
                    (
                        "loop.count",
                        "(__sword_loop if __sword_loop is defined else loop).count",
                    ),
                    (
                        "loop.even",
                        "(__sword_loop if __sword_loop is defined else loop).even",
                    ),
                    (
                        "loop.odd",
                        "(__sword_loop if __sword_loop is defined else loop).odd",
                    ),
                    (
                        "loop.depth",
                        "(__sword_loop if __sword_loop is defined else loop).depth",
                    ),
                    (
                        "loop.parent",
                        "(__sword_loop if __sword_loop is defined else loop).parent",
                    ),
                ] {
                    let before = text[..i].chars().next_back();
                    let after = tail.strip_prefix(from).and_then(|s| s.chars().next());
                    if tail.starts_with(from)
                        && !before
                            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
                        && !after.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                    {
                        replaced = true;
                        edits.push((i, from.len(), to));
                        i += from.len();
                        break;
                    }
                }
                if replaced {
                    continue;
                }
            }
            i += c.len_utf8();
        }
        for (at, old_len, replacement) in edits.into_iter().rev() {
            let end = at + old_len;
            let delta = replacement.len() as isize - old_len as isize;
            let mut mapped = Vec::new();
            for span in self.spans.drain(..) {
                if span.generated.end <= at {
                    mapped.push(span);
                    continue;
                }
                if span.generated.start >= end {
                    mapped.push(Span {
                        generated: span.generated.start.checked_add_signed(delta).unwrap()
                            ..span.generated.end.checked_add_signed(delta).unwrap(),
                        ..span
                    });
                    continue;
                }
                if span.exact {
                    if span.generated.start < at {
                        mapped.push(Span {
                            generated: span.generated.start..at,
                            original: span.original,
                            exact: true,
                        });
                    }
                    let start = span.generated.start.max(at);
                    mapped.push(Span {
                        generated: at..at + replacement.len(),
                        original: span.original + start - span.generated.start,
                        exact: false,
                    });
                    if span.generated.end > end {
                        mapped.push(Span {
                            generated: at + replacement.len()
                                ..span.generated.end.checked_add_signed(delta).unwrap(),
                            original: span.original + end - span.generated.start,
                            exact: true,
                        });
                    }
                } else {
                    mapped.push(Span {
                        generated: span.generated.start.min(at)
                            ..span
                                .generated
                                .end
                                .checked_add_signed(delta)
                                .unwrap()
                                .max(at + replacement.len()),
                        ..span
                    });
                }
            }
            self.spans = mapped;
            text.replace_range(at..end, replacement);
        }
    }

    pub fn record(&mut self, from: usize, to: usize, output: &str, output_from: usize) {
        let generated = output_from..output.len();
        if generated.is_empty() {
            return;
        }
        let original = &self.original[from..to];
        let emitted = &output[generated.clone()];
        let exact = original == emitted;
        if let Some(last) = self.spans.last_mut()
            && exact
            && last.exact
            && last.generated.end == output_from
            && last.original + last.generated.len() == from
        {
            last.generated.end = output.len();
            return;
        }
        self.spans.push(Span {
            generated: generated.clone(),
            original: from,
            exact,
        });
        if exact {
            return;
        }
        let mut exact_spans = Vec::new();
        let mut boundary_spans = Vec::new();
        let mut add = |expression: &str, original_offset: usize, prefix: &str, suffix: &str| {
            if expression.is_empty() {
                return;
            }
            let needle = format!("{prefix}{expression}{suffix}");
            for (at, _) in emitted.match_indices(&needle) {
                let begin = output_from + at + prefix.len();
                exact_spans.push(Span {
                    generated: begin..begin + expression.len(),
                    original: original_offset,
                    exact: true,
                });
            }
        };
        if (original.starts_with("@if") || original.starts_with("@elseif"))
            && let (Some(open), Some(close)) = (original.find('('), original.rfind(')'))
            && open < close
        {
            let raw = &original[open + 1..close];
            let expr = raw.trim();
            let source_offset = from + open + 1 + (raw.len() - raw.trim_start().len());
            let prefix = if original.starts_with("@elseif") {
                "elif "
            } else {
                "if "
            };
            add(raw, from + open + 1, prefix, " %}");
            add(expr, source_offset, prefix, " %}");
            let head = format!("{prefix}{raw}");
            if let (Some(at), Some(end)) = (emitted.find(&head), emitted.rfind("%}")) {
                let begin = at + head.len();
                if begin <= end {
                    boundary_spans.push(Span {
                        generated: output_from + begin..output_from + end + 2,
                        original: from + close,
                        exact: false,
                    });
                }
            }
        }
        if (original.starts_with("@foreach") || original.starts_with("@forelse"))
            && let (Some(open), Some(close)) = (original.find('('), original.rfind(')'))
            && open < close
            && let Some((iter, var)) = original[open + 1..close].rsplit_once(" as ")
        {
            let item = var.trim();
            let collection = iter.trim();
            let item_offset =
                from + open + 1 + iter.len() + 4 + (var.len() - var.trim_start().len());
            let collection_offset = from + open + 1 + (iter.len() - iter.trim_start().len());
            add(item, item_offset, "for ", &format!(" in {collection}"));
            add(
                collection,
                collection_offset,
                &format!("for {item} in "),
                "",
            );
        }
        if original.starts_with("@method")
            && let (Some(open), Some(close)) = (original.find('('), original.rfind(')'))
            && open < close
        {
            let raw = &original[open + 1..close];
            add(raw, from + open + 1, "{{ ", "");
        }
        let attribute_defaults =
            original.starts_with("{{") && original.contains("attributes.merge(");
        if original.starts_with("@props") || attribute_defaults {
            let mut arrows = Vec::new();
            let mut quote = None;
            let mut escaped = false;
            for (index, c) in original.char_indices() {
                if let Some(q) = quote {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == q {
                        quote = None;
                    }
                } else if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if c == '=' && original[index..].starts_with("=>") {
                    arrows.push(index);
                }
            }
            for arrow in arrows {
                let raw = &original[arrow + 2..];
                let trimmed = raw.trim_start();
                let start = from + arrow + 2 + raw.len() - trimmed.len();
                let mut quote = None;
                let mut escaped = false;
                let mut depth = 0usize;
                let mut end = trimmed.len();
                for (index, c) in trimmed.char_indices() {
                    if let Some(q) = quote {
                        if escaped {
                            escaped = false;
                        } else if c == '\\' {
                            escaped = true;
                        } else if c == q {
                            quote = None;
                        }
                    } else {
                        match c {
                            '\'' | '"' => quote = Some(c),
                            '[' | '(' => depth += 1,
                            ']' | ')' if depth == 0 => {
                                end = index;
                                break;
                            }
                            ']' | ')' => depth -= 1,
                            ',' if depth == 0 => {
                                end = index;
                                break;
                            }
                            _ => {}
                        }
                    }
                }
                let expr = trimmed[..end].trim_end();
                let before = original[..arrow].trim_end();
                if let Some(quote @ ('\'' | '"')) = before.chars().last()
                    && let Some(start_quote) = before[..before.len() - 1].rfind(quote)
                {
                    let prop = &before[start_quote + 1..before.len() - 1];
                    if attribute_defaults {
                        let prefix = format!("\"{prop}\": ");
                        if emitted.match_indices(&prefix).count() == 1 {
                            add(expr, start, &prefix, "");
                        }
                    } else {
                        add(expr, start, &format!("set {prop} = "), " %}");
                    }
                }
            }
        }
        if original.starts_with("<x-") && !original.starts_with("<x-slot") {
            let bytes = original.as_bytes();
            let mut i = 3;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-' | b'.'))
            {
                i += 1;
            }
            let mut prop_index = 0;
            while i < bytes.len() {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i >= bytes.len() || matches!(bytes[i], b'/' | b'>') {
                    break;
                }
                let bound = bytes[i] == b':';
                if bound {
                    i += 1;
                }
                let name_start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-' | b':'))
                {
                    i += 1;
                }
                let attribute = &original[name_start..i];
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if bytes.get(i) != Some(&b'=') {
                    break;
                }
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                let Some(&quote @ (b'\'' | b'"')) = bytes.get(i) else {
                    break;
                };
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                if bound
                    && i <= bytes.len()
                    && original.is_char_boundary(start)
                    && original.is_char_boundary(i)
                {
                    let expression = &original[start..i];
                    add(
                        expression,
                        from + start,
                        &format!("__sword_prop_{prop_index} = __sword_require(("),
                        "))",
                    );
                    add(
                        expression,
                        from + start,
                        &format!("\"{attribute}\": __sword_require(("),
                        "))",
                    );
                }
                i += usize::from(i < bytes.len());
                prop_index += 1;
            }
        }
        self.spans.extend(boundary_spans);
        self.spans.extend(exact_spans);
    }

    pub fn context(&mut self, contents: Range<usize>, component_start: usize) {
        self.contexts.push((contents, component_start));
    }

    pub fn component_call(&self, offset: usize) -> Option<(usize, usize)> {
        let (_, start) = self
            .contexts
            .iter()
            .filter(|(contents, _)| contents.contains(&offset))
            .min_by_key(|(contents, _)| contents.len())?;
        let prefix = &self.original[..*start];
        Some((
            prefix.bytes().filter(|b| *b == b'\n').count() + 1,
            prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
        ))
    }

    pub fn locate(
        &self,
        generated: &str,
        range: Option<Range<usize>>,
        line: Option<usize>,
    ) -> Option<Location> {
        let has_range = range.is_some();
        let offset = range.as_ref().map(|r| r.start).or_else(|| {
            let line = line?;
            if line == 0 {
                return None;
            }
            if line == 1 {
                return Some(0);
            }
            generated
                .match_indices('\n')
                .nth(line - 2)
                .map(|(i, _)| i + 1)
        })?;
        let exact = self
            .spans
            .iter()
            .rev()
            .find(|s| s.exact && s.generated.contains(&offset))
            .or_else(|| {
                range.as_ref().and_then(|r| {
                    self.spans.iter().rev().find(|s| {
                        s.exact && s.generated.start >= r.start && s.generated.start < r.end
                    })
                })
            });
        let span = exact
            .or_else(|| {
                self.spans
                    .iter()
                    .rev()
                    .find(|s| s.generated.contains(&offset))
            })
            .or_else(|| self.spans.iter().rev().find(|s| s.generated.end == offset))?;
        let mut pos = span.original;
        if span.exact {
            pos += offset
                .saturating_sub(span.generated.start)
                .min(span.generated.len());
        }
        while pos > 0 && !self.original.is_char_boundary(pos) {
            pos -= 1;
        }
        let prefix = &self.original[..pos];
        Some(Location {
            line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
            column: (span.exact && has_range)
                .then(|| prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1),
            offset: pos,
        })
    }
}

#[derive(Debug)]
pub(crate) struct Translation {
    pub text: String,
    pub map: SourceMap,
}

#[cfg(test)]
mod tests {
    use super::SourceMap;
    #[test]
    fn does_not_invent_a_location_or_a_column() {
        let mut map = SourceMap::new("hello");
        map.record(0, 5, "hello", 0);
        assert!(map.locate("hello", None, None).is_none());
        let line_only = map.locate("hello", None, Some(1)).unwrap();
        assert_eq!(line_only.line, 1);
        assert_eq!(line_only.column, None);
    }
}
