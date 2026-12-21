//! Parser for ordinary iCalendar content lines and parameters.

/// Parsed value of a single content-line parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamValue<'a> {
    One(&'a str),
    Many(Vec<&'a str>),
}

/// Content line split into its name, parameters, and raw value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line<'a> {
    pub name: &'a str,
    pub params: Vec<(&'a str, ParamValue<'a>)>,
    pub value: &'a str,
}

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')
}

fn has_adjacent_space(bytes: &[u8], start: usize, i: usize) -> bool {
    (i > start && bytes.get(i - 1) == Some(&b' ')) || bytes.get(i + 1) == Some(&b' ')
}

fn find_colon(bytes: &[u8], start: usize) -> Option<usize> {
    let mut in_quotes = false;
    let mut i = start;
    while let Some(&b) = bytes.get(i) {
        if matches!(b, b'\\' | b'%' | b'^') || b.is_ascii_control() {
            return None;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if b == b':' {
                return Some(i);
            }
            if matches!(b, b';' | b'=') && has_adjacent_space(bytes, start, i) {
                return None;
            }
        }
        i += 1;
    }
    None
}

fn is_unquoted_byte(b: u8) -> bool {
    !matches!(b, b'"' | b':' | b';' | b',')
}

fn parse_item(item: &str) -> Option<&str> {
    if let Some(rest) = item.strip_prefix('"') {
        let inner = rest.strip_suffix('"')?;
        (!inner.contains('"')).then_some(inner)
    } else {
        item.bytes().all(is_unquoted_byte).then_some(item)
    }
}

fn parse_value(val: &str) -> Option<ParamValue<'_>> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    for (i, b) in val.bytes().enumerate() {
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if b == b',' && !in_quotes {
            let item = parse_item(val.get(start..i)?)?;
            if item.is_empty() {
                return None;
            }
            items.push(item);
            start = i + 1;
        }
    }
    let last = parse_item(val.get(start..)?)?;
    if items.is_empty() {
        return Some(ParamValue::One(last));
    }
    if last.is_empty() {
        return None;
    }
    items.push(last);
    Some(ParamValue::Many(items))
}

fn parse_param(part: &str) -> Option<(&str, ParamValue<'_>)> {
    let (key, val) = part.split_once('=')?;
    if key.is_empty() || !key.bytes().all(is_token_byte) {
        return None;
    }
    Some((key, parse_value(val)?))
}

fn parse_params(param_str: &str) -> Option<Vec<(&str, ParamValue<'_>)>> {
    let mut params = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    for (i, b) in param_str.bytes().enumerate() {
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if b == b';' && !in_quotes {
            params.push(parse_param(param_str.get(start..i)?)?);
            start = i + 1;
        }
    }
    params.push(parse_param(param_str.get(start..)?)?);
    Some(params)
}

/// Splits an ordinary content line, or returns `None` to decline.
pub fn parse(line: &str) -> Option<Line<'_>> {
    let bytes = line.as_bytes();
    let name_end = bytes
        .iter()
        .position(|&b| !is_token_byte(b))
        .unwrap_or(bytes.len());
    if name_end == 0 {
        return None;
    }
    let name = line.get(..name_end)?;
    match bytes.get(name_end) {
        Some(&b':') => Some(Line {
            name,
            params: Vec::new(),
            value: line.get(name_end + 1..)?,
        }),
        Some(&b';') => {
            let param_start = name_end + 1;
            let colon = find_colon(bytes, param_start)?;
            let param_str = line.get(param_start..colon)?;
            if param_str.is_empty()
                || param_str.starts_with(char::is_whitespace)
                || param_str.ends_with(char::is_whitespace)
            {
                return None;
            }
            Some(Line {
                name,
                params: parse_params(param_str)?,
                value: line.get(colon + 1..)?,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Line, ParamValue, parse};

    #[test]
    fn parses_plain_and_parameterized_lines() {
        assert_eq!(
            parse("SUMMARY:Hello: world\\, test"),
            Some(Line {
                name: "SUMMARY",
                params: Vec::new(),
                value: "Hello: world\\, test",
            })
        );
        assert_eq!(
            parse(r#"ATTENDEE;CN="Doe, Jane";MEMBER="a:b","c;d";X-EMPTY=:mailto:j@x"#),
            Some(Line {
                name: "ATTENDEE",
                params: vec![
                    ("CN", ParamValue::One("Doe, Jane")),
                    ("MEMBER", ParamValue::Many(vec!["a:b", "c;d"])),
                    ("X-EMPTY", ParamValue::One("")),
                ],
                value: "mailto:j@x",
            })
        );
        assert_eq!(
            parse(r#"X-PROP;A="":val"#),
            Some(Line {
                name: "X-PROP",
                params: vec![("A", ParamValue::One(""))],
                value: "val",
            })
        );
    }

    #[test]
    fn declines_unusual_lines() {
        for bad in [
            "",
            ":val",
            "BAD NAME:val",
            "NO_COLON",
            "SUMMARY;:val",
            "SUMMARY;A=1 :val",
            "SUMMARY; A=1:val",
            "SUMMARY;A =1:val",
            "SUMMARY;A= 1:val",
            "SUMMARY;A=1 ;B=2:val",
            "SUMMARY;A=1; B=2:val",
            "SUMMARY;A=1, :val",
            "SUMMARY;A=1,:val",
            "SUMMARY;A=,1:val",
            r#"SUMMARY;A="",1:val"#,
            "SUMMARY;A=\\1:val",
            "SUMMARY;A=%20:val",
            "SUMMARY;A=^n:val",
            "SUMMARY;A=1\t2:val",
            "SUMMARY;A=\"unclosed:val",
            "SUMMARY;A=a\"b\":val",
            "SUMMARY;A=1\u{00a0}:val",
        ] {
            assert_eq!(parse(bad), None, "expected decline for {bad:?}");
        }
    }
}
