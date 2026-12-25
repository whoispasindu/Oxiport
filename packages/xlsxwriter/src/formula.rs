//! Formulas that need no work apart from taking off the equals sign.

use pyo3::prelude::*;
use pyo3::types::PyDict;

/// The formula as a cell stores it. Gives nothing if the original code has to read it.
pub fn plain<'t>(formula: &'t str, functions: &Bound<'_, PyDict>) -> Option<&'t str> {
    let is_unusual = formula.is_empty()
        || formula.starts_with('{')
        || formula.contains(".:")
        || formula.contains(":.")
        || has_new_function(formula, functions);
    (!is_unusual).then(|| formula.strip_prefix('=').unwrap_or(formula))
}

/// Whether a function that Excel got later may be in the formula. Quoted text counts too.
fn has_new_function(formula: &str, functions: &Bound<'_, PyDict>) -> bool {
    let is_name = |letter: char| matches!(letter, 'A'..='Z' | '0'..='9' | '.');
    let mut parts = formula.split('(').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            break;
        }
        let name = part.rsplit(|letter| !is_name(letter)).next().unwrap_or("");
        let is_new = |start: usize| {
            let name = name.get(start..).unwrap_or("");
            functions.contains(name).unwrap_or(true)
        };
        if is_new(0) || name.match_indices('.').any(|(dot, _)| is_new(dot + 1)) {
            return true;
        }
    }
    false
}
