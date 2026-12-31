//! Original class and function bindings used by the fast paths.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyString, PyType};

/// The stock strategies supported by one or both paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Null,
    Boolean,
    Number,
    String,
    List,
    Object,
    Tuple,
    Typeless,
}

impl Kind {
    /// Strategies in the order used by the class table.
    pub const ALL: [Self; 8] = [
        Self::Null,
        Self::Boolean,
        Self::Number,
        Self::String,
        Self::List,
        Self::Object,
        Self::Tuple,
        Self::Typeless,
    ];

    /// Selects the entry for this strategy.
    pub fn select<T>(self, table: &[T; 8]) -> &T {
        let [null, boolean, number, string, list, object, tuple, typeless] = table;
        match self {
            Self::Null => null,
            Self::Boolean => boolean,
            Self::Number => number,
            Self::String => string,
            Self::List => list,
            Self::Object => object,
            Self::Tuple => tuple,
            Self::Typeless => typeless,
        }
    }
}

/// Bindings shared by the two paths.
#[derive(Debug)]
pub struct Names {
    pub node: Py<PyType>,
    pub basic: Py<PyAny>,
    pub class_names: Vec<Py<PyAny>>,
    pub default_dict: Py<PyType>,
    pub allocate: Py<PyAny>,
    pub sorted: Py<PyAny>,
    classes: [Py<PyType>; 8],
}

impl Names {
    pub fn new(
        node: &Bound<'_, PyAny>,
        template: &Bound<'_, PyAny>,
        strategies: &Bound<'_, PyAny>,
        objects: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = node.py();
        let builtins = py.import(pyo3::intern!(py, "builtins"))?;
        Ok(Self {
            node: node
                .getattr(pyo3::intern!(py, "SchemaNode"))?
                .cast_into::<PyType>()?
                .unbind(),
            basic: node
                .getattr(pyo3::intern!(py, "BASIC_SCHEMA_STRATEGIES"))?
                .unbind(),
            class_names: template
                .getattr(pyo3::intern!(py, "__dict__"))?
                .try_iter()?
                .map(|key| key.map(Bound::unbind))
                .collect::<PyResult<_>>()?,
            default_dict: objects
                .getattr(pyo3::intern!(py, "defaultdict"))?
                .cast_into::<PyType>()?
                .unbind(),
            allocate: builtins
                .getattr(pyo3::intern!(py, "object"))?
                .getattr(pyo3::intern!(py, "__new__"))?
                .unbind(),
            sorted: builtins.getattr(pyo3::intern!(py, "sorted"))?.unbind(),
            classes: classes(strategies)?,
        })
    }

    pub fn class<'py>(&self, py: Python<'py>, kind: Kind) -> &Bound<'py, PyType> {
        kind.select(&self.classes).bind(py)
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.node)?;
        visit.call(&self.basic)?;
        visit.call(&self.default_dict)?;
        visit.call(&self.allocate)?;
        visit.call(&self.sorted)?;
        for name in &self.class_names {
            visit.call(name)?;
        }
        for class in &self.classes {
            visit.call(class)?;
        }
        Ok(())
    }
}

fn classes(strategies: &Bound<'_, PyAny>) -> PyResult<[Py<PyType>; 8]> {
    let py = strategies.py();
    let class = |name: &Bound<'_, PyString>| -> PyResult<_> {
        Ok(strategies.getattr(name)?.cast_into::<PyType>()?.unbind())
    };
    Ok([
        class(pyo3::intern!(py, "Null"))?,
        class(pyo3::intern!(py, "Boolean"))?,
        class(pyo3::intern!(py, "Number"))?,
        class(pyo3::intern!(py, "String"))?,
        class(pyo3::intern!(py, "List"))?,
        class(pyo3::intern!(py, "Object"))?,
        class(pyo3::intern!(py, "Tuple"))?,
        class(pyo3::intern!(py, "Typeless"))?,
    ])
}
