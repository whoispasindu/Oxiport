//! Parsing-state changes and their original Python values.

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::specs::Specs;
use crate::stop::{Found, Stop};
use crate::tree::Math;
use crate::values;

pub const FIELDS: &[&str] = &["s", "latex_context", "in_math_mode", "math_mode_delimiter"];

#[derive(Clone, Copy, Debug)]
pub enum Delimiter<'a> {
    Input,
    None,
    Math(Math),
    Environment(&'a str),
}

#[derive(Clone, Copy, Debug)]
pub struct State<'a> {
    pub origin: usize,
    pub math: bool,
    pub delimiter: Delimiter<'a>,
    pub dollar: bool,
}

impl<'a> State<'a> {
    pub fn for_math(self, delimiter: Math) -> Self {
        Self {
            math: true,
            delimiter: Delimiter::Math(delimiter),
            dollar: delimiter == Math::Dollar,
            ..self
        }
    }

    pub fn for_environment(self, name: &'a str) -> Self {
        Self {
            math: true,
            delimiter: Delimiter::Environment(name),
            dollar: false,
            ..self
        }
    }

    pub fn with_mode(self, math: bool, input_nonempty: bool) -> Self {
        let clear = !math
            && match self.delimiter {
                Delimiter::Input => input_nonempty,
                Delimiter::None => false,
                _ => true,
            };
        if clear {
            Self {
                math,
                delimiter: Delimiter::None,
                dollar: false,
                ..self
            }
        } else {
            Self { math, ..self }
        }
    }
}

#[derive(Debug)]
pub struct Origin<'py> {
    pub object: Bound<'py, PyAny>,
    pub source: Bound<'py, PyAny>,
    pub context: Bound<'py, PyAny>,
    pub delimiter: Bound<'py, PyAny>,
    pub nonempty: bool,
    pub math: bool,
    pub dollar: bool,
}

impl<'py> Origin<'py> {
    pub fn read(obj: &Bound<'py, PyAny>, class: &Py<PyAny>, specs: &Specs) -> Found<Self> {
        if !obj.get_type().is(class) {
            return Err(Stop::NotMine);
        }
        let py = obj.py();
        values::named(
            obj,
            &[
                "s",
                "latex_context",
                "in_math_mode",
                "math_mode_delimiter",
                "_fields",
            ],
        )?;
        let fields = obj.getattr(pyo3::intern!(py, "_fields"))?;
        let fields = fields.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
        if fields.len() != FIELDS.len() {
            return Err(Stop::NotMine);
        }
        for (key, field) in fields.iter().zip(FIELDS) {
            if values::text(&key)? != *field {
                return Err(Stop::NotMine);
            }
        }
        let source = obj.getattr(pyo3::intern!(py, "s"))?;
        if !source.is_none() {
            values::text(&source)?;
        }
        let context = obj.getattr(pyo3::intern!(py, "latex_context"))?;
        if !context.get_type().is(&specs.context) {
            return Err(Stop::NotMine);
        }
        let math = values::flag(&obj.getattr(pyo3::intern!(py, "in_math_mode"))?)?;
        let delimiter = obj.getattr(pyo3::intern!(py, "math_mode_delimiter"))?;
        let (nonempty, dollar) = if delimiter.is_none() {
            (false, false)
        } else {
            let s = values::text(&delimiter)?;
            (!s.is_empty(), s == "$")
        };
        Ok(Self {
            object: obj.clone(),
            source,
            context,
            delimiter,
            nonempty,
            math,
            dollar,
        })
    }

    pub fn state<'a>(&self, origin: usize) -> State<'a> {
        State {
            origin,
            math: self.math,
            delimiter: Delimiter::Input,
            dollar: self.dollar,
        }
    }
}
