//! The entry points called by the original Python methods.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyList, PyString, PyTuple};

use crate::guard::Guard;
use crate::objects::{Classes, exact_list};
use crate::parser;
use crate::read::{Codec, Input, Iterators, Source, long};
use crate::stop::{Found, Stop, finish};
use crate::views;

#[derive(Debug)]
struct Core {
    guard: Guard,
    classes: Classes,
    streams: Iterators,
}

/// The fast paths and their original Python bindings.
#[pyclass(module = "oxiport_unidiff._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        module: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
        streams: &Bound<'_, PyTuple>,
        files: &Bound<'_, PyTuple>,
    ) -> PyResult<Self> {
        Ok(Self(Some(Core {
            guard: Guard::new(module, same)?,
            classes: Classes::new(module)?,
            streams: Iterators::new(streams, files)?,
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guard.traverse(&visit)?;
            core.classes.traverse(&visit)?;
            core.streams.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Parses exact text, or bytes that use a built-in encoding.
    fn parse_text(
        &self,
        me: &Bound<'_, PyAny>,
        text: &Bound<'_, PyAny>,
        encoding: &Bound<'_, PyAny>,
        metadata: &Bound<'_, PyAny>,
    ) -> PyResult<Option<bool>> {
        finish(
            self.core()
                .and_then(|core| core.text(me, text, encoding, metadata)),
        )
    }

    /// Parses a stock stream, returning the consumed prefix when Python must retry.
    fn parse_lines<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        diff: &Bound<'py, PyAny>,
        encoding: &Bound<'py, PyAny>,
        metadata: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(
            self.core()
                .and_then(|core| core.lines(me, diff, encoding, metadata)),
        )
    }

    /// Counts one kind of line from a hunk, file, or patch.
    fn count(&self, me: &Bound<'_, PyAny>, added: bool) -> PyResult<Option<i64>> {
        finish(self.core().and_then(|core| {
            core.guard
                .count(me.py(), !me.get_type().is(&core.classes.hunk))?;
            views::count(&core.classes, me, added)
        }))
    }

    /// Renders the source or target lines of a hunk.
    fn side<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        target: bool,
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        finish(self.core().and_then(|core| {
            core.guard.side(me.py())?;
            views::side(&core.classes, me, target)
        }))
    }

    /// Compares the hunk's actual line counts with its header.
    fn valid(&self, me: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.core().and_then(|core| {
            core.guard.views(me.py())?;
            views::valid(&core.classes, me)
        }))
    }

    /// Renders a hunk, file, or patch as text.
    fn render<'py>(&self, me: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyString>>> {
        finish(self.core().and_then(|core| {
            core.guard.views(me.py())?;
            views::render(&core.classes, me)
        }))
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl Core {
    fn start<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        metadata: &Bound<'py, PyAny>,
    ) -> Found<(Bound<'py, PyList>, bool)> {
        let list = exact_list(me, &self.classes.patch)?;
        let metadata = metadata
            .cast_exact::<PyBool>()
            .map_err(|_| Stop::NotMine)?
            .is_true();
        self.guard.parse(me.py())?;
        if !me.getattr(pyo3::intern!(me.py(), "__dict__"))?.is_empty()? {
            return Err(Stop::NotMine);
        }
        Ok((list, metadata))
    }

    fn text(
        &self,
        me: &Bound<'_, PyAny>,
        text: &Bound<'_, PyAny>,
        encoding: &Bound<'_, PyAny>,
        metadata: &Bound<'_, PyAny>,
    ) -> Found<bool> {
        let py = me.py();
        let text = if let Ok(text) = text.cast_exact::<PyString>() {
            text.to_cow().map_err(|_| Stop::NotMine)?
        } else {
            let bytes = text
                .cast_exact::<PyBytes>()
                .map_err(|_| Stop::NotMine)?
                .as_bytes();
            let codec = Codec::read(encoding, true)?;
            long(py, bytes.len(), || codec.decode(bytes))?
        };
        let (patch, metadata) = self.start(me, metadata)?;
        let mut input = Input::new(Source::Text(&text), py);
        self.run(&patch, &mut input, metadata)?;
        Ok(true)
    }

    fn lines<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        diff: &Bound<'py, PyAny>,
        encoding: &Bound<'py, PyAny>,
        metadata: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyAny>> {
        let codec = Codec::read(encoding, false)?;
        let (patch, metadata) = self.start(me, metadata)?;
        let py = me.py();
        if matches!(codec, Codec::Text)
            && let Some(rest) = self.streams.rest(diff)?
        {
            self.run(&patch, &mut Input::new(Source::Text(&rest), py), metadata)?;
            diff.call_method1(pyo3::intern!(py, "seek"), (0, 2))?;
            return Ok(PyBool::new(py, true).to_owned().into_any());
        }
        let iterator = self.streams.open(diff)?;
        let mut input = Input::new(
            Source::Lines {
                iterator,
                taken: Vec::new(),
                codec,
            },
            py,
        );
        match self.run(&patch, &mut input, metadata) {
            Ok(()) => Ok(PyBool::new(py, true).to_owned().into_any()),
            Err(Stop::NotMine) => input
                .source
                .replay(py)?
                .map(Bound::into_any)
                .ok_or(Stop::NotMine),
            Err(error) => Err(error),
        }
    }

    fn run<'py>(
        &self,
        patch: &Bound<'py, PyList>,
        input: &mut Input<'_, 'py>,
        metadata: bool,
    ) -> Found<()> {
        let original = patch.len();
        let result = parser::run(&self.classes, patch, input, metadata);
        if matches!(result, Err(Stop::NotMine)) {
            patch.del_slice(original, patch.len())?;
        }
        result
    }
}
