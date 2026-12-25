//! The CONTEXTJ and CONTEXTO rules of RFC 5892.

use crate::data::{Idna, Joining, Ranges};
use crate::stop::{Found, ensure};
use crate::work::Work;

const VIRAMA: u16 = 9;

/// Whether the character before `at` has the combining class of a virama.
fn follows_virama(work: &Work<'_, '_>, label: &[char], at: usize) -> Found<bool> {
    let Some(&before) = at.checked_sub(1).and_then(|at| label.get(at)) else {
        return Ok(false);
    };
    let props = work.props(before);
    ensure(!props.is_unstable() && (props.combining() != 0 || props.is_named()))?;
    Ok(props.combining() == VIRAMA)
}

/// Whether the first character that is not transparent joins on the wanted side.
fn joins<'a>(idna: &Idna, characters: impl Iterator<Item = &'a char>, side: Joining) -> bool {
    for &character in characters {
        match idna.joining(character) {
            Some(Joining::Transparent) => {}
            Some(kind) => return kind == side || kind == Joining::Dual,
            None => return false,
        }
    }
    false
}

pub fn is_valid_joiner(work: &Work<'_, '_>, label: &[char], at: usize) -> Found<bool> {
    let idna = work.idna()?;
    match label.get(at) {
        Some('\u{200c}') => {
            if follows_virama(work, label, at)? {
                return Ok(true);
            }
            let before = label.iter().take(at).rev();
            let after = label.iter().skip(at + 1);
            Ok(joins(idna, before, Joining::Left) && joins(idna, after, Joining::Right))
        }
        Some('\u{200d}') => follows_virama(work, label, at),
        _ => Ok(false),
    }
}

pub fn is_valid_other(idna: &Idna, label: &[char], at: usize) -> bool {
    let before = at.checked_sub(1).and_then(|at| label.get(at)).copied();
    let after = label.get(at + 1).copied();
    let is_in = |found: Option<char>, script: &Ranges| found.is_some_and(|c| script.contains(c));
    match label.get(at) {
        Some('\u{b7}') => before == Some('l') && after == Some('l'),
        Some('\u{375}') => is_in(after, &idna.greek),
        Some('\u{5f3}' | '\u{5f4}') => is_in(before, &idna.hebrew),
        Some('\u{30fb}') => label.iter().any(|&c| {
            c != '\u{30fb}'
                && (idna.hiragana.contains(c) || idna.katakana.contains(c) || idna.han.contains(c))
        }),
        Some('\u{660}'..='\u{669}') => !label.iter().any(|c| ('\u{6f0}'..='\u{6f9}').contains(c)),
        Some('\u{6f0}'..='\u{6f9}') => !label.iter().any(|c| ('\u{660}'..='\u{669}').contains(c)),
        _ => false,
    }
}
