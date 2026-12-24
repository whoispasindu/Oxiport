//! `Detector.cleaning_text` and `Detector._extract_ngrams`.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::letters::{is_upper, normalize};
use crate::model::{Model, key};
use crate::points::SPACE;
use crate::tables::Tables;

/// After this many characters, other threads may run and Ctrl+C is noticed.
const PAUSE: usize = 1 << 16;

/// A normalized character, and whether it is a capital letter.
pub type Letter = (u32, bool);

/// The text without its Latin letters, if it is mostly in another script.
pub fn without_latin(text: &[u32]) -> Option<Vec<u32>> {
    let (from, to) = (u32::from('A'), u32::from('z'));
    let latin = text.iter().filter(|&&p| (from..=to).contains(&p)).count();
    let other = text.iter().filter(|&&p| p >= 0x300).count();
    if latin * 2 >= other {
        return None;
    }
    Some(
        text.iter()
            .copied()
            .filter(|&p| p < from || to < p)
            .collect(),
    )
}

/// The letters of the text. `None` if the original code has to do the work.
pub fn letters(
    tables: &Tables,
    map: &Bound<'_, PyDict>,
    text: &[u32],
) -> PyResult<Option<Vec<Letter>>> {
    let mut letters = Vec::with_capacity(text.len());
    for part in text.chunks(PAUSE) {
        for &point in part {
            let Some(normalized) = normalize(tables, map, point)? else {
                return Ok(None);
            };
            letters.push((normalized, is_upper(map.py(), normalized)?));
        }
        if part.len() == PAUSE {
            map.py().check_signals()?;
            map.py().detach(|| ());
        }
    }
    Ok(Some(letters))
}

/// The numbers of the n-grams of the text that the model knows, in order.
pub fn extract(model: &Model, letters: &[Letter]) -> Vec<u32> {
    let mut found = Vec::new();
    let mut grams = [(SPACE, false); 3];
    let mut length = 1;
    let mut is_capital_word = false;
    for &(point, is_capital) in letters {
        let [.., last] = grams;
        if last.0 == SPACE {
            length = 0;
            is_capital_word = false;
            if point == SPACE {
                length = 1;
                continue;
            }
            grams.rotate_left(1);
            grams[2] = (SPACE, false);
            length += 1;
        }
        grams.rotate_left(1);
        grams[2] = (point, is_capital);
        length = (length + 1).min(3);
        is_capital_word = is_capital && (last.1 || is_capital_word);
        if !is_capital_word {
            push_known(
                model,
                grams.get(3 - length..).unwrap_or_default(),
                &mut found,
            );
        }
    }
    found
}

/// Adds the n-grams that end with the last letter, shortest first.
fn push_known(model: &Model, grams: &[Letter], found: &mut Vec<u32>) {
    for size in 1..=grams.len() {
        let gram = grams.get(grams.len() - size..).unwrap_or_default();
        if size == 1 && gram.first().is_some_and(|letter| letter.0 == SPACE) {
            continue;
        }
        found.extend(model.find(key(gram.iter().map(|letter| letter.0))));
    }
}
