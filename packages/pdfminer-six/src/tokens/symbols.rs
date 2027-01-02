//! Construct Python operands and use the original symbol tables.
use super::{Kind, Object, Word};
use crate::stop::{Found, Stop};
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyTuple};
use pyo3::{IntoPyObjectExt, prelude::*};

pub(super) struct Symbols<'py> {
    lit: Object<'py>,
    kwd: Object<'py>,
    pub(super) literal: Object<'py>,
    keyword: Object<'py>,
    tables: Bound<'py, PyTuple>,
}

impl<'py> Symbols<'py> {
    pub(super) fn new(t: &Bound<'py, PyTuple>) -> PyResult<Self> {
        Ok(Self {
            lit: t.get_item(0)?,
            kwd: t.get_item(1)?,
            literal: t.get_item(2)?,
            keyword: t.get_item(3)?,
            tables: t.clone(),
        })
    }

    pub(super) fn check(&self, raw: &Bound<'py, PyBytes>) -> Found<()> {
        let keys = self.tables.get_item(4)?;
        let keys = keys.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        let saved = self.tables.get_item(5)?;
        let saved = saved.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        if let Some(expected) = saved.get_item(raw)? {
            if !keys.get_item(raw)?.is_some_and(|value| value.is(&expected)) {
                return Err(Stop::NotMine);
            }
        } else if let Some(value) = keys.get_item(raw)?
            && (!value.get_type().is(&self.keyword)
                || !value
                    .getattr(pyo3::intern!(raw.py(), "name"))
                    .ok()
                    .and_then(|v| v.cast_into_exact::<PyBytes>().ok())
                    .is_some_and(|name| name.as_bytes() == raw.as_bytes()))
        {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    pub(super) fn value(&self, word: &Word<'_>, raw: &Bound<'py, PyBytes>) -> Found<Object<'py>> {
        let py = raw.py();
        Ok(match &word.kind {
            Kind::Integer(i) => i.into_bound_py_any(py)?,
            Kind::Float(f) => PyFloat::new(py, *f).into_any(),
            Kind::Boolean(b) => PyBool::new(py, *b).to_owned().into_any(),
            Kind::String(_) => raw.clone().into_any(),
            Kind::Hex(bytes) => PyBytes::new(py, bytes).into_any(),
            Kind::Literal => {
                let name = std::str::from_utf8(&word.raw).map_err(|_| Stop::NotMine)?;
                let obj = self.lit.call1((name,))?;
                if !obj.get_type().is(&self.literal) {
                    return Err(Stop::NotMine);
                }
                obj
            }
            Kind::Keyword => {
                let obj = self.kwd.call1((raw,))?;
                if !obj.get_type().is(&self.keyword) {
                    return Err(Stop::NotMine);
                }
                obj
            }
            _ => return Err(Stop::NotMine),
        })
    }
}
