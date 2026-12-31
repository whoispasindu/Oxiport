//! Cached Python classes, enum members, and interned keys from `multipart`.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::event::{MultipartState, Name, QueryState};
use crate::stop::{Found, Stop};

const MULTIPART_STATES: [(&str, MultipartState); 15] = [
    ("START", MultipartState::Start),
    ("START_BOUNDARY", MultipartState::StartBoundary),
    ("HEADER_FIELD_START", MultipartState::HeaderFieldStart),
    ("HEADER_FIELD", MultipartState::HeaderField),
    ("HEADER_VALUE_START", MultipartState::HeaderValueStart),
    ("HEADER_VALUE", MultipartState::HeaderValue),
    (
        "HEADER_VALUE_ALMOST_DONE",
        MultipartState::HeaderValueAlmostDone,
    ),
    ("HEADERS_ALMOST_DONE", MultipartState::HeadersAlmostDone),
    ("PART_DATA_START", MultipartState::PartDataStart),
    ("PART_DATA", MultipartState::PartData),
    ("PART_DATA_END", MultipartState::PartDataEnd),
    ("END_BOUNDARY", MultipartState::EndBoundary),
    ("END", MultipartState::End),
    ("BOUNDARY_PADDING", MultipartState::BoundaryPadding),
    ("PREAMBLE", MultipartState::Preamble),
];

const QUERY_STATES: [&str; 3] = ["BEFORE_FIELD", "FIELD_NAME", "FIELD_DATA"];

const MULTIPART_CB_KEYS: [&str; 9] = [
    "on_part_begin",
    "on_part_data",
    "on_part_end",
    "on_header_begin",
    "on_header_field",
    "on_header_value",
    "on_header_end",
    "on_headers_finished",
    "on_end",
];

const QUERY_CB_KEYS: [&str; 4] = [
    "on_field_start",
    "on_field_name",
    "on_field_data",
    "on_field_end",
];

const MARK_KEYS: [&str; 3] = ["header_field", "header_value", "part_data"];

/// Cached Python objects looked up once when the extension starts.
#[derive(Debug)]
pub struct Refs {
    pub multipart_parser: Py<PyAny>,
    pub querystring_parser: Py<PyAny>,
    pub form_parser: Py<PyAny>,
    pub field: Py<PyAny>,
    pub file: Py<PyAny>,
    pub allocate: Py<PyAny>,
    pub function_type: Py<PyAny>,
    pub code_type: Py<PyAny>,
    pub module_dict: Py<PyAny>,
    pub multipart_states: Vec<(Py<PyAny>, MultipartState)>,
    pub query_states: [Py<PyAny>; 3],
    pub mp_cb_keys: [Py<PyString>; 9],
    pub qs_cb_keys: [Py<PyString>; 4],
    pub mark_keys: [Py<PyString>; 3],
}

impl Refs {
    pub fn new(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let form_parser = module.getattr("FormParser")?;
        let init_fn = form_parser.getattr("__init__")?;
        let init_code = init_fn.getattr("__code__")?;
        let multipart_states = MULTIPART_STATES
            .iter()
            .map(|&(name, st)| Ok((module.getattr(name)?.unbind(), st)))
            .collect::<PyResult<Vec<_>>>()?;
        let [q0, q1, q2] = QUERY_STATES;
        Ok(Self {
            multipart_parser: module.getattr("MultipartParser")?.unbind(),
            querystring_parser: module.getattr("QuerystringParser")?.unbind(),
            form_parser: form_parser.unbind(),
            field: module.getattr("Field")?.unbind(),
            file: module.getattr("File")?.unbind(),
            allocate: py
                .import("builtins")?
                .getattr("object")?
                .getattr("__new__")?
                .unbind(),
            function_type: init_fn.get_type().into_any().unbind(),
            code_type: init_code.get_type().into_any().unbind(),
            module_dict: module.getattr("__dict__")?.unbind(),
            multipart_states,
            query_states: [
                module.getattr(q0)?.unbind(),
                module.getattr(q1)?.unbind(),
                module.getattr(q2)?.unbind(),
            ],
            mp_cb_keys: MULTIPART_CB_KEYS.map(|k| PyString::intern(py, k).unbind()),
            qs_cb_keys: QUERY_CB_KEYS.map(|k| PyString::intern(py, k).unbind()),
            mark_keys: MARK_KEYS.map(|k| PyString::intern(py, k).unbind()),
        })
    }

    pub fn mp_cb_key(&self, name: Name) -> &Py<PyString> {
        let [pb, pd, pe, hb, hf, hv, he, hfin, end] = &self.mp_cb_keys;
        match name {
            Name::PartBegin => pb,
            Name::PartData => pd,
            Name::PartEnd => pe,
            Name::HeaderBegin => hb,
            Name::HeaderField => hf,
            Name::HeaderValue => hv,
            Name::HeaderEnd => he,
            Name::HeadersFinished => hfin,
            Name::End => end,
        }
    }

    pub fn mark_key(&self, name: Name) -> Option<&Py<PyString>> {
        let [hf, hv, pd] = &self.mark_keys;
        match name {
            Name::HeaderField => Some(hf),
            Name::HeaderValue => Some(hv),
            Name::PartData => Some(pd),
            _ => None,
        }
    }

    pub fn multipart_state_obj(&self, state: MultipartState) -> Found<&Py<PyAny>> {
        self.multipart_states
            .iter()
            .find(|(_, st)| *st == state)
            .map(|(obj, _)| obj)
            .ok_or(Stop::NotMine)
    }

    pub fn decode_multipart_state(&self, obj: &Bound<'_, PyAny>) -> Found<MultipartState> {
        self.multipart_states
            .iter()
            .find(|(saved, _)| obj.is(saved))
            .map(|(_, st)| *st)
            .ok_or(Stop::NotMine)
    }

    pub fn query_state_obj(&self, state: QueryState) -> &Py<PyAny> {
        let [s0, s1, s2] = &self.query_states;
        match state {
            QueryState::BeforeField => s0,
            QueryState::FieldName => s1,
            QueryState::FieldData => s2,
        }
    }

    pub fn decode_query_state(&self, obj: &Bound<'_, PyAny>) -> Found<QueryState> {
        let [s0, s1, s2] = &self.query_states;
        if obj.is(s0) {
            Ok(QueryState::BeforeField)
        } else if obj.is(s1) {
            Ok(QueryState::FieldName)
        } else if obj.is(s2) {
            Ok(QueryState::FieldData)
        } else {
            Err(Stop::NotMine)
        }
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let single = [
            &self.multipart_parser,
            &self.querystring_parser,
            &self.form_parser,
            &self.field,
            &self.file,
            &self.allocate,
            &self.function_type,
            &self.code_type,
            &self.module_dict,
        ];
        for obj in single.into_iter().chain(&self.query_states) {
            visit.call(obj)?;
        }
        for (obj, _) in &self.multipart_states {
            visit.call(obj)?;
        }
        Ok(())
    }
}
