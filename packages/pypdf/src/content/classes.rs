//! Cached Python classes and constructors for the content stream parser.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};

use crate::guard::Modules;
use crate::stop::Found;

/// How string tokens should be turned into `ByteStringObject` or `TextStringObject`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodingMode {
    Default,
    Bytes,
    Other,
}

/// Cached Python classes and constructors used by the content stream parser.
#[derive(Debug)]
pub struct ContentClasses {
    pub indirect: Py<PyAny>,
    pub dictionary: Py<PyAny>,
    pub boolean: Py<PyAny>,
    pub null: Py<PyAny>,
    pub budget: Py<PyAny>,
    pub font: Py<PyAny>,
    pub extractor: Py<PyAny>,
    pub text: Py<PyAny>,
    pub float_new: Py<PyAny>,
    pub int_new: Py<PyAny>,
    pub str_new: Py<PyAny>,
    pub bytes_new: Py<PyAny>,
    pub float_object: Py<PyAny>,
    pub number_object: Py<PyAny>,
    pub name_object: Py<PyAny>,
    pub byte_string_object: Py<PyAny>,
    pub text_string_object: Py<PyAny>,
    pub array_object: Py<PyAny>,
    pub create_string_object: Py<PyAny>,
    pub get_configuration: Py<PyAny>,
    pub empty_bytes: Py<PyBytes>,
}

impl ContentClasses {
    /// Captures constructors and PDF object classes at startup.
    pub fn new(py: Python<'_>, modules: &Modules<'_>) -> PyResult<Self> {
        let builtins = py.import("builtins")?;
        let base = &modules.generic_base;
        let ds = &modules.generic_data_structures;
        let g_utils = &modules.generic_utils;
        Ok(Self {
            indirect: ds.get_item("IndirectObject")?.unbind(),
            dictionary: ds.get_item("DictionaryObject")?.unbind(),
            boolean: ds.get_item("BooleanObject")?.unbind(),
            null: ds.get_item("NullObject")?.unbind(),
            budget: ds.get_item("StreamParsingBudget")?.unbind(),
            font: modules.extractor.get_item("Font")?.unbind(),
            extractor: modules.extractor.get_item("TextExtraction")?.unbind(),
            text: modules.text_extraction.clone().unbind(),
            float_new: builtins.getattr("float")?.getattr("__new__")?.unbind(),
            int_new: builtins.getattr("int")?.getattr("__new__")?.unbind(),
            str_new: builtins.getattr("str")?.getattr("__new__")?.unbind(),
            bytes_new: builtins.getattr("bytes")?.getattr("__new__")?.unbind(),
            float_object: base.get_item("FloatObject")?.unbind(),
            number_object: base.get_item("NumberObject")?.unbind(),
            name_object: base.get_item("NameObject")?.unbind(),
            byte_string_object: base.get_item("ByteStringObject")?.unbind(),
            text_string_object: base.get_item("TextStringObject")?.unbind(),
            array_object: ds.get_item("ArrayObject")?.unbind(),
            create_string_object: g_utils.get_item("create_string_object")?.unbind(),
            get_configuration: ds.get_item("get_configuration")?.unbind(),
            empty_bytes: PyBytes::new(py, b"").unbind(),
        })
    }

    /// Reads the current `array_maximum_element_count` from configuration.
    pub fn array_limit(&self, py: Python<'_>) -> Found<usize> {
        let cfg = self.get_configuration.bind(py).call0()?;
        let val = cfg.getattr(intern!(py, "array_maximum_element_count"))?;
        crate::library::convert::exact_usize(&val)
    }

    /// Visits all stored Python references for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.indirect)?;
        visit.call(&self.dictionary)?;
        visit.call(&self.boolean)?;
        visit.call(&self.null)?;
        visit.call(&self.budget)?;
        visit.call(&self.font)?;
        visit.call(&self.extractor)?;
        visit.call(&self.text)?;
        visit.call(&self.float_new)?;
        visit.call(&self.int_new)?;
        visit.call(&self.str_new)?;
        visit.call(&self.bytes_new)?;
        visit.call(&self.float_object)?;
        visit.call(&self.number_object)?;
        visit.call(&self.name_object)?;
        visit.call(&self.byte_string_object)?;
        visit.call(&self.text_string_object)?;
        visit.call(&self.array_object)?;
        visit.call(&self.create_string_object)?;
        visit.call(&self.get_configuration)?;
        visit.call(&self.empty_bytes)
    }
}

/// Parses `forced_encoding` into `EncodingMode`.
pub fn encoding_mode(value: Option<&Bound<'_, PyAny>>) -> EncodingMode {
    let Some(obj) = value else {
        return EncodingMode::Default;
    };
    if obj.is_none() {
        return EncodingMode::Default;
    }
    if obj
        .cast_exact::<PyString>()
        .is_ok_and(|t| t.to_cow().is_ok_and(|s| s == "bytes"))
    {
        return EncodingMode::Bytes;
    }
    EncodingMode::Other
}
