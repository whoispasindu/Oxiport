//! Saved Python classes, helpers, loggers, and exact-type checks.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyInt, PyList, PyTuple};

use crate::stop::{Found, Stop};

/// Saved Python objects needed by the fast paths.
#[derive(Debug)]
pub struct Names {
    pub encoder: Py<PyAny>,
    pub decoder: Py<PyAny>,
    pub header_table: Py<PyAny>,
    pub huffman_encoder: Py<PyAny>,
    pub header_tuple: Py<PyAny>,
    pub never_indexed: Py<PyAny>,
    pub request_codes: Py<PyAny>,
    pub request_codes_length: Py<PyAny>,
    pub static_mapping: Py<PyDict>,
    pub static_table: Vec<(Py<PyBytes>, Py<PyBytes>)>,
    pub deque: Py<PyAny>,
    pub tuple_new: Py<PyAny>,
    pub chain: Py<PyAny>,
    pub list_iter: Py<PyAny>,
    pub tuple_iter: Py<PyAny>,
    hpack_log_enabled: Py<PyAny>,
    table_log_enabled: Py<PyAny>,
}

impl Names {
    /// Collects the original classes, tables, and bound helpers at import time.
    pub fn new(
        hpack: &Bound<'_, PyAny>,
        table: &Bound<'_, PyAny>,
        huffman: &Bound<'_, PyAny>,
        huffman_constants: &Bound<'_, PyAny>,
        struct_mod: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = hpack.py();
        let header_table = table.getattr("HeaderTable")?;
        let static_table = read_static_table(&header_table)?;
        let static_mapping = header_table
            .getattr("STATIC_TABLE_MAPPING")?
            .cast_into_exact::<PyDict>()?;
        Ok(Self {
            encoder: hpack.getattr("Encoder")?.unbind(),
            decoder: hpack.getattr("Decoder")?.unbind(),
            header_table: header_table.unbind(),
            huffman_encoder: huffman.getattr("HuffmanEncoder")?.unbind(),
            header_tuple: struct_mod.getattr("HeaderTuple")?.unbind(),
            never_indexed: struct_mod.getattr("NeverIndexedHeaderTuple")?.unbind(),
            request_codes: huffman_constants.getattr("REQUEST_CODES")?.unbind(),
            request_codes_length: huffman_constants.getattr("REQUEST_CODES_LENGTH")?.unbind(),
            static_mapping: static_mapping.unbind(),
            static_table,
            deque: py.import("collections")?.getattr("deque")?.unbind(),
            tuple_new: py
                .import("builtins")?
                .getattr("tuple")?
                .getattr("__new__")?
                .unbind(),
            chain: py.import("itertools")?.getattr("chain")?.unbind(),
            list_iter: PyList::empty(py).try_iter()?.get_type().into_any().unbind(),
            tuple_iter: PyTuple::empty(py)
                .try_iter()?
                .get_type()
                .into_any()
                .unbind(),
            hpack_log_enabled: hpack.getattr("log")?.getattr("isEnabledFor")?.unbind(),
            table_log_enabled: table.getattr("log")?.getattr("isEnabledFor")?.unbind(),
        })
    }

    /// Returns whether either `hpack.hpack` or `hpack.table` logs at DEBUG level.
    pub fn debug_enabled(&self, py: Python<'_>) -> Found<bool> {
        let first = self
            .hpack_log_enabled
            .bind(py)
            .call1((10i32,))?
            .is_truthy()?;
        if first {
            return Ok(true);
        }
        Ok(self
            .table_log_enabled
            .bind(py)
            .call1((10i32,))?
            .is_truthy()?)
    }

    /// Returns whether `iterator` is a built-in list or tuple iterator.
    pub fn is_plain_iter(&self, iterator: &Bound<'_, PyAny>) -> bool {
        let kind = iterator.get_type();
        kind.is(&self.list_iter) || kind.is(&self.tuple_iter)
    }

