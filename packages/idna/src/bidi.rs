//! The Bidi Rule of RFC 5893.

use crate::stop::{Found, ensure};
use crate::unicode::Bidi;
use crate::work::Work;

fn is_rtl_class(class: Bidi) -> bool {
    matches!(class, Bidi::R | Bidi::Al | Bidi::An)
}

/// The class of each character, if every Python version agrees about all of them.
fn classes(work: &Work<'_, '_>, label: &[char]) -> Found<Vec<Bidi>> {
    work.idna()?;
    label
        .iter()
        .map(|&character| {
            let props = work.props(character);
            ensure(!props.is_unstable() && props.bidi() != Bidi::None)?;
            Ok(props.bidi())
        })
        .collect()
}

/// Ends with "not mine" for every label that the original rejects.
pub fn check(work: &Work<'_, '_>, label: &[char], check_ltr: bool) -> Found<()> {
    ensure(label.len() <= 1024)?;
    let classes = classes(work, label)?;
    if !check_ltr && !classes.iter().any(|&class| is_rtl_class(class)) {
        return Ok(());
    }
    match classes.first() {
        Some(Bidi::R | Bidi::Al) => check_right_to_left(&classes),
        Some(Bidi::L) => check_left_to_right(&classes),
        _ => ensure(false),
    }
}

/// The class of the last character that is not a non-spacing mark.
fn ending(classes: &[Bidi]) -> Option<Bidi> {
    classes
        .iter()
        .rev()
        .copied()
        .find(|&class| class != Bidi::Nsm)
}

fn is_neutral(class: Bidi) -> bool {
    matches!(
        class,
        Bidi::En | Bidi::Es | Bidi::Cs | Bidi::Et | Bidi::On | Bidi::Bn | Bidi::Nsm
    )
}

/// Rules 2 to 4.
fn check_right_to_left(classes: &[Bidi]) -> Found<()> {
    ensure(
        classes
            .iter()
            .all(|&class| is_neutral(class) || is_rtl_class(class)),
    )?;
    ensure(!(classes.contains(&Bidi::An) && classes.contains(&Bidi::En)))?;
    ensure(matches!(
        ending(classes),
        Some(Bidi::R | Bidi::Al | Bidi::En | Bidi::An)
    ))
}

/// Rules 5 and 6.
fn check_left_to_right(classes: &[Bidi]) -> Found<()> {
    ensure(
        classes
            .iter()
            .all(|&class| is_neutral(class) || class == Bidi::L),
    )?;
    ensure(matches!(ending(classes), Some(Bidi::L | Bidi::En)))
}

/// Whether a label has a right-to-left character.
pub fn is_rtl(work: &Work<'_, '_>, label: &[char]) -> Found<bool> {
    if label.iter().all(char::is_ascii) {
        return Ok(false);
    }
    work.idna()?;
    for &character in label {
        let props = work.props(character);
        ensure(!props.is_unstable())?;
        if is_rtl_class(props.bidi()) {
            return Ok(true);
        }
    }
    Ok(false)
}
