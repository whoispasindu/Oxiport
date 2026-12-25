//! Text that is safe in XML.

/// Writes text like `_escape_data`.
pub fn push_data(output: &mut String, text: &str) {
    let mut left = text;
    while let Some(at) = left.find(['&', '<', '>']) {
        let (before, rest) = left.split_at(at);
        output.push_str(before);
        output.push_str(entity(rest));
        left = rest.get(1..).unwrap_or_default();
    }
    output.push_str(left);
}

fn entity(text: &str) -> &'static str {
    match text.as_bytes().first() {
        Some(b'&') => "&amp;",
        Some(b'<') => "&lt;",
        _ => "&gt;",
    }
}

/// Whether a byte may need work in `push_string`.
fn is_special(byte: u8) -> bool {
    matches!(byte, 0..=8 | 0x0b..=0x1f | b'&' | b'<' | b'>' | b'_' | 0xef)
}

/// Writes text like `_escape_control_characters` and `_escape_data` after it. `is_markup` leaves out the second.
pub fn push_string(output: &mut String, text: &str, is_markup: bool) {
    if !text.bytes().any(is_special) {
        output.push_str(text);
        return;
    }
    let mut left = text.chars();
    loop {
        let rest = left.as_str();
        let Some(character) = left.next() else {
            return;
        };
        match character {
            '_' => {
                if let Some(code) = rest.get(..7).filter(|code| is_code(code)) {
                    output.push_str("_x005F");
                    output.push_str(code);
                    left = rest.get(7..).unwrap_or_default().chars();
                } else {
                    output.push('_');
                }
            }
            '\0'..='\x08' | '\x0b'..='\x1f' | '\u{fffe}' | '\u{ffff}' => {
                push_code(output, character)
            }
            '&' | '<' | '>' if !is_markup => output.push_str(entity(rest)),
            _ => output.push(character),
        }
    }
}

/// Whether text is like `_x001F_`.
fn is_code(text: &str) -> bool {
    text.strip_prefix("_x")
        .and_then(|text| text.strip_suffix('_'))
        .is_some_and(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()))
}

fn push_code(output: &mut String, character: char) {
    output.push_str("_x");
    for shift in [12, 8, 4, 0] {
        let digit = char::from_digit((u32::from(character) >> shift) & 15, 16);
        output.push(digit.unwrap_or('0').to_ascii_uppercase());
    }
    output.push('_');
}

/// Whether escaped text starts or ends with a space, so that programs have to be told to keep it.
pub fn needs_preserve(text: &str) -> bool {
    let is_space =
        |character: char| character.is_whitespace() && !matches!(character, '\x0b'..='\r');
    text.starts_with(is_space) || text.ends_with(is_space)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(text: &str) -> String {
        let mut output = String::new();
        push_string(&mut output, text, false);
        output
    }

    #[test]
    fn strings_are_escaped() {
        assert_eq!(
            escaped("a & b < c > \"d\"\n\t"),
            "a &amp; b &lt; c &gt; \"d\"\n\t"
        );
        assert_eq!(
            escaped("\0\x1f\r\u{fffe}é"),
            "_x0000__x001F__x000D__xFFFE_é"
        );
        assert_eq!(escaped("_x0000_x0000_"), "_x005F_x0000_x0000_");
        assert_eq!(escaped("_x00_ _xééé_"), "_x00_ _xééé_");
    }

    #[test]
    fn spaces_at_the_ends() {
        assert!(needs_preserve(" a") && needs_preserve("a\n") && needs_preserve("\u{a0}a"));
        assert!(!needs_preserve("a b") && !needs_preserve("") && !needs_preserve("\ra\x0b"));
    }
}
