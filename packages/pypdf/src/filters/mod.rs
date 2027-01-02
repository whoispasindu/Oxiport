//! Pure Rust decoders for PDF stream filters and predictors.

pub mod ascii85;
pub mod lzw;
pub mod png;
pub mod run_length;
pub mod tiff;

use pyo3::prelude::*;

use crate::stop::{Found, Watch};

/// Inputs at or above this size release the GIL while decoding.
const DETACH_THRESHOLD: usize = 1024;

/// Whether `byte` is one of the six PDF whitespace characters (`WHITESPACES_AS_BYTES`).
pub fn is_pdf_whitespace(byte: u8) -> bool {
    matches!(byte, b'\x00' | b'\t' | b'\n' | b'\x0c' | b'\r' | b' ')
}

/// Runs a pure Rust decoder, releasing the GIL for larger inputs.
pub fn run_detached<F>(py: Python<'_>, data: &[u8], work: F) -> Found<Vec<u8>>
where
    F: FnOnce(&[u8], &mut Watch) -> Found<Vec<u8>> + Send,
{
    let mut watch = Watch::default();
    if data.len() >= DETACH_THRESHOLD {
        py.detach(|| work(data, &mut watch))
    } else {
        work(data, &mut watch)
    }
}
