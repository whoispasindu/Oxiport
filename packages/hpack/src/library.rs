//! The entry points called by the original Python methods.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList, PyTuple};

use crate::decode;
use crate::encode;
use crate::guard::Guard;
use crate::huffman;
use crate::huffman_decode;
use crate::names::{DETACH_BYTES, Names};
use crate::stop::{Found, Stop, Watch, finish};

const HUFFMAN_TABLE_NAMES: &[&str] = &[
    "HUFFMAN_TABLE",
    "HUFFMAN_COMPLETE",
    "HUFFMAN_EMIT_SYMBOL",
    "HUFFMAN_FAIL",
];

const HPACK_DECODE_NAMES: &[&str] = &[
    "HeaderTable",
    "HeaderTuple",
    "NeverIndexedHeaderTuple",
    "log",
    "decode_integer",
    "_unicode_if_needed",
    "table_entry_size",
    "decode_huffman",
    "VARINT_MAX_LENGTH",
    "_PREFIX_BIT_MAX_NUMBERS",
];

const HPACK_ENCODE_NAMES: &[&str] = &[
    "HeaderTable",
    "HeaderTuple",
    "NeverIndexedHeaderTuple",
    "HuffmanEncoder",
    "REQUEST_CODES",
    "REQUEST_CODES_LENGTH",
    "log",
    "INDEX_NONE",
    "INDEX_NEVER",
    "INDEX_INCREMENTAL",
    "encode_integer",
    "_to_bytes",
    "_PREFIX_BIT_MAX_NUMBERS",
];

const DECODER_NAMES: &[&str] = &[
    "decode",
    "header_table_size",
    "_assert_valid_table_size",
    "_update_encoding_context",
    "_decode_indexed",
    "_decode_literal_no_index",
    "_decode_literal_index",
    "_decode_literal",
];

const ENCODER_NAMES: &[&str] = &[
    "encode",
    "add",
    "_encode_indexed",
    "_encode_literal",
    "_encode_indexed_literal",
];

const TABLE_DECODE_NAMES: &[&str] = &[
    "STATIC_TABLE",
    "STATIC_TABLE_LENGTH",
    "get_by_index",
    "add",
    "maxsize",
    "_shrink",
];

const TABLE_ENCODE_NAMES: &[&str] = &[
    "STATIC_TABLE",
    "STATIC_TABLE_LENGTH",
    "STATIC_TABLE_MAPPING",
    "add",
    "search",
    "_shrink",
];

#[derive(Debug)]
struct Core {
    names: Names,
    guard_huffman_decode: Guard,
    guard_huffman_encode: Guard,
    guard_decode: Guard,
    guard_encode: Guard,
}

struct Owners<'py> {
    hpack: Bound<'py, PyAny>,
    table: Bound<'py, PyAny>,
    huffman_table: Bound<'py, PyAny>,
    decoder: Bound<'py, PyAny>,
    encoder: Bound<'py, PyAny>,
    header_table: Bound<'py, PyAny>,
    huffman_encoder: Bound<'py, PyAny>,
    header_tuple: Bound<'py, PyAny>,
    never_indexed: Bound<'py, PyAny>,
}

