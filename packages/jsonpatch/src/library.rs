//! Python-facing `Library` class connecting `_fast.py` to the Rust core.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::apply;
use crate::copy::{self, Memo};
use crate::diff::{self, Options};
use crate::guard::Guard;
use crate::operation::{self, PatchClasses};
use crate::stop::{Found, Stop, Watch, finish};

/// Holds watched references and exposes the fast paths to Python.
#[pyclass(frozen, module = "oxiport_jsonpatch._core")]
#[derive(Debug)]
pub struct Library {
    guard: Guard,
    classes: PatchClasses,
    dumps: Py<PyAny>,
    py_multidict: Py<PyAny>,
}

impl Library {
    fn check_found(&self, me: &Bound<'_, PyAny>) -> Found<bool> {
        self.guard.check_create(me.py())?;
        operation::check(me, &self.classes)?;
        Ok(true)
    }

    fn diff_found<'py>(
        &self,
        src: &Bound<'py, PyAny>,
        dst: &Bound<'py, PyAny>,
        dumps: &Bound<'py, PyAny>,
        pointer_cls: &Bound<'py, PyAny>,
        options: Options,
    ) -> Found<Bound<'py, PyList>> {
        self.guard.check_diff(src.py())?;
        if !dumps.is(&self.dumps) || !pointer_cls.is(&self.classes.pointer) {
            return Err(Stop::NotMine);
        }
        diff::run(src, dst, options)
    }

    fn deepcopy_found<'py>(&self, value: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
        self.guard.check_copy(value.py())?;
        copy::copy(value, &mut Memo::default(), &mut Watch::default())
    }

    fn apply_found<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        doc: Bound<'py, PyAny>,
    ) -> Found<(Bound<'py, PyAny>, usize)> {
        self.guard.check_apply(me.py())?;
        apply::run(me, doc, &self.classes)
    }

    fn keeps_loader_found(&self, py: Python<'_>) -> Found<bool> {
        self.guard.check_loader(py)?;
        Ok(true)
    }

    fn multidict_found<'py>(&self, pairs: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
        let list = pairs.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        let dict = PyDict::new(pairs.py());
        let mut watch = Watch::default();
        for item in list.iter() {
            watch.step()?;
            let pair = item.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
            if pair.len() != 2 {
                return Err(Stop::NotMine);
            }
            let key = pair.get_item(0)?;
            if !key.is_exact_instance_of::<PyString>() {
                return Err(Stop::NotMine);
            }
            dict.set_item(key, pair.get_item(1)?)?;
        }
        if dict.len() < list.len() {
            return Err(Stop::NotMine);
        }
        Ok(dict.into_any())
    }
}

#[pymethods]
impl Library {
    #[new]
    fn new(module: &Bound<'_, PyAny>, is_same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let dumps = module.get_item("json")?.getattr("dumps")?.unbind();
        let py_multidict = module.get_item("multidict")?.unbind();
        Ok(Self {
            guard: Guard::new(module, is_same)?,
            classes: PatchClasses::new(module)?,
            dumps,
            py_multidict,
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.guard.traverse(&visit)?;
        self.classes.traverse(&visit)?;
        visit.call(&self.dumps)?;
        visit.call(&self.py_multidict)
    }

    /// Validates `me.patch`, returning `True` if plain and valid or `None` otherwise.
    #[pyo3(name = "check")]
    fn py_check(&self, me: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.check_found(me))
    }

    /// Computes a diff list of operation dicts, or `None` when Python must handle it.
    #[pyo3(name = "diff")]
    fn py_diff<'py>(
        &self,
        src: &Bound<'py, PyAny>,
        dst: &Bound<'py, PyAny>,
        dumps: &Bound<'py, PyAny>,
        pointer_cls: &Bound<'py, PyAny>,
        options: (bool, bool, bool),
    ) -> PyResult<Option<Bound<'py, PyList>>> {
        let (optimization, tests, append) = options;
        let options = Options {
            optimization,
            tests,
            append,
        };
        finish(self.diff_found(src, dst, dumps, pointer_cls, options))
    }

    /// Deep-copies a plain JSON value, or returns `None` for other types.
    #[pyo3(name = "deepcopy")]
    fn py_deepcopy<'py>(&self, value: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(self.deepcopy_found(value))
    }

    /// Applies operations of `me` to `doc`, returning `(doc, done)` or `None`.
    #[pyo3(name = "apply")]
    fn py_apply<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        doc: Bound<'py, PyAny>,
    ) -> PyResult<Option<(Bound<'py, PyAny>, usize)>> {
        finish(self.apply_found(me, doc))
    }

    /// Returns `True` if the JSON loader and `multidict` are unchanged, else `None`.
    #[pyo3(name = "keeps_loader")]
    fn py_keeps_loader(&self, py: Python<'_>) -> PyResult<Option<bool>> {
        finish(self.keeps_loader_found(py))
    }

    /// Fast `object_pairs_hook` for `json.loads`, delegating duplicate keys to Python.
    #[pyo3(name = "multidict")]
    fn py_multidict<'py>(&self, pairs: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        match finish(self.multidict_found(pairs))? {
            Some(dict) => Ok(dict),
            None => self.py_multidict.bind(pairs.py()).call1((pairs,)),
        }
    }
}
