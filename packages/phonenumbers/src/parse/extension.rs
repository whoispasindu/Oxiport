//! Extensions at the end of a phone number.

use std::sync::LazyLock;

use super::viable::is_viable;
use crate::regex::Regex;
use crate::stop::{Step, Stop};

macro_rules! after_label {
    ($digits:literal) => {
        concat!(
            r"[:\.",
            "\u{ff0e}",
            r"]?[ ",
            "\u{a0}",
            r"\t,-]*(\d{1,",
            $digits,
            "})#?"
        )
    };
}

macro_rules! for_matching {
    () => {
        concat!(
            r";ext=(\d{1,20})|[ ",
            "\u{a0}",
            r"\t,]*(?:e?xt(?:ensi(?:o",
            "\u{301}?|\u{f3}))?n?|\u{ff45}?\u{ff58}\u{ff54}\u{ff4e}?|\u{434}\u{43e}\u{431}|anexo)",
            after_label!("20"),
            "|[ \u{a0}",
            r"\t,]*(?:[x",
            "\u{ff58}#\u{ff03}~\u{ff5e}]|int|\u{ff49}\u{ff4e}\u{ff54})",
            after_label!("9"),
            r"|[- ]+(\d{1,6})#",
        )
    };
}

/// The extensions that are recognised inside longer texts.
pub const MATCHING: &str = for_matching!();

/// The extensions that are recognised in a single number.
pub const PARSING: &str = concat!(
    for_matching!(),
    "|[ \u{a0}",
    r"\t]*(?:,{2}|;)",
    after_label!("15"),
    "|[ \u{a0}",
    r"\t]*(?:,)+",
    after_label!("9"),
);

static AT_END: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::ignoring_case(&format!("(?:{PARSING})$")));

/// Whether the text has a character that every extension needs.
pub fn may_have(text: &[char]) -> bool {
    text.iter().any(|&c| match c {
        'x' | 'X' | 't' | 'T' | '#' | '~' | ',' | ';' => true,
        _ => {
            !c.is_ascii()
                && matches!(
                    c,
                    '\u{ff03}'
                        | '\u{ff5e}'
                        | '\u{ff58}'
                        | '\u{ff38}'
                        | '\u{ff54}'
                        | '\u{ff34}'
                        | '\u{431}'
                        | '\u{411}'
                )
        }
    })
}

/// Take the extension off a number, like `_maybe_strip_extension`.
pub fn split(text: &[char]) -> Step<(&[char], Option<String>)> {
    if !may_have(text) {
        return Ok((text, None));
    }
    let at_end = AT_END.as_ref().ok_or(Stop::Decline)?;
    if let Some(found) = at_end.search(text, 0)? {
        let before = text.get(..found.start()).unwrap_or_default();
        if is_viable(before)? {
            let digits = (1..=at_end.groups).find_map(|group| found.text(group, text));
            if let Some(digits) = digits {
                return Ok((before, Some(digits.iter().collect())));
            }
        }
    }
    Ok((text, None))
}
