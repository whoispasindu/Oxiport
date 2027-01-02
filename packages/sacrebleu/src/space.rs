//! Python's definition of whitespace and string splitting.

/// Whether Python's `str.isspace()` returns true for this character.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\x1c'..=' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Removes trailing Python whitespace, matching `str.rstrip()`.
pub fn rstrip(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// Splits on runs of Python whitespace, matching `str.split()`.
pub fn split_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|word| !word.is_empty())
}

/// Joins split words with a single space, matching `' '.join(text.split())`.
pub fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut words = split_words(text);
    if let Some(first) = words.next() {
        out.push_str(first);
        for word in words {
            out.push(' ');
            out.push_str(word);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_python_whitespace() {
        assert!(is_space('\x1c'));
        assert!(is_space('\x1f'));
        assert!(is_space('\u{85}'));
        assert!(is_space('\u{3000}'));
        assert!(!is_space('\u{180e}'));
        assert_eq!(rstrip("hi \x1f\u{85}\n"), "hi");
        assert_eq!(collapse_spaces("  a\x1cb\u{a0}c  "), "a b c");
        assert_eq!(collapse_spaces(" \t\n "), "");
    }
}
