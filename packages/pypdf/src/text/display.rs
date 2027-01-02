//! Tells right-to-left and neutral characters apart like `_utils.is_char_rtl`.

/// Whether `ch` lies in `NEUTRAL_CHARACTER_RANGES` or `custom_specials`.
pub fn is_char_neutral(ch: char, custom_specials: &str) -> bool {
    matches!(
        ch,
        '\u{0000}'..='\u{002f}'
            | '\u{003a}'..='\u{0040}'
            | '\u{0660}'..='\u{066d}'
            | '\u{06f0}'..='\u{06f9}'
            | '\u{2000}'..='\u{206f}'
            | '\u{20a0}'..='\u{21ff}'
    ) || (!custom_specials.is_empty() && custom_specials.contains(ch))
}

/// Whether `ch` lies in `RTL_CHARACTER_RANGES`.
pub fn in_rtl_ranges(ch: char) -> bool {
    matches!(
        ch,
        '\u{0590}'..='\u{08ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
    )
}

/// Whether single-char string `piece` (`ch`) is RTL, including custom bounds.
pub fn is_char_rtl(ch: char, piece: &str, custom_min: &str, custom_max: &str) -> bool {
    in_rtl_ranges(ch)
        || (!custom_min.is_empty()
            && !custom_max.is_empty()
            && custom_min <= piece
            && piece <= custom_max)
}