    /// Builds a `HeaderTuple` or `NeverIndexedHeaderTuple` via `tuple.__new__`.
    pub fn make_header<'py>(
        &self,
        py: Python<'py>,
        never_indexed: bool,
        name: Bound<'py, PyAny>,
        value: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let cls = if never_indexed {
            &self.never_indexed
        } else {
            &self.header_tuple
        };
        let pair = PyTuple::new(py, [name, value])?;
        self.tuple_new.bind(py).call1((cls, pair))
    }

    /// Confirms an exact `HuffmanEncoder` backed by the default code lists.
    pub fn check_huffman_coder(&self, coder: &Bound<'_, PyAny>) -> Found<()> {
        let py = coder.py();
        if !coder.get_type().is(&self.huffman_encoder) {
            return Err(Stop::NotMine);
        }
        let dict = instance_dict(coder, 2)?;
        let codes = dict
            .get_item(pyo3::intern!(py, "huffman_code_list"))?
            .ok_or(Stop::NotMine)?;
        let lengths = dict
            .get_item(pyo3::intern!(py, "huffman_code_list_lengths"))?
            .ok_or(Stop::NotMine)?;
        if !codes.is(&self.request_codes) || !lengths.is(&self.request_codes_length) {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let items = [
            &self.encoder,
            &self.decoder,
            &self.header_table,
            &self.huffman_encoder,
            &self.header_tuple,
            &self.never_indexed,
            &self.request_codes,
            &self.request_codes_length,
            &self.deque,
            &self.tuple_new,
            &self.chain,
            &self.list_iter,
            &self.tuple_iter,
            &self.hpack_log_enabled,
            &self.table_log_enabled,
        ];
        for item in items {
            visit.call(item)?;
        }
        visit.call(&self.static_mapping)?;
        for (name, value) in &self.static_table {
            visit.call(name)?;
            visit.call(value)?;
        }
        Ok(())
    }
}

fn read_static_table(header_table: &Bound<'_, PyAny>) -> PyResult<Vec<(Py<PyBytes>, Py<PyBytes>)>> {
    let raw = header_table
        .getattr("STATIC_TABLE")?
        .cast_into_exact::<PyTuple>()?;
    let mut entries = Vec::with_capacity(raw.len());
    for item in raw.iter() {
        let pair = item.cast_into_exact::<PyTuple>()?;
        let name = pair.get_item(0)?.cast_into_exact::<PyBytes>()?.unbind();
        let value = pair.get_item(1)?.cast_into_exact::<PyBytes>()?.unbind();
        entries.push((name, value));
    }
    Ok(entries)
}

/// Returns an instance's `__dict__` if it is a plain dict with `expected` keys.
pub fn instance_dict<'py>(obj: &Bound<'py, PyAny>, expected: usize) -> Found<Bound<'py, PyDict>> {
    let py = obj.py();
    let dict = obj
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if dict.len() != expected {
        return Err(Stop::NotMine);
    }
    Ok(dict)
}

/// Extracts an exact Python `int` (rejecting `bool` and subclasses) as `i64`.
pub fn exact_i64(obj: &Bound<'_, PyAny>) -> Found<i64> {
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i64>()
        .map_err(|_| Stop::NotMine)
}

/// Extracts an exact Python `int` (rejecting `bool` and subclasses) as `usize`.
pub fn exact_usize(obj: &Bound<'_, PyAny>) -> Found<usize> {
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<usize>()
        .map_err(|_| Stop::NotMine)
}

/// Computes `32 + name_len + value_len` as `i64` without overflow.
pub fn entry_size(name_len: usize, value_len: usize) -> Found<i64> {
    let name_len = i64::try_from(name_len).map_err(|_| Stop::NotMine)?;
    let value_len = i64::try_from(value_len).map_err(|_| Stop::NotMine)?;
    32i64
        .checked_add(name_len)
        .and_then(|n| n.checked_add(value_len))
        .ok_or(Stop::NotMine)
}

/// Byte threshold above which Huffman work releases the GIL.
pub const DETACH_BYTES: usize = 16_384;