/// The fast paths and their original Python bindings.
#[pyclass(module = "oxiport_hpack._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        hpack: &Bound<'_, PyAny>,
        table: &Bound<'_, PyAny>,
        huffman_mod: &Bound<'_, PyAny>,
        huffman_constants: &Bound<'_, PyAny>,
        huffman_table: &Bound<'_, PyAny>,
        struct_mod: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let names = Names::new(hpack, table, huffman_mod, huffman_constants, struct_mod)?;
        let owners = Owners {
            hpack: hpack.clone(),
            table: table.clone(),
            huffman_table: huffman_table.clone(),
            decoder: hpack.getattr("Decoder")?,
            encoder: hpack.getattr("Encoder")?,
            header_table: table.getattr("HeaderTable")?,
            huffman_encoder: huffman_mod.getattr("HuffmanEncoder")?,
            header_tuple: struct_mod.getattr("HeaderTuple")?,
            never_indexed: struct_mod.getattr("NeverIndexedHeaderTuple")?,
        };
        Ok(Self(Some(Core {
            names,
            guard_huffman_decode: Guard::new(
                same,
                &[(owners.huffman_table.clone(), HUFFMAN_TABLE_NAMES)],
            )?,
            guard_huffman_encode: Guard::new(
                same,
                &[(owners.huffman_encoder.clone(), &["encode"])],
            )?,
            guard_decode: build_decode_guard(same, &owners)?,
            guard_encode: build_encode_guard(same, &owners)?,
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.names.traverse(&visit)?;
            core.guard_huffman_decode.traverse(&visit)?;
            core.guard_huffman_encode.traverse(&visit)?;
            core.guard_decode.traverse(&visit)?;
            core.guard_encode.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Decodes an exact `bytes` Huffman string, declining on any error.
    fn decode_huffman<'py>(
        &self,
        data: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(self.core().and_then(|core| core.decode_huffman(data)))
    }

    /// Encodes an exact `bytes` string with a default `HuffmanEncoder`.
    fn encode_huffman<'py>(
        &self,
        coder: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        finish(
            self.core()
                .and_then(|core| core.encode_huffman(coder, data)),
        )
    }

    /// Decodes an HPACK header block for an exact `Decoder`.
    fn decode<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
        raw: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.core().and_then(|core| core.decode(me, data, raw)))
    }

    /// Encodes headers from an iterator for an exact `Encoder`.
    fn encode<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        headers: &Bound<'py, PyAny>,
        huffman_flag: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        finish(
            self.core()
                .and_then(|core| core.encode(me, headers, huffman_flag)),
        )
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl Core {
    fn decode_huffman<'py>(&self, data: &Bound<'py, PyAny>) -> Found<Bound<'py, PyBytes>> {
        let py = data.py();
        self.guard_huffman_decode.check(py)?;
        let bytes = data
            .cast_exact::<PyBytes>()
            .map_err(|_| Stop::NotMine)?
            .as_bytes();
        let decoded = if bytes.len() > DETACH_BYTES {
            let mut watch = Watch::default();
            py.detach(|| huffman_decode::decode_watched(bytes, &mut watch))?
        } else {
            huffman_decode::decode(bytes)
        }
        .ok_or(Stop::NotMine)?;
        Ok(PyBytes::new(py, &decoded))
    }

    fn encode_huffman<'py>(
        &self,
        coder: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyBytes>> {
        let py = coder.py();
        self.guard_huffman_encode.check(py)?;
        self.names.check_huffman_coder(coder)?;
        let bytes = data
            .cast_exact::<PyBytes>()
            .map_err(|_| Stop::NotMine)?
            .as_bytes();
        let mut out = Vec::new();
        if bytes.len() > DETACH_BYTES {
            let mut watch = Watch::default();
            py.detach(|| huffman::encode_watched(bytes, &mut out, &mut watch))?;
        } else {
            huffman::encode(bytes, &mut out);
        }
        Ok(PyBytes::new(py, &out))
    }

    fn decode<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
        raw: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyList>> {
        let py = me.py();
        self.guard_decode.check(py)?;
        if self.names.debug_enabled(py)? {
            return Err(Stop::NotMine);
        }
        decode::run(&self.names, me, data, raw)
    }

    fn encode<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        headers: &Bound<'py, PyAny>,
        huffman_flag: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyTuple>> {
        let py = me.py();
        self.guard_encode.check(py)?;
        if self.names.debug_enabled(py)? {
            return Err(Stop::NotMine);
        }
        encode::run(&self.names, me, headers, huffman_flag)
    }
}

fn build_decode_guard(same: &Bound<'_, PyAny>, owners: &Owners<'_>) -> PyResult<Guard> {
    Guard::new(
        same,
        &[
            (owners.hpack.clone(), HPACK_DECODE_NAMES),
            (owners.table.clone(), &["log", "table_entry_size"]),
            (owners.huffman_table.clone(), HUFFMAN_TABLE_NAMES),
            (owners.decoder.clone(), DECODER_NAMES),
            (owners.header_table.clone(), TABLE_DECODE_NAMES),
            (owners.header_tuple.clone(), &["__new__"]),
            (owners.never_indexed.clone(), &["__new__"]),
        ],
    )
}

fn build_encode_guard(same: &Bound<'_, PyAny>, owners: &Owners<'_>) -> PyResult<Guard> {
    Guard::new(
        same,
        &[
            (owners.hpack.clone(), HPACK_ENCODE_NAMES),
            (owners.table.clone(), &["log", "table_entry_size"]),
            (owners.encoder.clone(), ENCODER_NAMES),
            (owners.header_table.clone(), TABLE_ENCODE_NAMES),
            (owners.huffman_encoder.clone(), &["encode"]),
            (owners.header_tuple.clone(), &["indexable"]),
            (owners.never_indexed.clone(), &["indexable"]),
        ],
    )
}
