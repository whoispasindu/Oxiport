//! Regex substitution (`Rule`) and splitting (`split`) with Python 3.7+ empty-match semantics.

use crate::chars::{Chars, Text};
use crate::pattern::{Found, Pattern};
use crate::stop::{Step, Stop};

enum Part {
    Literal(Text),
    Group(usize),
}

/// A compiled regex substitution rule supporting literal text and `\1`..`\9` group references.
pub struct Rule {
    pattern: Pattern,
    parts: Vec<Part>,
}

impl Rule {
    /// Compiles `source` and replacement `template`, returning `None` if unsupported.
    pub fn new(source: &str, ignore_case: bool, replacement: &str) -> Option<Self> {
        let pattern = Pattern::new(source, ignore_case)?;
        let parts = parse_template(replacement, pattern.group_count())?;
        Some(Self { pattern, parts })
    }

    /// Replaces every non-overlapping match in `text`, returning `text` untouched if none match.
    pub fn apply(&self, chars: &Chars, text: Text) -> Step<Text> {
        Ok(self.replace(chars, &text)?.unwrap_or(text))
    }

    /// Replaces every non-overlapping match in `text`, or returns `None` if there is none.
    pub fn replace(&self, chars: &Chars, text: &[char]) -> Step<Option<Text>> {
        let mut out = Vec::new();
        let mut last_end = 0;
        let mut matched = false;
        let mut matches = self.pattern.matches(chars, text);
        while let Some(found) = matches.advance()? {
            if !matched {
                out.reserve(text.len());
                matched = true;
            }
            if let Some(chunk) = text.get(last_end..found.start) {
                out.extend_from_slice(chunk);
            }
            self.write_replacement(text, &found, &mut out);
            last_end = found.end;
        }
        if !matched {
            return Ok(None);
        }
        if let Some(tail) = text.get(last_end..) {
            out.extend_from_slice(tail);
        }
        Ok(Some(out))
    }

    fn write_replacement(&self, text: &[char], found: &Found, out: &mut Text) {
        for part in &self.parts {
            match part {
                Part::Literal(lit) => out.extend_from_slice(lit),
                Part::Group(n) => {
                    if let Some((start, end)) = found.group(*n)
                        && let Some(slice) = text.get(start..end)
                    {
                        out.extend_from_slice(slice);
                    }
                }
            }
        }
    }
}

fn parse_template(replacement: &str, group_count: usize) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut lit = Vec::new();
    let mut iter = replacement.chars().peekable();
    while let Some(ch) = iter.next() {
        if ch != '\\' {
            lit.push(ch);
            continue;
        }
        let digit = iter.next()?.to_digit(10)?;
        if digit == 0 || iter.peek().is_some_and(char::is_ascii_digit) {
            return None;
        }
        let group = digit as usize;
        if group > group_count {
            return None;
        }
        if !lit.is_empty() {
            parts.push(Part::Literal(std::mem::take(&mut lit)));
        }
        parts.push(Part::Group(group));
    }
    if !lit.is_empty() {
        parts.push(Part::Literal(lit));
    }
    Some(parts)
}

/// Splits `text` at every match of `pattern`, interleaving piece spans and captured group spans.
pub fn split(pattern: &Pattern, chars: &Chars, text: &[char]) -> Step<Vec<(usize, usize)>> {
    let mut out = Vec::new();
    let mut last_end = 0;
    let group_count = pattern.group_count();
    let mut matches = pattern.matches(chars, text);
    while let Some(found) = matches.advance()? {
        out.push((last_end, found.start));
        for group in 1..=group_count {
            let Some(span) = found.group(group) else {
                return Err(Stop::Decline);
            };
            out.push(span);
        }
        last_end = found.end;
    }
    out.push((last_end, text.len()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use crate::chars::{Chars, string_of, text_of};
    use crate::pattern::Pattern;

    use super::{Rule, split};

    fn apply(pat: &str, icase: bool, repl: &str, input: &str) -> Option<String> {
        let rule = Rule::new(pat, icase, repl)?;
        let out = rule.apply(&Chars::ascii(), text_of(input)).ok()?;
        Some(string_of(&out))
    }

    fn split_strs(pat: &str, input: &str) -> Option<Vec<String>> {
        let compiled = Pattern::new(pat, true)?;
        let chars_vec = text_of(input);
        let spans = split(&compiled, &Chars::ascii(), &chars_vec).ok()?;
        Some(
            spans
                .into_iter()
                .map(|(s, e)| string_of(chars_vec.get(s..e).unwrap_or(&[])))
                .collect(),
        )
    }

    #[test]
    fn sub_empty_matches_and_groups() {
        assert_eq!(apply("x*", false, "-", "abxd").as_deref(), Some("-a-b--d-"));
        assert_eq!(apply("x*", false, "-", "").as_deref(), Some("-"));
        assert_eq!(apply("x*", false, "-", "abx").as_deref(), Some("-a-b--"));
        assert_eq!(
            apply(
                r"(?<!\d)(\d+)\.\s?(\d+)\.\s?(\d+)\.( u)?",
                true,
                r"\1.\2.\3 ",
                "12. 03. 2020."
            )
            .as_deref(),
            Some("12.03.2020 ")
        );
        assert_eq!(
            apply(r"(a)(b)?", false, r"\1-\2!", "a").as_deref(),
            Some("a-!")
        );
        assert_eq!(apply("zzz", false, "!", "hello").as_deref(), Some("hello"));
    }

    #[test]
    fn template_validation() {
        assert!(Rule::new("(a)", false, r"\1").is_some());
        assert!(Rule::new("(a)", false, r"\2").is_none());
        assert!(Rule::new("(a)", false, r"\0").is_none());
        assert!(Rule::new("(a)", false, r"\10").is_none());
        assert!(Rule::new("(a)", false, r"\g<1>").is_none());
        assert!(Rule::new("(a)", false, r"\\").is_none());
        assert!(Rule::new("(a)", false, r"\n").is_none());
        assert!(Rule::new("(a)", false, r"\").is_none());
    }

    #[test]
    fn split_with_empty_matches_and_groups() {
        let empty_group = r"(?<=(?:\A|\W|_))()(?=(?:\Z|\W|_))";
        assert_eq!(
            split_strs(empty_group, "a, b"),
            Some(vec!["a,".to_owned(), String::new(), " b".to_owned()])
        );
        assert_eq!(
            split_strs(empty_group, ""),
            Some(vec![String::new(), String::new(), String::new()])
        );
        assert_eq!(
            split_strs(r"(\d+)", "abc12def34"),
            Some(vec![
                "abc".to_owned(),
                "12".to_owned(),
                "def".to_owned(),
                "34".to_owned(),
                String::new(),
            ])
        );
    }
}
