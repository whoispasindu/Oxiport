//! What Python calls.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::exceptions::PyValueError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyType};
use pyo3::{PyTraverseError, PyVisit};

use crate::job::{COMMON, Job, Library, Stemmer};
use crate::stemmers::LANGUAGES;
use crate::watch::{Snapshot, Tables};
use crate::words;

/// What Python hands over for one stemmer: its class, the names in its module and class, its tables and their copies.
type Record<'py> = (
    Bound<'py, PyType>,
    Bound<'py, PyDict>,
    Bound<'py, PyDict>,
    Py<PyList>,
    Py<PyList>,
);

/// Stems for the objects of the classes it was told about.
#[pyclass(frozen, module = "oxiport_snowballstemmer._core")]
pub struct Engine {
    library: OnceLock<Library>,
    is_paused: AtomicBool,
}

impl Engine {
    /// The work for one object, or `None` if the Python code has to do it.
    pub fn job<'a, 'py>(&'a self, object: &Bound<'py, PyAny>) -> PyResult<Option<Job<'a, 'py>>> {
        let py = object.py();
        if self.is_paused.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let Some(library) = self.library.get() else {
            return Ok(None);
        };
        let class = object.get_type();
        let Some(stemmer) = library.stemmers.iter().find(|entry| class.is(&entry.class)) else {
            return Ok(None);
        };
        let Ok(attributes) = object
            .getattr(intern!(py, "__dict__"))?
            .cast_into_exact::<PyDict>()
        else {
            return Ok(None);
        };
        let job = Job {
            library,
            stemmer,
            attributes,
        };
        Ok(job.is_untouched()?.then_some(job))
    }
}

#[pymethods]
impl Engine {
    #[new]
    fn new() -> Self {
        Self {
            library: OnceLock::new(),
            is_paused: AtomicBool::new(false),
        }
    }

    /// Takes the classes as they are now for the unchanged ones.
    fn watch(
        &self,
        py: Python<'_>,
        shared: [Bound<'_, PyDict>; 3],
        records: Vec<Record<'_>>,
    ) -> PyResult<()> {
        let mut stemmers = Vec::with_capacity(records.len());
        for (class, module, names, current, copies) in records {
            let path: String = class.getattr(intern!(py, "__module__"))?.extract()?;
            let language = LANGUAGES
                .iter()
                .find(|language| path.ends_with(&format!(".{}", language.module)))
                .ok_or_else(|| PyValueError::new_err(path.clone()))?;
            stemmers.push(Stemmer {
                class: class.unbind(),
                language,
                names: Snapshot::of_class(names)?,
                module: Snapshot::of_module(module)?,
                tables: Tables::new(current, copies),
                state: COMMON
                    .iter()
                    .chain(language.variables)
                    .map(|name| PyString::intern(py, name).unbind())
                    .collect(),
            });
        }
        let [base, entries, base_module] = shared;
        let library = Library {
            base: Snapshot::of_class(base)?,
            others: [
                Snapshot::of_class(entries)?,
                Snapshot::of_module(base_module)?,
            ],
            stemmers,
        };
        self.library.get_or_init(|| library);
        Ok(())
    }

    /// Leaves everything to Python from now on, or stops doing so.
    fn pause(&self, is_paused: bool) {
        self.is_paused.store(is_paused, Ordering::Relaxed);
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        let Some(library) = self.library.get() else {
            return Ok(());
        };
        library.base.traverse(&visit)?;
        for snapshot in &library.others {
            snapshot.traverse(&visit)?;
        }
        library
            .stemmers
            .iter()
            .try_for_each(|stemmer| stemmer.traverse(&visit))
    }

    /// The stem of the word, or `NotImplemented`.
    fn stem_word<'py>(
        &self,
        object: &Bound<'py, PyAny>,
        word: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let stem = match self.job(object)? {
            Some(job) => words::one(&job, word)?,
            None => None,
        };
        Ok(stem.unwrap_or_else(|| word.py().NotImplemented().into_bound(word.py())))
    }

    /// The stems of the words of a list or tuple, or `NotImplemented`.
    fn stem_words<'py>(
        &self,
        object: &Bound<'py, PyAny>,
        words: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = words.py();
        let stems = match self.job(object)? {
            Some(job) => words::many(&job, words)?,
            None => None,
        };
        Ok(match stems {
            Some(stems) => stems.into_any(),
            None => py.NotImplemented().into_bound(py),
        })
    }
}
