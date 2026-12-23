//! `slugify` and `unidecode` for ASCII text, which needs no tables.

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::engine::Answer;
use crate::marks::plain;

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r' | '\x1c'..='\x1f')
}

fn slug(text: &str, allow_dots: bool) -> String {
    let kept = |c: &char| {
        c.is_ascii_alphanumeric()
            || matches!(c, '_' | '-')
            || is_space(*c)
            || allow_dots && *c == '.'
    };
    let kept: String = text.chars().filter(kept).collect();
    let mut slug = String::with_capacity(kept.len());
    for c in kept.trim_matches(is_space).chars() {
        if c != '-' && !is_space(c) {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug
}

pub fn slugify<'py>(value: &Bound<'py, PyAny>, allow_dots: &Bound<'py, PyAny>) -> Answer<'py> {
    let (Some(text), Ok(allow_dots)) = (plain(value), allow_dots.extract::<bool>()) else {
        return Ok(None);
    };
    Ok(text
        .is_ascii()
        .then(|| PyString::new(value.py(), &slug(&text, allow_dots)).into_any()))
}
