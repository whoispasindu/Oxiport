//! `NGram.normalize` and `str.isupper` for one character.

use std::sync::atomic::{AtomicU8, Ordering};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::points::{self, SPACE};
use crate::tables::Tables;

/// Answers of `str.isupper` so far: 0 not asked yet, 1 no, 2 yes.
static UPPER: [AtomicU8; 0x11_0000] = [const { AtomicU8::new(0) }; 0x11_0000];

/// What the running Python says, which depends on its version of Unicode.
pub fn is_upper(py: Python<'_>, point: u32) -> PyResult<bool> {
    if point < 0x80 {
        return Ok(u8::try_from(point).is_ok_and(|byte| byte.is_ascii_uppercase()));
    }
    let Some(slot) = UPPER.get(point as usize) else {
        return Ok(false);
    };
    let known = slot.load(Ordering::Relaxed);
    if known != 0 {
        return Ok(known == 2);
    }
    let text = points::write(py, &[point])?;
    let is_upper: bool = text.call_method0(intern!(py, "isupper"))?.extract()?;
    slot.store(1 + u8::from(is_upper), Ordering::Relaxed);
    Ok(is_upper)
}

/// `NGram.CJK_MAP.get(ch, ch)`. `None` if a program has put something else than one character there.
fn kanji(map: &Bound<'_, PyDict>, point: u32) -> PyResult<Option<u32>> {
    let text = points::write(map.py(), &[point])?;
    let Some(found) = map.get_item(text)? else {
        return Ok(Some(point));
    };
    let Ok(found) = found.cast_exact::<PyString>() else {
        return Ok(None);
    };
    let found = points::read(found)?;
    Ok(found.first().copied().filter(|_| found.len() == 1))
}

/// The character that n-grams get instead of this one.
pub fn normalize(tables: &Tables, map: &Bound<'_, PyDict>, point: u32) -> PyResult<Option<u32>> {
    Ok(Some(match point {
        0..0x80 => {
            let is_letter = u8::try_from(point).is_ok_and(|byte| byte.is_ascii_alphabetic());
            if is_letter { point } else { SPACE }
        }
        0x80..0x100 if tables.latin1_excluded.contains(&point) => SPACE,
        0x0219 => 0x015F,
        0x021B => 0x0163,
        0x2000..=0x206F => SPACE,
        0x06CC => 0x064A,
        0x1EA0..=0x1EFF => 0x1EC3,
        0x3040..=0x309F => 0x3042,
        0x30A0..=0x30FF => 0x30A2,
        0x3100..=0x312F | 0x31A0..=0x31BF => 0x3105,
        0x4E00..=0x9FFF => return kanji(map, point),
        0xAC00..=0xD7AF => 0xAC00,
        _ => point,
    }))
}
