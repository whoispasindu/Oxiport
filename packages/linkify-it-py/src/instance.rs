//! Reads what one `LinkifyIt` object holds, without running any of its code.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyString};

use crate::config::Configs;
use crate::scan::Kind;
use crate::stop::{Found, Stop};

/// What `__init__` puts into an object.
const ATTRIBUTES: [&str; 10] = [
    "default_options",
    "default_schemas",
    "tlds_2ch_src_re",
    "tlds_default",
    "_opts",
    "_schemas",
    "_compiled",
    "_tlds",
    "_tlds_replaced",
    "re",
];
const VALIDATORS: [(&str, Kind, &str); 3] = [
    ("_validate_http", Kind::Http, "http"),
    ("_validate_double_slash", Kind::DoubleSlash, "not_http"),
    ("_validate_mailto", Kind::Mailto, "mailto"),
];
/// `re.IGNORECASE | re.UNICODE`.
const FLAGS: u32 = 34;

/// The classes and functions that an object is compared with.
#[derive(Debug)]
pub struct Parts {
    class: Py<PyAny>,
    attributes: Vec<Py<PyString>>,
    functions: Vec<Py<PyAny>>,
    method: Py<PyAny>,
    function: Py<PyAny>,
    /// The code of the functions that `_create_normalizer` returns.
    normalizer: Py<PyAny>,
    pattern: Py<PyAny>,
}

/// The types of a bound method, a function, the normalizer's code and a pattern.
#[derive(FromPyObject)]
pub struct Types<'py>(
    Bound<'py, PyAny>,
    Bound<'py, PyAny>,
    Bound<'py, PyAny>,
    Bound<'py, PyAny>,
);

impl Parts {
    pub fn new(class: &Bound<'_, PyAny>, types: Types<'_>) -> PyResult<Self> {
        let py = class.py();
        let dict = class.getattr("__dict__")?;
        let Types(method, function, normalizer, pattern) = types;
        Ok(Self {
            class: class.clone().unbind(),
            attributes: ATTRIBUTES
                .iter()
                .map(|name| PyString::intern(py, name).unbind())
                .collect(),
            functions: VALIDATORS
                .iter()
                .map(|(name, ..)| Ok(dict.get_item(name)?.unbind()))
                .collect::<PyResult<_>>()?,
            method: method.unbind(),
            function: function.unbind(),
            normalizer: normalizer.unbind(),
            pattern: pattern.unbind(),
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        let all = [&self.class, &self.method, &self.function, &self.normalizer];
        for object in all.into_iter().chain(&self.functions) {
            visit.call(object)?;
        }
        visit.call(&self.pattern)
    }
}

/// An object of exactly `LinkifyIt`.
pub struct Instance<'l, 'py> {
    pub me: Bound<'py, PyAny>,
    dict: Bound<'py, PyDict>,
    parts: &'l Parts,
}

/// A value that is a dictionary of Python itself.
fn exact_dict<'py>(value: Option<Bound<'py, PyAny>>) -> Found<Bound<'py, PyDict>> {
    let value = value.ok_or(Stop::NotMine)?;
    value.cast_into_exact::<PyDict>().map_err(|_| Stop::NotMine)
}

impl<'l, 'py> Instance<'l, 'py> {
    pub fn new(me: &Bound<'py, PyAny>, parts: &'l Parts) -> Found<Self> {
        let py = me.py();
        if !me.get_type().is(&parts.class) {
            return Err(Stop::NotMine);
        }
        let dict = me.getattr(pyo3::intern!(py, "__dict__"))?;
        Ok(Self {
            me: me.clone(),
            dict: exact_dict(Some(dict))?,
            parts,
        })
    }

    /// Whether the object has its own `normalize`. Other new attributes are for the original code.
    pub fn has_own_normalize(&self) -> Found<bool> {
        let mut known = 0;
        let mut normalize = false;
        for (key, _) in self.dict.iter() {
            if self.parts.attributes.iter().any(|name| name.is(&key)) {
                known += 1;
            } else if key
                .cast_exact::<PyString>()
                .is_ok_and(|key| key == "normalize")
            {
                normalize = true;
            } else {
                return Err(Stop::NotMine);
            }
        }
        if known != ATTRIBUTES.len() {
            return Err(Stop::NotMine);
        }
        Ok(normalize)
    }

