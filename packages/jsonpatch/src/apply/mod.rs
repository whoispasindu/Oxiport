//! Applies a validated JSON Patch to a plain JSON document.

mod steps;

use pyo3::prelude::*;

use crate::operation::{self, PatchClasses};
use crate::stop::{Found, Stop, Watch};

/// Runs as many patch operations as possible in Rust, returning `(doc, done)`.
pub fn run<'py>(
    me: &Bound<'py, PyAny>,
    mut doc: Bound<'py, PyAny>,
    classes: &PatchClasses,
) -> Found<(Bound<'py, PyAny>, usize)> {
    let ops = operation::read_all(me, classes)?;
    let mut watch = Watch::default();
    for (done, op) in ops.iter().enumerate() {
        watch.step()?;
        match steps::apply_one(doc.clone(), op, &mut watch) {
            Ok(next) => doc = next,
            Err(Stop::NotMine) => return Ok((doc, done)),
            Err(Stop::Raised(error)) => return Err(Stop::Raised(error)),
        }
    }
    Ok((doc, ops.len()))
}
