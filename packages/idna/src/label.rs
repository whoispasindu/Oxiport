//! The checks on one label.

use crate::bidi;
use crate::context;
use crate::data::Idna;
use crate::stop::{Found, Stop, ensure};
use crate::work::Work;

/// Whether a label is one of letters, digits and hyphens that needs no further checks.
fn is_ldh(label: &str) -> bool {
    let bytes = label.as_bytes();
    let is_end =
        |byte: Option<&u8>| byte.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    bytes.len() <= 63
        && is_end(bytes.first())
        && is_end(bytes.last())
        && bytes.get(2..4) != Some(b"--")
        && bytes
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Turns down most wrong labels before the costly checks. Their errors come from Python in any case.
fn may_be_valid(label: &str) -> bool {
    let is_allowed =
        |b: u8| !b.is_ascii() || b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let is_short_ascii = label.len() <= 63 && label.is_ascii();
    !is_short_ascii
        && label.bytes().all(is_allowed)
        && !label.starts_with('-')
        && !label.ends_with('-')
}

fn check_hyphens(label: &[char]) -> Found<()> {
    ensure(label.get(2..4) != Some(&['-', '-']))?;
    ensure(label.first() != Some(&'-') && label.last() != Some(&'-'))
}

fn check_characters(work: &Work<'_, '_>, idna: &Idna, label: &[char]) -> Found<()> {
    for (at, &character) in label.iter().enumerate() {
        if idna.pvalid.contains(character) {
            continue;
        }
        if idna.contextj.contains(character) {
            ensure(context::is_valid_joiner(work, label, at)?)?;
        } else if idna.contexto.contains(character) {
            ensure(context::is_valid_other(idna, label, at))?;
        } else {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

/// Ends with "not mine" for every label that the original rejects.
pub fn check(work: &Work<'_, '_>, label: &str) -> Found<()> {
    ensure(!label.is_empty() && label.len() <= 4096)?;
    if is_ldh(label) {
        return Ok(());
    }
    ensure(may_be_valid(label))?;
    let characters: Vec<char> = label.chars().collect();
    ensure(characters.len() <= 254)?;
    let idna = work.idna()?;
    ensure(work.is_nfc(label)?)?;
    check_hyphens(&characters)?;
    let first = characters.first().map(|&c| work.props(c));
    ensure(first.is_some_and(|props| !props.is_unstable() && !props.is_mark()))?;
    check_characters(work, idna, &characters)?;
    bidi::check(work, &characters, false)
}