    fn attribute(&self, name: &str) -> Found<Bound<'py, PyDict>> {
        exact_dict(self.dict.get_item(name)?)
    }

    /// `self.re`.
    pub fn re(&self) -> Found<Bound<'py, PyDict>> {
        self.attribute(pyo3::intern!(self.me.py(), "re").to_cow()?.as_ref())
    }

    /// Whether an option is set.
    pub fn option(&self, name: &Bound<'py, PyString>) -> Found<bool> {
        let options = exact_dict(self.dict.get_item(pyo3::intern!(self.me.py(), "_opts"))?)?;
        let Some(value) = options.get_item(name)? else {
            return Ok(false);
        };
        if value.is_none() {
            return Ok(false);
        }
        let value = value.cast_exact::<PyBool>().map_err(|_| Stop::NotMine)?;
        Ok(value.is_true())
    }

    /// `self._compiled.get(name)`, if it is true.
    pub fn compiled(&self, name: &Bound<'py, PyString>) -> Found<Option<Bound<'py, PyDict>>> {
        let all = exact_dict(
            self.dict
                .get_item(pyo3::intern!(self.me.py(), "_compiled"))?,
        )?;
        match all.get_item(name)? {
            None => Ok(None),
            Some(value) if value.is_none() => Ok(None),
            Some(value) => {
                let value = exact_dict(Some(value))?;
                Ok((!value.is_empty()).then_some(value))
            }
        }
    }

    /// Which validator of the library an entry of `_compiled` has.
    pub fn kind(&self, entry: &Bound<'py, PyDict>) -> Found<Kind> {
        let py = self.me.py();
        let validate = entry.get_item(pyo3::intern!(py, "validate"))?;
        let validate = validate.ok_or(Stop::NotMine)?;
        if !validate.get_type().is(&self.parts.method)
            || !validate
                .getattr(pyo3::intern!(py, "__self__"))?
                .is(&self.me)
        {
            return Err(Stop::NotMine);
        }
        let function = validate.getattr(pyo3::intern!(py, "__func__"))?;
        let mut known = self.parts.functions.iter().zip(VALIDATORS);
        let found = known.find(|(own, _)| own.is(&function));
        found.map(|(_, (_, kind, _))| kind).ok_or(Stop::NotMine)
    }

    /// Makes `self.re` hold the pattern that the validator of `kind` compiles when it first runs.
    /// Gives the `---` option of that pattern.
    pub fn compile(&self, kind: Kind, configs: &Configs) -> Found<bool> {
        let py = self.me.py();
        let (method, key) = match kind {
            Kind::Http => ("_validate_http", "http"),
            Kind::DoubleSlash => ("_validate_double_slash", "not_http"),
            Kind::Mailto => ("_validate_mailto", "mailto"),
        };
        let re = self.re()?;
        let mut pattern = re.get_item(key)?;
        if pattern.as_ref().is_none_or(|one| one.is_none()) {
            self.me.call_method1(method, ("", 0))?;
            pattern = re.get_item(key)?;
        }
        let pattern = pattern.ok_or(Stop::NotMine)?;
        if !pattern.get_type().is(&self.parts.pattern) {
            return Err(Stop::NotMine);
        }
        let flags: u32 = pattern.getattr(pyo3::intern!(py, "flags"))?.extract()?;
        let source = pattern.getattr(pyo3::intern!(py, "pattern"))?;
        let source = source.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        let source = source.to_cow().map_err(|_| Stop::NotMine)?;
        let is_same = |dash: &bool| {
            let templates = configs.templates(*dash);
            let expected = match kind {
                Kind::Http => &templates.http,
                Kind::DoubleSlash => &templates.not_http,
                Kind::Mailto => &templates.mailto,
            };
            source == expected.as_str()
        };
        let dash = [false, true].into_iter().find(is_same);
        dash.filter(|_| flags == FLAGS).ok_or(Stop::NotMine)
    }

    /// Whether this is the function that calls `self.normalize`.
    pub fn is_default_normalizer(&self, normalize: &Bound<'py, PyAny>) -> Found<bool> {
        let py = self.me.py();
        if !normalize.get_type().is(&self.parts.function)
            || !normalize
                .getattr(pyo3::intern!(py, "__code__"))?
                .is(&self.parts.normalizer)
        {
            return Ok(false);
        }
        let cells = normalize.getattr(pyo3::intern!(py, "__closure__"))?;
        let value = cells
            .get_item(0)?
            .getattr(pyo3::intern!(py, "cell_contents"))?;
        Ok(value.is(&self.me))
    }
}
