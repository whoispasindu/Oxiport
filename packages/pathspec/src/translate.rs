//! Makes regular expressions from the lines of a `.gitignore` file, like the original.

/// The two kinds of patterns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `GitIgnoreBasicPattern`
    Basic,
    /// `GitIgnoreSpecPattern`
    Spec,
}

/// What a line means.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// Nothing, such as a comment.
    Nothing,
    /// A regular expression, and whether it includes files.
    Regex(String, bool),
}

/// Why there is no regular expression.
#[derive(Debug, PartialEq, Eq)]
enum Problem {
    /// The original raises an exception.
    Error,
    /// A bracket is not closed.
    Range,
}

const MARK: &str = "(?P<ps_d>/)";

/// Reads a line. Gives nothing where the original raises an exception.
pub fn translate(line: &str, kind: Kind) -> Option<Line> {
    let is_space = |c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c);
    let line = if line.ends_with("\\ ") {
        line
    } else {
        line.trim_end_matches(is_space)
    };
    let is_spec = kind == Kind::Spec;
    if line.is_empty() || line.starts_with('#') || (is_spec && line == "/") {
        return Some(Line::Nothing);
    }
    let left = line.strip_prefix('!');
    let own = left.unwrap_or(line);
    let is_directory = own.ends_with('/') && (is_spec || own != "/");
    let mut parts: Vec<_> = own.split('/').collect();
    normalize(&mut parts)?;
    let regex = match special(&parts, is_directory, kind) {
        Some(regex) => Ok(regex.to_owned()),
        None => join(&parts, is_directory, kind),
    };
    match regex {
        Ok(regex) => Some(Line::Regex(regex, left.is_none())),
        Err(Problem::Range) => Some(Line::Nothing),
        Err(Problem::Error) => None,
    }
}

/// Brings the parts into the form that `join` needs.
fn normalize(parts: &mut Vec<&str>) -> Option<()> {
    match parts.as_slice() {
        ["", ..] => {
            parts.remove(0);
        }
        [first] | [first, ""] if *first != "**" => parts.insert(0, "**"),
        _ => (),
    }
    let last = parts.last_mut()?;
    if last.is_empty() {
        *last = "**";
    }
    parts.dedup_by(|part, before| *part == "**" && *before == "**");
    Some(())
}

/// The expressions for patterns that fit nearly everything.
fn special(parts: &[&str], is_directory: bool, kind: Kind) -> Option<&'static str> {
    let directory = match kind {
        Kind::Spec if is_directory => MARK,
        _ => "/",
    };
    match parts {
        ["**"] if is_directory => Some(directory),
        ["**"] | ["**", "*"] => Some("."),
        ["**", "*", "**"] => Some(directory),
        _ => None,
    }
}

fn join(parts: &[&str], is_directory: bool, kind: Kind) -> Result<String, Problem> {
    let mut regex = String::with_capacity(64);
    let mut is_slash_needed = false;
    for (number, part) in parts.iter().enumerate() {
        let is_last = number + 1 == parts.len();
        if *part == "**" {
            regex.push_str(match (number, is_last, kind) {
                (0, ..) => "^(?:.+/)?",
                (_, false, _) => "(?:/.+)?",
                (_, true, Kind::Spec) if is_directory => MARK,
                _ => "/",
            });
            is_slash_needed |= number > 0;
            continue;
        }
        if number == 0 {
            regex.push('^');
        }
        if is_slash_needed {
            regex.push('/');
        }
        if *part == "*" {
            regex.push_str("[^/]+");
        } else {
            glob(part, kind, &mut regex)?;
        }
        if is_last {
            regex.push_str(match kind {
                Kind::Spec => "(?:(?P<ps_d>/)|$)",
                Kind::Basic if *part == "*" => "/?$",
                Kind::Basic => "(?:/|$)",
            });
        }
        is_slash_needed = true;
    }
    Ok(regex)
}

/// Writes a character like `re.escape`.
fn escape(character: char, regex: &mut String) {
    if "()[]{}?*+-|^$\\.&~# \t\n\r\x0b\x0c".contains(character) {
        regex.push('\\');
    }
    regex.push(character);
}

fn glob(part: &str, kind: Kind, regex: &mut String) -> Result<(), Problem> {
    let mut left = part.chars();
    while let Some(character) = left.next() {
        match character {
            '\\' => escape(left.next().ok_or(Problem::Error)?, regex),
            '*' => regex.push_str("[^/]*"),
            '?' => regex.push_str("[^/]"),
            '[' => match set(left.as_str()) {
                Some((set, rest)) => {
                    regex.push_str(&set);
                    left = rest.chars();
                }
                None if kind == Kind::Basic => regex.push_str("\\["),
                None => return Err(Problem::Range),
            },
            other => escape(other, regex),
        }
    }
    Ok(())
}

/// Reads a set after its opening bracket. Gives the expression and the text after it.
fn set(text: &str) -> Option<(String, &str)> {
    let inside = text.strip_prefix(['!', '^']);
    let own = inside.unwrap_or(text);
    let from = usize::from(own.starts_with(']'));
    let end = own.get(from..)?.find(']')? + from + 1;
    let caret = if inside.is_some() { "^" } else { "" };
    let set = own.get(..end)?.replace('\\', "\\\\");
    Some((format!("[{caret}{set}"), own.get(end..)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regex(line: &str, kind: Kind) -> Option<String> {
        match translate(line, kind)? {
            Line::Regex(regex, _) => Some(regex),
            Line::Nothing => None,
        }
    }

    #[test]
    fn lines_become_expressions() {
        let spec = |line| regex(line, Kind::Spec);
        assert_eq!(
            spec("*.py").as_deref(),
            Some(r"^(?:.+/)?[^/]*\.py(?:(?P<ps_d>/)|$)")
        );
        assert_eq!(
            spec("a/**/**/b/").as_deref(),
            Some("^a(?:/.+)?/b(?P<ps_d>/)")
        );
        assert_eq!(spec("[]a").as_deref(), None);
        assert_eq!(
            regex("[]a", Kind::Basic).as_deref(),
            Some(r"^(?:.+/)?\[\]a(?:/|$)")
        );
        assert_eq!(regex("!/", Kind::Basic).as_deref(), Some("."));
        assert_eq!(translate("!", Kind::Spec), None);
        assert_eq!(translate("a\\", Kind::Spec), None);
    }
}
