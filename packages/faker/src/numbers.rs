//! Whole numbers: reading them, and the spread around one that `randomize_nb_elements` draws.

use pyo3::prelude::*;
use pyo3::types::PyInt;

use crate::rng::Rng;

/// The most items Rust makes in one call. Python handles more, and runs out of memory as it should.
const MOST: i64 = 1_000_000;

/// The value of an ordinary `int` that leaves room to calculate with.
pub fn whole(value: &Bound<'_, PyAny>) -> Option<i64> {
    const LIMIT: i64 = 1 << 62;
    if !value.is_exact_instance_of::<PyInt>() {
        return None;
    }
    value
        .extract::<i64>()
        .ok()
        .filter(|number| (-LIMIT..LIMIT).contains(number))
}

/// Whether Rust makes `count` of something.
pub fn fits(count: i64) -> bool {
    (0..=MOST).contains(&count)
}

/// `randomize_nb_elements(number, min=1)` for a `number` that fits.
pub fn around(rng: &Rng<'_>, number: i64) -> PyResult<i64> {
    let percent = rng.between(60, 140)?;
    Ok((((number * percent) as f64 / 100.0) as i64).max(1))
}
