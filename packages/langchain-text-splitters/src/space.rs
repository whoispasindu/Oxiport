//! Python whitespace and line-ending rules.

/// Whether `ch` is whitespace in Python's `str.isspace`.
pub fn is_space(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}'..='\u{000D}'
            | '\u{001C}'..='\u{0020}'
            | '\u{0085}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// Whether `text` matches Python's `str.isspace`.
pub fn is_all_space(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_space)
}

/// Removes leading and trailing Python whitespace, matching `str.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

fn is_line_end(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{001C}'
            | '\u{001D}'
            | '\u{001E}'
            | '\u{0085}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Splits `text` like Python's `str.splitlines(keepends=True)`.
pub fn splitlines_keepends(text: &str) -> SplitLines<'_> {
    SplitLines { rest: text }
}

/// Iterator over lines of a string, keeping their Python line endings.
pub struct SplitLines<'a> {
    rest: &'a str,
}

impl<'a> Iterator for SplitLines<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        for (index, ch) in self.rest.char_indices() {
            if is_line_end(ch) {
                let mut end = index + ch.len_utf8();
                if ch == '\r' && self.rest.as_bytes().get(end) == Some(&b'\n') {
                    end += 1;
                }
                if let Some((line, tail)) = self.rest.split_at_checked(end) {
                    self.rest = tail;
                    return Some(line);
                }
            }
        }
        let line = self.rest;
        self.rest = "";
        Some(line)
    }
}
