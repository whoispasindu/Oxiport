//! Entry points called by the hooks in `oxiport_python_multipart.multipart`.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString, PyTuple};

use crate::calls::{dispatch_multipart_events, dispatch_query_events, lookup_query_callbacks};
use crate::cells::FormCodes;
use crate::event::run_detached;
use crate::form::run_form;
use crate::guard::Guard;
use crate::machine::run_multipart;
use crate::options::parse_options_bytes;
use crate::parser::{
    Refs, read_exact_length, read_multipart_parser, read_query_parser, write_multipart_parser,
    write_query_parser,
};
use crate::query::run_querystring;
use crate::stop::{Found, Stop, finish};

const MULTIPART_MODULE_NAMES: &[&str] = &[
    "START",
    "START_BOUNDARY",
    "HEADER_FIELD_START",
    "HEADER_FIELD",
    "HEADER_VALUE_START",
    "HEADER_VALUE",
    "HEADER_VALUE_ALMOST_DONE",
    "HEADERS_ALMOST_DONE",
    "PART_DATA_START",
    "PART_DATA",
    "PART_DATA_END",
    "END_BOUNDARY",
    "END",
    "BOUNDARY_PADDING",
    "PREAMBLE",
    "FLAG_PART_BOUNDARY",
    "FLAG_LAST_BOUNDARY",
    "CR",
    "LF",
    "COLON",
    "SPACE",
    "HYPHEN",
    "TOKEN_CHARS",
    "TOKEN_CHARS_SET",
    "_BOUNDARY_PADDING_RE",
    "_LEADING_CRLF_RE",
    "MultipartParser",
    "MultipartParseError",
];

const QUERY_MODULE_NAMES: &[&str] = &[
    "BEFORE_FIELD",
    "FIELD_NAME",
    "FIELD_DATA",
    "AMPERSAND",
    "_AMPERSAND_RUN_RE",
    "_noop_event",
    "_noop_data",
    "QuerystringParser",
    "QuerystringParseError",
];

const OPTIONS_MODULE_NAMES: &[&str] = &["parse_options_header", "_parseparam"];

const FORM_MODULE_NAMES: &[&str] = &[
    "Field",
    "File",
    "FormParser",
    "MultipartParser",
    "QuerystringParser",
    "BaseParser",
    "parse_options_header",
    "_parseparam",
    "_missing",
    "_noop_event",
    "_noop_data",
    "START",
    "START_BOUNDARY",
    "HEADER_FIELD_START",
    "HEADER_FIELD",
    "HEADER_VALUE_START",
    "HEADER_VALUE",
    "HEADER_VALUE_ALMOST_DONE",
    "HEADERS_ALMOST_DONE",
    "PART_DATA_START",
    "PART_DATA",
    "PART_DATA_END",
    "END_BOUNDARY",
    "END",
    "BOUNDARY_PADDING",
    "PREAMBLE",
    "BEFORE_FIELD",
    "FIELD_NAME",
    "FIELD_DATA",
    "FLAG_PART_BOUNDARY",
    "FLAG_LAST_BOUNDARY",
    "CR",
    "LF",
    "COLON",
    "SPACE",
    "HYPHEN",
    "AMPERSAND",
    "TOKEN_CHARS",
    "TOKEN_CHARS_SET",
    "_AMPERSAND_RUN_RE",
    "_BOUNDARY_PADDING_RE",
    "_LEADING_CRLF_RE",
    "FormParserError",
    "MultipartParseError",
    "QuerystringParseError",
];

#[derive(Debug)]
struct Guards {
    multipart: Guard,
    querystring: Guard,
    options: Guard,
    form: Guard,
}

impl Guards {
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let base = module.getattr("BaseParser")?;
        let mp = module.getattr("MultipartParser")?;
        let qs = module.getattr("QuerystringParser")?;
        let form = module.getattr("FormParser")?;
        let field = module.getattr("Field")?;
        Ok(Self {
            multipart: Guard::new(
                same,
                &[
                    (module.clone(), MULTIPART_MODULE_NAMES),
                    (base.clone(), &["callback"]),
                    (mp.clone(), &["_internal_write", "write"]),
                ],
            )?,
            querystring: Guard::new(
                same,
                &[
                    (module.clone(), QUERY_MODULE_NAMES),
                    (base.clone(), &["callback"]),
                    (qs.clone(), &["_internal_write", "write"]),
                ],
            )?,
            options: Guard::new(same, &[(module.clone(), OPTIONS_MODULE_NAMES)])?,
            form: Guard::new(
                same,
                &[
                    (module.clone(), FORM_MODULE_NAMES),
                    (base, &["callback"]),
                    (mp, &["_internal_write", "write"]),
                    (qs, &["_internal_write", "write"]),
                    (form, &["__init__", "write"]),
                    (
                        field,
                        &[
                            "__init__", "write", "on_data", "on_end", "finalize", "set_none",
                        ],
                    ),
                ],
            )?,
        })
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.multipart.traverse(visit)?;
        self.querystring.traverse(visit)?;
        self.options.traverse(visit)?;
        self.form.traverse(visit)
    }
}

