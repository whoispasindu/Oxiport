//! The character classes of `ucre.py`, and how Python ignores case.

use crate::punct::PUNCTUATION;

/// `General_Category=Z`.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

/// `src_ZCc`: spaces and controls.
pub fn is_blank(c: char) -> bool {
    c.is_control() || is_space(c)
}

fn is_punctuation(c: char) -> bool {
    if c.is_ascii_alphanumeric() {
        return false;
    }
    let at = PUNCTUATION.partition_point(|&(_, last)| last < c);
    PUNCTUATION.get(at).is_some_and(|&(first, _)| first <= c)
}

/// `src_ZPCc`: spaces, punctuation and controls.
pub fn is_break(c: char) -> bool {
    is_blank(c) || is_punctuation(c)
}

/// `TEXT_SEPARATORS`.
pub fn is_separator(c: char) -> bool {
    matches!(c, '>' | '<' | '\u{ff5c}')
}

/// `src_pseudo_letter`.
pub fn is_letter(c: char) -> bool {
    !is_separator(c) && !is_break(c)
}

/// Two characters are the same with `re.IGNORECASE` if this gives the same for both.
///
/// It is right for ASCII and for the letters that `config` accepts in other scripts.
pub fn fold(c: char) -> char {
    match c {
        'A'..='Z' => c.to_ascii_lowercase(),
        '\u{17f}' => 's',
        '\u{212a}' => 'k',
        '\u{130}' | '\u{131}' => 'i',
        '\u{410}'..='\u{42f}' => char::from_u32(u32::from(c) + 0x20).unwrap_or(c),
        '\u{401}' => '\u{451}',
        '\u{1c80}' => '\u{432}',
        '\u{1c81}' => '\u{434}',
        '\u{1c82}' => '\u{43e}',
        '\u{1c83}' => '\u{441}',
        '\u{1c84}' | '\u{1c85}' => '\u{442}',
        '\u{1c86}' => '\u{44a}',
        _ => c,
    }
}

/// Whether a TLD outside ASCII can have this character: `fold` knows all that Python takes for it.
pub fn is_known(c: char) -> bool {
    matches!(
        c,
        'a'..='z'
            | 'A'..='Z'
            | '0'..='9'
            | '-'
            | '_'
            | '\u{401}'
            | '\u{410}'..='\u{44f}'
            | '\u{451}'
            | '\u{5d0}'..='\u{5ea}'
            | '\u{621}'..='\u{64a}'
            | '\u{905}'..='\u{939}'
            | '\u{e01}'..='\u{e3a}'
            | '\u{3041}'..='\u{3096}'
            | '\u{30a1}'..='\u{30fa}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7a3}'
    )
}
