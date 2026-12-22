//! Whether a text can be a phone number at all.

use super::extension;
use crate::chars::{info, is_plus, is_punctuation};
use crate::regex::Regex;
use crate::stop::{Step, Stop};
use std::sync::LazyLock;

/// Whether the text looks like a phone number, like `_is_viable_phone_number`.
pub fn is_viable(text: &[char]) -> Step<bool> {
    match text {
        [] | [_] => return Ok(false),
        [first, second] if info(*first).is_decimal() && info(*second).is_decimal() => {
            return Ok(true);
        }
        _ => {}
    }
    let digits = text.iter().filter(|&&c| info(c).is_decimal()).count();
    if digits < 3 {
        return Ok(false);
    }
    let pluses = text.iter().take_while(|&&c| is_plus(c)).count();
    let after = text.get(pluses..).unwrap_or_default();
    if has_number_first(after) {
        return Ok(true);
    }
    if !extension::may_have(text) {
        return Ok(false);
    }
    let whole = WITH_EXTENSION.as_ref().ok_or(Stop::Decline)?;
    Ok(whole.whole(text)?.is_some())
}

fn is_inside(c: char) -> bool {
    c.is_ascii_digit() || c == '*' || is_punctuation(c) || c == 'X' || info(c).is_decimal()
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '\u{130}' | '\u{131}' | '\u{17f}' | '\u{212a}')
}

/// Whether three digits come before the first letter, and nothing but letters and such after them.
fn has_number_first(text: &[char]) -> bool {
    let start = text.iter().take_while(|&&c| is_inside(c));
    let digits = start.filter(|&&c| info(c).is_decimal()).count();
    digits >= 3 && text.iter().all(|&c| is_inside(c) || is_letter(c))
}

/// The punctuation inside phone numbers, for use in a set of a pattern.
pub const PUNCTUATION: &str = "-x\u{2010}-\u{2015}\u{2212}\u{30fc}\u{ff0d}-\u{ff0f} \u{a0}\u{ad}\u{200b}\u{2060}\u{3000}()\u{ff08}\u{ff09}\u{ff3b}\u{ff3d}.\\[\\]/~\u{2053}\u{223c}\u{ff5e}";

static WITH_EXTENSION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let extension = extension::PARSING;
    Regex::ignoring_case(&format!(
        "\\d{{2}}|[+\u{ff0b}]*(?:[{PUNCTUATION}*]*\\d){{3,}}[{PUNCTUATION}*A-Za-z\\d]*(?:{extension})?"
    ))
});
