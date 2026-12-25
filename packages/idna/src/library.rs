//! What Python calls.

use std::borrow::Cow;
use std::sync::OnceLock;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyByteArray, PyBytes, PyDict, PyString};

use crate::data::{Idna, Uts46};
use crate::domain::{self, Options};
use crate::guard::Names;
use crate::stop::{Found, Stop, answer, ensure};
use crate::unicode_tables::VERSIONS;
use crate::work::Work;
use crate::{bidi, label, remap};

/// The names in `core.py` that every call uses.
const PLAIN: [&str; 16] = [
    "_alabel_prefix",
    "_bidi_ulabel",
    "_check_bidi_domain",
    "_check_std3",
    "_is_rtl_label",
    "_ldh_label_re",
    "_max_domain_length",
    "_max_input_length",
    "_std3_disallowed_re",
    "_unicode_dots_re",
    "alabel",
    "check_label",
    "ulabel",
    "uts46_remap",
    "valid_label_length",
    "valid_string_length",
];

/// The names in `core.py` for work on characters outside letters, digits and hyphens.
const TEXT: [&str; 28] = [
    "_STATUS_DEVIATION",
    "_STATUS_IGNORED",
    "_STATUS_MAPPED",
    "_STATUS_VALID",
    "_bidi_joiner_l_or_d",
    "_bidi_joiner_r_or_d",
    "_bidi_ltr_allowed",
    "_bidi_ltr_valid_ending",
    "_bidi_rtl_allowed",
    "_bidi_rtl_categories",
    "_bidi_rtl_first",
    "_bidi_rtl_numeric",
    "_bidi_rtl_valid_ending",
    "_combining_class",
    "_is_script",
    "_joining_type",
    "_punycode",
    "_virama_combining_class",
    "bisect",
    "check_bidi",
    "check_hyphen_ok",
    "check_initial_combiner",
    "check_nfc",
    "idnadata",
    "intranges_contain",
    "unicodedata",
    "valid_contextj",
    "valid_contexto",
];

/// The names that `check_bidi` uses for a label without right-to-left characters.
const DIRECTIONS: [&str; 3] = ["_bidi_rtl_categories", "_max_input_length", "unicodedata"];
const TABLES: [&str; 3] = ["codepoint_classes", "joining_types", "scripts"];
const RANGES: [&str; 4] = [
    "_decode_range",
    "_encode_range",
    "bisect",
    "intranges_contain",
];
const UNICODE: [&str; 5] = [
    "bidirectional",
    "category",
    "combining",
    "name",
    "normalize",
];

/// Everything that is watched, and the tables.
#[pyclass(frozen, module = "oxiport_idna._core")]
pub struct Library {
    plain: Names,
    /// What it takes to know that a label of ASCII has no right-to-left character.
    directions: [Names; 2],
    /// The dictionaries for work on characters, the ones of `core.py` first.
    text: Vec<Names>,
    normalize: Py<PyAny>,
    is_same: Py<PyAny>,
    is_known_unicode: bool,
    idna: OnceLock<Idna>,
    uts46: OnceLock<Uts46>,
}

fn dict_of<'py>(value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    Ok(value.cast_exact::<PyDict>().map_err(PyErr::from)?.clone())
}

/// The names of a module.
fn vars<'py>(module: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    dict_of(&module.getattr("__dict__")?)
}

/// The dictionaries for work on characters.
fn watched(core: &Bound<'_, PyDict>, ranges: &Bound<'_, PyDict>) -> Found<Vec<Names>> {
    let py = core.py();
    let own = Names::new(core, &TEXT)?;
    let idnadata = Names::new(&vars(&own.value(py, "idnadata")?)?, &TABLES)?;
    let unicodedata = Names::new(&vars(&own.value(py, "unicodedata")?)?, &UNICODE)?;
    let bisect = Names::new(
        &vars(&own.value(py, "bisect")?)?,
        &["bisect_left", "bisect_right"],
    )?;
    let mut all = vec![own, Names::new(ranges, &RANGES)?, unicodedata, bisect];
    for (name, keys) in TABLES.iter().zip([
        &["PVALID", "CONTEXTJ", "CONTEXTO"][..],
        &["C", "D", "L", "R", "T"],
        &["Greek", "Han", "Hebrew", "Hiragana", "Katakana"],
    ]) {
        all.push(Names::new(&dict_of(&idnadata.value(py, name)?)?, keys)?);
    }
    all.push(idnadata);
    Ok(all)
}

