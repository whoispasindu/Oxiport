//! Validates the encoder's compiled Python bindings.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFunction, PyList, PyString, PyTuple};

use crate::guard::Guard;
use crate::stop::{Found, Stop, Watch};
use crate::values;

const PROTECTION: &[(&str, Protection)] = &[
    ("_apply_protection_none", Protection::None),
    ("_apply_protection_braces", Protection::Braces),
    ("_apply_protection_braces_almost_all", Protection::AlmostAll),
    ("_apply_protection_braces_all", Protection::All),
    (
        "_apply_protection_braces_after_macro",
        Protection::AfterMacro,
    ),
];

const UNKNOWN: &[&str] = &[
    "_do_unknown_char_keep",
    "_do_unknown_char_replace",
    "_do_unknown_char_ignore",
    "_do_unknown_char_fail",
    "_do_unknown_char_unihex",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protection {
    None,
    Braces,
    AlmostAll,
    All,
    AfterMacro,
}

#[derive(Debug)]
pub struct Rules {
    pub dicts: Vec<Py<PyDict>>,
    pub skip: bool,
    pub protection: Protection,
}

#[derive(Debug)]
pub struct Encoder {
    pub guard: Guard,
    pub normalize: Py<PyAny>,
    class: Py<PyAny>,
    rule: Py<PyAny>,
    partial: Py<PyAny>,
    method: Py<PyAny>,
    proxy: Py<PyAny>,
    referents: Py<PyAny>,
    skip_lambda: Py<PyAny>,
    warn_lambda: Py<PyAny>,
}

impl Encoder {
    pub fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let class = module.getattr(pyo3::intern!(py, "UnicodeToLatexEncoder"))?;
        let unicodedata = module.getattr(pyo3::intern!(py, "unicodedata"))?;
        let normalize = unicodedata
            .getattr(pyo3::intern!(py, "normalize"))?
            .unbind();
        let types = py.import("types")?;
        let partial = module
            .getattr(pyo3::intern!(py, "functools"))?
            .getattr(pyo3::intern!(py, "partial"))?
            .unbind();
        let method = types.getattr(pyo3::intern!(py, "MethodType"))?.unbind();
        let proxy = types
            .getattr(pyo3::intern!(py, "MappingProxyType"))?
            .unbind();
        let referents = py
            .import("gc")?
            .getattr(pyo3::intern!(py, "get_referents"))?
            .unbind();
        let rule = module
            .getattr(pyo3::intern!(py, "UnicodeToLatexConversionRule"))?
            .unbind();
        let skip_lambda = lambda_code(&class, &types, 2)?.unbind();
        let warn_lambda = lambda_code(&class, &types, 1)?.unbind();
        let mut names = vec![
            "__init__",
            "unicode_to_latex",
            "_check_do_skip_ascii",
            "_apply_rule_dict",
            "_apply_replacement",
            "_do_warn_unknown_char",
        ];
        names.extend(PROTECTION.iter().map(|&(name, _)| name));
        names.extend(UNKNOWN);
        let guard = Guard::new(
            same,
            &[
                (
                    module.clone(),
                    &[
                        "UnicodeToLatexEncoder",
                        "UnicodeToLatexConversionRule",
                        "unicodedata",
                        "unicode",
                    ],
                ),
                (class.clone(), &names),
                (unicodedata, &["normalize"]),
                (rule.bind(py).clone(), &["__init__"]),
            ],
        )?;
        Ok(Self {
            guard,
            normalize,
            class: class.unbind(),
            rule,
            partial,
            method,
            proxy,
            referents,
            skip_lambda,
            warn_lambda,
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(visit)?;
        for value in [
            &self.normalize,
            &self.class,
            &self.rule,
            &self.partial,
            &self.method,
            &self.proxy,
            &self.referents,
            &self.skip_lambda,
            &self.warn_lambda,
        ] {
            visit.call(value)?;
        }
        Ok(())
    }

    pub fn rules(&self, obj: &Bound<'_, PyAny>) -> Found<Rules> {
        let py = obj.py();
        if !obj.get_type().is(&self.class) {
            return Err(Stop::NotMine);
        }
        self.guard.check(py)?;
        let own = values::attrs(obj)?;
        let mut watch = Watch::default();
        for key in own.keys() {
            watch.step()?;
            values::text(&key)?;
        }
        if !values::get(&own, pyo3::intern!(py, "latex_string_class"))?
            .is(py.get_type::<PyString>())
        {
            return Err(Stop::NotMine);
        }
        let skip = values::get(&own, pyo3::intern!(py, "_maybe_skip_ascii"))?;
        let skip = if self.bound(obj, &skip, "_check_do_skip_ascii")? {
            true
        } else if lambda_is(&skip, &self.skip_lambda)? {
            false
        } else {
            return Err(Stop::NotMine);
        };
        self.unknown(obj, &own)?;
        let protect = values::get(&own, pyo3::intern!(py, "_apply_protection"))?;
        let protection = self.protection(obj, &protect)?;
        let compiled = values::get(&own, pyo3::intern!(py, "_compiled_rules"))?;
        let compiled = compiled.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        let mut dicts = Vec::with_capacity(compiled.len());
        for partial in compiled {
            watch.step()?;
            dicts.push(self.rule_dict(obj, &partial)?.unbind());
        }
        Ok(Rules {
            dicts,
            skip,
            protection,
        })
    }

    fn unknown(&self, obj: &Bound<'_, PyAny>, own: &Bound<'_, PyDict>) -> Found<()> {
        let py = obj.py();
        let handler = values::get(own, pyo3::intern!(py, "_do_unknown_char"))?;
        let mut found = false;
        for name in UNKNOWN {
            if self.bound(obj, &handler, name)? {
                found = true;
                break;
            }
        }
        if !found {
            return Err(Stop::NotMine);
        }
        if let Some(warn) = own.get_item(pyo3::intern!(py, "_do_warn_unknown_char"))?
            && !self.bound(obj, &warn, "_do_warn_unknown_char")?
            && !lambda_is(&warn, &self.warn_lambda)?
        {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    fn protection(&self, obj: &Bound<'_, PyAny>, function: &Bound<'_, PyAny>) -> Found<Protection> {
        for &(name, kind) in PROTECTION {
            if self.bound(obj, function, name)? {
                return Ok(kind);
            }
        }
        Err(Stop::NotMine)
    }

    fn bound(&self, obj: &Bound<'_, PyAny>, method: &Bound<'_, PyAny>, name: &str) -> Found<bool> {
        let py = obj.py();
        Ok(method.get_type().is(&self.method)
            && method.getattr(pyo3::intern!(py, "__self__"))?.is(obj)
            && method
                .getattr(pyo3::intern!(py, "__func__"))?
                .is(&self.class.bind(py).getattr(PyString::intern(py, name))?))
    }

    fn rule_dict<'py>(
        &self,
        obj: &Bound<'py, PyAny>,
        partial: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyDict>> {
        let py = obj.py();
        if !partial.get_type().is(&self.partial)
            || !self.bound(
                obj,
                &partial.getattr(pyo3::intern!(py, "func"))?,
                "_apply_rule_dict",
            )?
        {
            return Err(Stop::NotMine);
        }
        let keywords = values::dict(&partial.getattr(pyo3::intern!(py, "keywords"))?)?;
        let args = partial.getattr(pyo3::intern!(py, "args"))?;
        let args = args.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
        if !keywords.is_empty() || args.len() != 2 {
            return Err(Stop::NotMine);
        }
        let rule = args.get_item(1)?;
        if !rule.get_type().is(&self.rule) {
            return Err(Stop::NotMine);
        }
        values::named(
            &rule,
            &["rule_type", "rule", "replacement_latex_protection"],
        )?;
        if !rule
            .getattr(pyo3::intern!(py, "replacement_latex_protection"))?
            .is_none()
        {
            return Err(Stop::NotMine);
        }
        let mapping = args.get_item(0)?;
        if mapping.get_type().is(&self.proxy) {
            let underlying = self.referents.bind(py).call1((mapping,))?;
            let underlying = underlying
                .cast_exact::<PyList>()
                .map_err(|_| Stop::NotMine)?;
            if underlying.len() != 1 {
                return Err(Stop::NotMine);
            }
            values::dict(&underlying.get_item(0)?)
        } else {
            values::dict(&mapping)
        }
    }
}

fn lambda_is(value: &Bound<'_, PyAny>, code: &Py<PyAny>) -> PyResult<bool> {
    Ok(value.cast_exact::<PyFunction>().is_ok()
        && value
            .getattr(pyo3::intern!(value.py(), "__code__"))?
            .is(code))
}

fn lambda_code<'py>(
    class: &Bound<'py, PyAny>,
    types: &Bound<'py, PyModule>,
    arity: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let py = class.py();
    let code = types.getattr(pyo3::intern!(py, "CodeType"))?;
    let constants = class
        .getattr(pyo3::intern!(py, "__init__"))?
        .getattr(pyo3::intern!(py, "__code__"))?
        .getattr(pyo3::intern!(py, "co_consts"))?;
    for item in constants.cast::<PyTuple>()? {
        if item.get_type().is(&code)
            && item.getattr(pyo3::intern!(py, "co_name"))?.eq("<lambda>")?
            && item
                .getattr(pyo3::intern!(py, "co_argcount"))?
                .extract::<usize>()?
                == arity
        {
            return Ok(item);
        }
    }
    Err(pyo3::exceptions::PyRuntimeError::new_err(
        "missing encoder lambda",
    ))
}
