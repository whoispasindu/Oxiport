//! The two entry points called by the original Python classes.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::rules::Encoder;
use crate::stop::{Stop, finish};
use crate::walker::{Output, Walker};

#[derive(Debug)]
struct Core {
    walker: Walker,
    encoder: Encoder,
}

/// Holds the original bindings in the interpreter that loaded the extension.
#[pyclass(module = "oxiport_pylatexenc._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        walker: &Bound<'_, PyAny>,
        specs: &Bound<'_, PyAny>,
        encoder: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self(Some(Core {
            walker: Walker::new(walker, specs, same)?,
            encoder: Encoder::new(encoder, same)?,
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.walker.guard.traverse(&visit)?;
            core.walker.classes.traverse(&visit)?;
            for spec in core.walker.specs.objects() {
                visit.call(spec)?;
            }
            core.encoder.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Parses a complete document from the given position.
    fn nodes<'py>(
        &self,
        walker: &Bound<'py, PyAny>,
        pos: &Bound<'py, PyAny>,
        parsing_state: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Output<'py>>> {
        finish(
            self.0
                .as_ref()
                .ok_or(Stop::NotMine)
                .and_then(|core| core.walker.nodes(walker, pos, parsing_state)),
        )
    }

    /// Encodes exact text with the encoder's compiled dictionary rules.
    fn encode<'py>(
        &self,
        encoder: &Bound<'py, PyAny>,
        s: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyString>>> {
        finish(
            self.0
                .as_ref()
                .ok_or(Stop::NotMine)
                .and_then(|core| crate::encode::run(&core.encoder, encoder, s)),
        )
    }
}
