//! Reads the stock argument parsers attached to context specifications.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyList, PyString, PyTuple};

use crate::stop::{Found, Stop, Watch};
use crate::values;

const STANDARD_FIELDS: &[&str] = &[
    "argspec",
    "optional_arg_no_space",
    "args_math_mode",
    "_like_pylatexenc1x_ignore_leading_star",
];
const VERBATIM_FIELDS: &[&str] = &[
    "argspec",
    "optional_arg_no_space",
    "args_math_mode",
    "_like_pylatexenc1x_ignore_leading_star",
    "verbatim_arg_type",
];

#[derive(Debug)]
pub struct Standard {
    pub spelling: Py<PyString>,
    pub kinds: Box<[u8]>,
    pub no_space: bool,
    pub modes: Vec<Option<bool>>,
}

#[derive(Clone, Debug)]
pub enum Arguments {
    Standard(Arc<Standard>),
    VerbMacro,
    VerbEnvironment,
    None,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub args: Arguments,
    pub math: bool,
}

#[derive(Debug)]
pub struct Specs {
    pub context: Py<PyAny>,
    pub macro_spec: Py<PyAny>,
    pub env_spec: Py<PyAny>,
    pub special_spec: Py<PyAny>,
    pub standard: Py<PyAny>,
    pub verbatim: Py<PyAny>,
}

impl Specs {
    pub fn new(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        Ok(Self {
            context: module
                .getattr(pyo3::intern!(py, "LatexContextDb"))?
                .unbind(),
            macro_spec: module.getattr(pyo3::intern!(py, "MacroSpec"))?.unbind(),
            env_spec: module
                .getattr(pyo3::intern!(py, "EnvironmentSpec"))?
                .unbind(),
            special_spec: module.getattr(pyo3::intern!(py, "SpecialsSpec"))?.unbind(),
            standard: module
                .getattr(pyo3::intern!(py, "MacroStandardArgsParser"))?
                .unbind(),
            verbatim: module
                .getattr(pyo3::intern!(py, "VerbatimArgsParser"))?
                .unbind(),
        })
    }

    pub fn objects(&self) -> [&Py<PyAny>; 6] {
        [
            &self.context,
            &self.macro_spec,
            &self.env_spec,
            &self.special_spec,
            &self.standard,
            &self.verbatim,
        ]
    }

    pub fn named(&self, obj: &Bound<'_, PyAny>, env: bool) -> Found<Spec> {
        let py = obj.py();
        let class = if env {
            &self.env_spec
        } else {
            &self.macro_spec
        };
        if obj.is_none() {
            let defaults = class
                .bind(py)
                .getattr(pyo3::intern!(py, "__init__"))?
                .getattr(pyo3::intern!(py, "__defaults__"))?;
            let defaults = defaults
                .cast_exact::<PyTuple>()
                .map_err(|_| Stop::NotMine)?;
            let parser = defaults.get_item(0).map_err(|_| Stop::NotMine)?;
            return Ok(Spec {
                args: self.parser(&parser)?,
                math: false,
            });
        }
        if !obj.get_type().is(class) {
            return Err(Stop::NotMine);
        }
        let name = if env {
            values::named(obj, &["environmentname", "args_parser", "is_math_mode"])?;
            obj.getattr(pyo3::intern!(py, "environmentname"))?
        } else {
            values::named(obj, &["macroname", "args_parser"])?;
            obj.getattr(pyo3::intern!(py, "macroname"))?
        };
        values::text(&name)?;
        let math = env && values::flag(&obj.getattr(pyo3::intern!(py, "is_math_mode"))?)?;
        let args = self.parser(&obj.getattr(pyo3::intern!(py, "args_parser"))?)?;
        Ok(Spec { args, math })
    }

    pub fn parser(&self, obj: &Bound<'_, PyAny>) -> Found<Arguments> {
        let class = obj.get_type();
        if class.is(&self.standard) {
            values::named(obj, STANDARD_FIELDS)?;
            return Ok(Arguments::Standard(Arc::new(Standard::read(obj)?)));
        }
        if !class.is(&self.verbatim) {
            return Err(Stop::NotMine);
        }
        values::named(obj, VERBATIM_FIELDS)?;
        Standard::read(obj)?;
        let kind = obj.getattr(pyo3::intern!(obj.py(), "verbatim_arg_type"))?;
        match values::text(&kind)?.as_ref() {
            "verb-macro" => Ok(Arguments::VerbMacro),
            "verbatim-environment" => Ok(Arguments::VerbEnvironment),
            _ => Err(Stop::NotMine),
        }
    }
}

impl Standard {
    fn read(obj: &Bound<'_, PyAny>) -> Found<Self> {
        let py = obj.py();
        let argspec = obj.getattr(pyo3::intern!(py, "argspec"))?;
        let spelling = argspec
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        let text = values::text(&argspec)?;
        let mut watch = Watch::default();
        for kind in text.bytes() {
            watch.step()?;
            if !matches!(kind, b'[' | b'{' | b'*') {
                return Err(Stop::NotMine);
            }
        }
        let no_space = values::flag(&obj.getattr(pyo3::intern!(py, "optional_arg_no_space"))?)?;
        if values::flag(&obj.getattr(pyo3::intern!(py, "_like_pylatexenc1x_ignore_leading_star"))?)?
        {
            return Err(Stop::NotMine);
        }
        let modes = obj.getattr(pyo3::intern!(py, "args_math_mode"))?;
        let modes = Self::modes(&modes, text.len())?;
        Ok(Self {
            spelling: spelling.clone().unbind(),
            kinds: text.as_bytes().into(),
            no_space,
            modes,
        })
    }

    fn modes(obj: &Bound<'_, PyAny>, size: usize) -> Found<Vec<Option<bool>>> {
        if obj.is_none() {
            return Ok(Vec::new());
        }
        let list = obj.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        if list.len() != size {
            return Err(Stop::NotMine);
        }
        let mut modes = Vec::with_capacity(size);
        let mut watch = Watch::default();
        for mode in list {
            watch.step()?;
            modes.push(if mode.is_none() {
                None
            } else {
                Some(values::flag(&mode)?)
            });
        }
        Ok(modes)
    }
}