fn directions(core: &Bound<'_, PyDict>) -> Found<[Names; 2]> {
    let own = Names::new(core, &DIRECTIONS)?;
    let module = own.value(core.py(), "unicodedata")?;
    Ok([Names::new(&vars(&module)?, &["bidirectional"])?, own])
}

impl Library {
    fn check_directions(&self, py: Python<'_>) -> Found<()> {
        let is_same = self.is_same.bind(py);
        self.directions
            .iter()
            .try_for_each(|names| names.check(is_same))
    }

    pub fn check_plain(&self, py: Python<'_>) -> Found<()> {
        self.plain.check(self.is_same.bind(py))
    }

    pub fn check_text(&self, py: Python<'_>) -> Found<()> {
        let is_same = self.is_same.bind(py);
        self.text.iter().try_for_each(|names| names.check(is_same))
    }

    /// The tables of `idnadata.py`. Call `check_text` first, so that they are the original ones.
    pub fn idna(&self, py: Python<'_>) -> Found<&Idna> {
        if let Some(idna) = self.idna.get() {
            return Ok(idna);
        }
        let idnadata = self.text.last().ok_or(Stop::NotMine)?;
        let table = |name| dict_of(&idnadata.value(py, name)?);
        let idna = Idna::read(
            &table("codepoint_classes")?,
            &table("joining_types")?,
            &table("scripts")?,
        )?;
        Ok(self.idna.get_or_init(|| idna))
    }

    /// The table of `uts46data.py`, which is only there when Python has imported that module.
    pub fn uts46(&self, py: Python<'_>) -> Found<&Uts46> {
        let uts46 = self.uts46.get().ok_or(Stop::NotMine)?;
        uts46.check(self.is_same.bind(py))?;
        Ok(uts46)
    }

    pub fn is_known_unicode(&self) -> bool {
        self.is_known_unicode
    }

    pub fn normalize<'py>(&self, text: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
        Ok(self.normalize.bind(text.py()).call1(("NFC", text))?)
    }
}

/// The text of a `str` that is not too long for any function. Lone surrogates are left to Python.
fn text<'a>(value: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    let value = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    ensure(value.len()? <= 1024)?;
    value.to_cow().map_err(|_| Stop::NotMine)
}

/// A copy of `bytes` or `bytearray` of at most `longest` bytes.
fn bytes_of(value: &Bound<'_, PyAny>, longest: usize) -> Found<Vec<u8>> {
    if let Ok(bytes) = value.cast_exact::<PyBytes>() {
        ensure(bytes.as_bytes().len() <= longest)?;
        return Ok(bytes.as_bytes().to_vec());
    }
    let bytes = value
        .cast_exact::<PyByteArray>()
        .map_err(|_| Stop::NotMine)?;
    ensure(bytes.len() <= longest)?;
    Ok(bytes.to_vec())
}

/// The text of a `str`, or of `bytes` or `bytearray` that are ASCII.
fn domain_text<'a>(value: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    if value.is_exact_instance_of::<PyString>() {
        return text(value);
    }
    let bytes = bytes_of(value, 1024)?;
    ensure(bytes.is_ascii())?;
    String::from_utf8(bytes)
        .map(Cow::Owned)
        .map_err(|_| Stop::NotMine)
}

fn flag(value: &Bound<'_, PyAny>) -> Found<bool> {
    let value = value.cast_exact::<PyBool>().map_err(|_| Stop::NotMine)?;
    Ok(value.is_true())
}

fn options(
    strict: &Bound<'_, PyAny>,
    uts46: &Bound<'_, PyAny>,
    std3: &Bound<'_, PyAny>,
) -> Found<Options> {
    Ok(Options {
        strict: flag(strict)?,
        uts46: flag(uts46)?,
        std3: flag(std3)?,
    })
}

/// The input object again if the result is the same text, and a new `str` if not.
fn string<'py>(result: Cow<'_, str>, input: &Bound<'py, PyAny>) -> Bound<'py, PyAny> {
    match result {
        Cow::Borrowed(_) if input.is_exact_instance_of::<PyString>() => input.clone(),
        result => PyString::new(input.py(), &result).into_any(),
    }
}

