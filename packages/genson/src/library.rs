//! Entry points called by the Python hooks.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::apply;
use crate::fit;
use crate::guards::Guards;
use crate::names::Names;
use crate::schema;
use crate::settled;
use crate::shape::Shape;
use crate::stop::{Found, Stop, Watch, finish};
use crate::tree::Access;

#[derive(Debug)]
struct Core {
    names: Names,
    guards: Guards,
}

/// Fast paths bound to the original Python implementation.
#[pyclass(module = "oxiport_genson._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        same: &Bound<'_, PyAny>,
        node: &Bound<'_, PyAny>,
        template: &Bound<'_, PyAny>,
        strategies: &Bound<'_, PyAny>,
        array: &Bound<'_, PyAny>,
        base: &Bound<'_, PyAny>,
        objects: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let names = Names::new(node, template, strategies, objects)?;
        let guards = Guards::new(&names, same, node, strategies, array, base, objects)?;
        Ok(Self(Some(Core { names, guards })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.names.traverse(&visit)?;
            core.guards.add.traverse(&visit)?;
            core.guards.schema.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Merges an ordinary object into the existing Python tree.
    fn add_object(
        &self,
        node: &Bound<'_, PyAny>,
        obj: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish(self.core().and_then(|core| {
            core.guards.add.check(node.py())?;
            let mut access = Access::new(&core.names, Watch::default());
            if settled::check(&mut access, node, obj)? {
                return Ok(true);
            }
            let shape = Shape::read(obj, &mut access.watch)?;
            let plan = fit::check(&mut access, node, &shape)?;
            apply::run(&mut access, plan)?;
            Ok(true)
        }))
    }

    /// Serializes an ordinary tree without modifying it.
    fn to_schema<'py>(&self, node: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyDict>>> {
        finish(self.core().and_then(|core| {
            core.guards.schema.check(node.py())?;
            let mut access = Access::new(&core.names, Watch::default());
            schema::render(&mut access, node, 0)
        }))
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}