#[derive(Debug)]
struct Core {
    guards: Guards,
    refs: Refs,
    codes: FormCodes,
}

/// The compiled fast paths and their saved Python bindings.
#[pyclass(module = "oxiport_python_multipart._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let refs = Refs::new(module)?;
        let codes = FormCodes::new(module, &refs)?;
        let guards = Guards::new(module, same)?;
        Ok(Self(Some(Core {
            guards,
            refs,
            codes,
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guards.traverse(&visit)?;
            core.refs.traverse(&visit)?;
            core.codes.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Fast path for `MultipartParser._internal_write`.
    fn multipart(
        &self,
        parser: &Bound<'_, PyAny>,
        data: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
    ) -> PyResult<Option<usize>> {
        finish(
            self.core()
                .and_then(|core| core.run_mp(parser, data, length)),
        )
    }

    /// Fast path for `QuerystringParser._internal_write`.
    fn querystring(
        &self,
        parser: &Bound<'_, PyAny>,
        data: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
    ) -> PyResult<Option<usize>> {
        finish(
            self.core()
                .and_then(|core| core.run_qs(parser, data, length)),
        )
    }

    /// Fast path for `parse_options_header`.
    fn options<'py>(&self, value: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        finish(self.core().and_then(|core| core.run_options(value)))
    }

    /// Fast path for `FormParser.write`.
    fn form(&self, me: &Bound<'_, PyAny>, data: &Bound<'_, PyAny>) -> PyResult<Option<usize>> {
        finish(self.core().and_then(|core| core.run_form_hook(me, data)))
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl Core {
    fn run_mp(
        &self,
        parser: &Bound<'_, PyAny>,
        data: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
    ) -> Found<usize> {
        let py = parser.py();
        self.guards.multipart.check(py)?;
        let data = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
        let len = read_exact_length(length, data.as_bytes().len())?;
        let (input, boundary, marks_dict) = read_multipart_parser(parser, &self.refs, &[])?;
        let slice = data.as_bytes().get(..len).ok_or(Stop::NotMine)?;
        let b_raw = boundary.as_bytes();
        let out = run_detached(py, len, || run_multipart(slice, b_raw, input))?;
        dispatch_multipart_events(
            parser,
            &self.refs,
            data,
            &boundary,
            &marks_dict,
            &out.events,
        )?;
        write_multipart_parser(parser, &self.refs, &out)?;
        Ok(len)
    }

    fn run_qs(
        &self,
        parser: &Bound<'_, PyAny>,
        data: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
    ) -> Found<usize> {
        let py = parser.py();
        self.guards.querystring.check(py)?;
        let data = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
        let len = read_exact_length(length, data.as_bytes().len())?;
        let (state, found_sep, strict) = read_query_parser(parser, &self.refs, &[])?;
        let slice = data.as_bytes().get(..len).ok_or(Stop::NotMine)?;
        let out = run_detached(py, len, || run_querystring(slice, state, found_sep, strict))?;
        let cbs = lookup_query_callbacks(parser, &self.refs)?;
        dispatch_query_events(&cbs, data, &out.events)?;
        write_query_parser(parser, &self.refs, out.state, out.found_sep)?;
        Ok(len)
    }

    fn run_options<'py>(&self, value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyTuple>> {
        let py = value.py();
        self.guards.options.check(py)?;
        let (ctype, params) = if let Ok(text) = value.cast_exact::<PyString>() {
            let cow = text.to_cow().map_err(|_| Stop::NotMine)?;
            let raw: Result<Vec<u8>, _> = cow.chars().map(u8::try_from).collect();
            parse_options_bytes(&raw.map_err(|_| Stop::NotMine)?)
        } else if let Ok(bytes) = value.cast_exact::<PyBytes>() {
            parse_options_bytes(bytes.as_bytes())
        } else {
            return Err(Stop::NotMine);
        };
        let dict = PyDict::new(py);
        for (k, v) in params {
            dict.set_item(PyBytes::new(py, &k), PyBytes::new(py, &v))?;
        }
        Ok(PyTuple::new(
            py,
            [PyBytes::new(py, &ctype).into_any(), dict.into_any()],
        )?)
    }

    fn run_form_hook(&self, me: &Bound<'_, PyAny>, data: &Bound<'_, PyAny>) -> Found<usize> {
        self.guards.form.check(me.py())?;
        run_form(me, data, &self.refs, &self.codes)
    }
}
