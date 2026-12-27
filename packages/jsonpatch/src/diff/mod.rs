//! Computes JSON Patches between two plain JSON documents.

mod arrays;
mod builder;
mod ids;
mod ops;
mod output;
mod places;
mod runs;
mod sequence;
mod tree;

use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::stop::{Found, Watch};

/// Options controlling diff generation.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub optimization: bool,
    pub tests: bool,
    pub append: bool,
}

/// Computes the diff between `src` and `dst`, returning a Python list of operation dicts.
pub fn run<'py>(
    src: &Bound<'py, PyAny>,
    dst: &Bound<'py, PyAny>,
    options: Options,
) -> Found<Bound<'py, PyList>> {
    let py = src.py();
    let mut watch = Watch::default();
    let (mut tree, src_id, dst_id, objects) = tree::Tree::ingest(src, dst, &mut watch)?;
    let ops = py.detach(|| {
        tree.build_ids(&mut watch)?;
        builder::build(&tree, src_id, dst_id, options, &mut watch)
    })?;
    output::build(py, &ops, &objects, &mut watch)
}