#[pymethods]
impl Library {
    /// `core` and `ranges` are the names in `core.py` and `intranges.py`.
    #[new]
    fn new(
        core: &Bound<'_, PyDict>,
        ranges: &Bound<'_, PyDict>,
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = core.py();
        let unicodedata = py.import("unicodedata")?;
        let version: String = unicodedata.getattr("unidata_version")?.extract()?;
        let watched = Names::new(core, &PLAIN)
            .and_then(|plain| Ok((plain, directions(core)?, watched(core, ranges)?)));
        let (plain, directions, text) = watched.map_err(|stop| match stop {
            Stop::Raised(error) => error,
            Stop::NotMine => {
                pyo3::exceptions::PyImportError::new_err("oxiport_idna is not complete")
            }
        })?;
        Ok(Self {
            plain,
            directions,
            text,
            normalize: unicodedata.getattr("normalize")?.unbind(),
            is_same: is_same.clone().unbind(),
            is_known_unicode: VERSIONS.contains(&version.as_str()),
            idna: OnceLock::new(),
            uts46: OnceLock::new(),
        })
    }

    /// Takes the table of `uts46data.py` when Python has made it.
    fn watch_uts46(&self, module: &Bound<'_, PyDict>) -> PyResult<()> {
        if let Some(uts46) = answer(Uts46::new(module))? {
            self.uts46.get_or_init(|| uts46);
        }
        Ok(())
    }

    fn encode<'py>(
        &self,
        s: &Bound<'py, PyAny>,
        strict: &Bound<'py, PyAny>,
        uts46: &Bound<'py, PyAny>,
        std3_rules: &Bound<'py, PyAny>,
        transitional: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        answer((|| {
            ensure(!flag(transitional)?)?;
            let options = options(strict, uts46, std3_rules)?;
            let text = domain_text(s)?;
            let work = Work::new(s.py(), self)?;
            let result = domain::encode(&work, &text, options)?;
            Ok(PyBytes::new(s.py(), &result))
        })())
    }

    fn decode<'py>(
        &self,
        s: &Bound<'py, PyAny>,
        strict: &Bound<'py, PyAny>,
        uts46: &Bound<'py, PyAny>,
        std3_rules: &Bound<'py, PyAny>,
        display: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        answer((|| {
            let options = options(strict, uts46, std3_rules)?;
            let display = flag(display)?;
            let text = domain_text(s)?;
            let work = Work::new(s.py(), self)?;
            let result = domain::decode(&work, &text, options, display)?;
            Ok(string(result, s))
        })())
    }

    fn uts46_remap<'py>(
        &self,
        domain: &Bound<'py, PyAny>,
        std3_rules: &Bound<'py, PyAny>,
        transitional: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        answer((|| {
            ensure(!flag(transitional)?)?;
            let std3 = flag(std3_rules)?;
            let text = text(domain)?;
            let work = Work::new(domain.py(), self)?;
            remap::remap_object(&work, domain, &text, std3)
        })())
    }

    fn check_label(&self, label: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        answer((|| {
            let text = label_text(label)?;
            let work = Work::new(label.py(), self)?;
            label::check(&work, &text)?;
            Ok(true)
        })())
    }

    fn check_bidi(
        &self,
        label: &Bound<'_, PyAny>,
        check_ltr: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        answer((|| {
            let check_ltr = flag(check_ltr)?;
            let text = text(label)?;
            let characters: Vec<char> = text.chars().collect();
            if !check_ltr && text.is_ascii() {
                self.check_directions(label.py())?;
                return Ok(true);
            }
            let work = Work::new(label.py(), self)?;
            bidi::check(&work, &characters, check_ltr)?;
            Ok(true)
        })())
    }

    fn alabel<'py>(&self, label: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyBytes>>> {
        answer((|| {
            let text = text(label)?;
            ensure(!text.is_empty())?;
            let work = Work::new(label.py(), self)?;
            let mut output = Vec::new();
            domain::push_alabel(&work, &text, &mut output)?;
            Ok(PyBytes::new(label.py(), &output))
        })())
    }

    fn ulabel<'py>(&self, label: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        answer((|| {
            let text = domain_text(label)?;
            let work = Work::new(label.py(), self)?;
            let result = domain::ulabel(&work, &text)?;
            Ok(string(result, label))
        })())
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.plain.traverse(&visit)?;
        for names in self.text.iter().chain(&self.directions) {
            names.traverse(&visit)?;
        }
        if let Some(uts46) = self.uts46.get() {
            uts46.traverse(&visit)?;
        }
        visit.call(&self.normalize)?;
        visit.call(&self.is_same)
    }
}

/// The text of a label that may be given as UTF-8.
fn label_text<'a>(value: &'a Bound<'_, PyAny>) -> Found<Cow<'a, str>> {
    if value.is_exact_instance_of::<PyString>() {
        return text(value);
    }
    let bytes = bytes_of(value, 1024)?;
    String::from_utf8(bytes)
        .map(Cow::Owned)
        .map_err(|_| Stop::NotMine)
}
