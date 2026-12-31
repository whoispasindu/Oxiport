//! Classes, enum members and field names saved at import time.

use std::collections::HashMap;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop::NotMine};
use crate::tree::Kind;

#[derive(Debug)]
pub struct Class {
    pub cls: Py<PyAny>,
    pub fields: Vec<Py<PyString>>,
}

#[derive(Debug)]
pub struct Names {
    pub source: Py<PyAny>,
    pub token: Py<PyAny>,
    pub location: Py<PyAny>,
    pub allocate: Py<PyAny>,
    pub set: Py<PyAny>,
    pub tokens: HashMap<String, Py<PyAny>>,
    pub operations: HashMap<String, Py<PyAny>>,
    classes: Vec<Class>,
    kinds: HashMap<usize, Kind>,
    constants: Vec<Py<PyAny>>,
}

fn members(cls: Bound<'_, PyAny>) -> PyResult<HashMap<String, Py<PyAny>>> {
    let mut values = HashMap::new();
    for item in cls.try_iter()? {
        let item = item?;
        let key = item
            .getattr(pyo3::intern!(cls.py(), "value"))?
            .extract::<String>()?;
        values.insert(key, item.unbind());
    }
    Ok(values)
}

impl Names {
    pub fn new(ast: &Bound<'_, PyAny>, parser: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = ast.py();
        let object = py
            .import("builtins")?
            .getattr(pyo3::intern!(py, "object"))?;
        let mut names = Self {
            source: parser.getattr(pyo3::intern!(py, "Source"))?.unbind(),
            token: ast.getattr(pyo3::intern!(py, "Token"))?.unbind(),
            location: ast.getattr(pyo3::intern!(py, "Location"))?.unbind(),
            allocate: object.getattr(pyo3::intern!(py, "__new__"))?.unbind(),
            set: object.getattr(pyo3::intern!(py, "__setattr__"))?.unbind(),
            tokens: members(parser.getattr(pyo3::intern!(py, "TokenKind"))?)?,
            operations: members(ast.getattr(pyo3::intern!(py, "OperationType"))?)?,
            classes: Vec::with_capacity(Kind::ALL.len()),
            kinds: HashMap::new(),
            constants: Vec::new(),
        };
        for &kind in Kind::ALL {
            let cls = ast.getattr(PyString::intern(py, kind.class()))?;
            names.kinds.insert(cls.as_ptr() as usize, kind);
            let fields = kind
                .fields()
                .iter()
                .map(|s| PyString::intern(py, s).unbind())
                .collect();
            names.classes.push(Class {
                cls: cls.unbind(),
                fields,
            });
        }
        for kind in [
            Kind::ListValue,
            Kind::ObjectField,
            Kind::ObjectValue,
            Kind::Directive,
            Kind::Argument,
        ] {
            let cls = ast.getattr(PyString::intern(py, &format!("Const{}", kind.class())))?;
            names.kinds.insert(cls.as_ptr() as usize, kind);
            names.constants.push(cls.unbind());
        }
        Ok(names)
    }

    pub fn class(&self, kind: Kind) -> Found<&Class> {
        self.classes.get(kind as usize).ok_or(NotMine)
    }

    pub fn kind(&self, obj: &Bound<'_, PyAny>) -> Found<Kind> {
        self.kinds
            .get(&(obj.get_type().as_ptr() as usize))
            .copied()
            .ok_or(NotMine)
    }

    pub fn body<'py>(&self, source: &Bound<'py, PyAny>) -> Found<Bound<'py, PyString>> {
        let body = if source.get_type().is(&self.source) {
            source
                .getattr(pyo3::intern!(source.py(), "body"))
                .map_err(|_| NotMine)?
        } else {
            source.clone()
        };
        body.cast_into_exact::<PyString>().map_err(|_| NotMine)
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for obj in [
            &self.source,
            &self.token,
            &self.location,
            &self.allocate,
            &self.set,
        ]
        .into_iter()
        .chain(self.tokens.values())
        .chain(self.operations.values())
        .chain(&self.constants)
        {
            visit.call(obj)?;
        }
        for class in &self.classes {
            visit.call(&class.cls)?;
            for field in &class.fields {
                visit.call(field)?;
            }
        }
        Ok(())
    }
}
