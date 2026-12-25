//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

/// The names that matter for comparing files in `pathspec`, `util`, `pattern`, `simple.pathspec` and
/// `simple.gitignore`.
const WANTED: [&[&str]; 5] = [
    &["normalize_file"],
    &["NORMALIZE_PATH_SEPS", "os", "posixpath"],
    &["RegexMatchResult"],
    &["check_match_file"],
    &["_DIR_MARK"],
];
/// The names that matter for reading lines in `base` and `spec`.
const WANTED_TO_READ: [&[&str]; 2] = [&["_RangeError", "re"], &["_DIR_MARK_CG", "_DIR_MARK_OPT"]];
/// The methods of the classes `GitIgnoreSpecPattern`, `GitWildMatchPattern` and `GitIgnoreBasicPattern`.
const READING: [&[&str]; 3] = [&SPEC, &SPEC, &BASIC];
const SPEC: [&str; 3] = [
    "_translate_segment_glob",
    "_GitIgnoreSpecPattern__normalize_segments",
    "_GitIgnoreSpecPattern__translate_segments",
];
const BASIC: [&str; 3] = [
    "_translate_segment_glob",
    "_GitIgnoreBasicPattern__normalize_segments",
    "_GitIgnoreBasicPattern__translate_segments",
];

/// The names of a module, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyDict>,
    saved: Py<PyDict>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    fn new(live: &Bound<'_, PyDict>, wanted: &[&str]) -> PyResult<Self> {
        let py = live.py();
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                Ok((
                    name.clone().unbind(),
                    live.as_any().get_item(name)?.unbind(),
                ))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.copy()?.unbind(),
            count: AtomicUsize::new(live.len()),
            wanted,
        })
    }

    fn is_unchanged(&self, is_same: &Bound<'_, PyAny>) -> PyResult<bool> {
        let live = self.live.bind(is_same.py());
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is_some_and(|now| now.is(value)) {
                return Ok(false);
            }
        }
        if live.len() == self.count.load(Ordering::Relaxed) {
            return Ok(true);
        }
        let is_same = is_same.call1((live, &self.saved))?.is_truthy()?;
        if is_same {
            self.count.store(live.len(), Ordering::Relaxed);
        }
        Ok(is_same)
    }
}

/// A class, and what its attributes were when the library was loaded.
#[derive(Debug)]
pub struct Class {
    pub class: Py<PyAny>,
    attributes: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Class {
    fn new(class: &Bound<'_, PyAny>, names: &[&str]) -> PyResult<Self> {
        let attributes = names
            .iter()
            .map(|name| {
                let name = PyString::intern(class.py(), name);
                Ok((name.clone().unbind(), class.getattr(name)?.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            class: class.clone().unbind(),
            attributes,
        })
    }

    fn is_unchanged(&self, py: Python<'_>) -> bool {
        let class = self.class.bind(py);
        self.attributes
            .iter()
            .all(|(name, value)| class.getattr(name).is_ok_and(|now| is_equal(&now, value)))
    }
}

/// Whether an attribute is as it was. Methods of a class are new objects each time.
fn is_equal(now: &Bound<'_, PyAny>, saved: &Py<PyAny>) -> bool {
    let saved = saved.bind(now.py());
    now.is(saved) || (now.get_type().is(saved.get_type()) && now.eq(saved).unwrap_or(false))
}

/// Everything that is watched.
#[derive(Debug)]
pub struct Guard {
    modules: Vec<Names>,
    /// `SimplePsBackend` and `SimpleGiBackend`.
    pub backends: Vec<Class>,
    /// The classes of patterns.
    pub patterns: Vec<Class>,
    modules_to_read: Vec<Names>,
    /// The classes that can read lines.
    readers: Vec<Class>,
    is_same: Py<PyAny>,
    /// The names of `pattern`, for `last_change`.
    changes: Py<PyDict>,
    /// `re.Pattern`
    pub regex: Py<PyAny>,
}

impl Guard {
    /// `modules` are the names of the modules in the order of `WANTED` and `WANTED_TO_READ`.
    pub fn new(
        modules: &[Bound<'_, PyDict>; 7],
        backends: &[Bound<'_, PyAny>],
        patterns: &[Bound<'_, PyAny>],
        is_same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let classes = |classes: &[Bound<'_, PyAny>], names: &[&str]| {
            classes
                .iter()
                .map(|class| Class::new(class, names))
                .collect::<PyResult<Vec<_>>>()
        };
        let names = |modules: &[Bound<'_, PyDict>], wanted: &[&[&str]]| {
            let pairs = modules.iter().zip(wanted);
            pairs
                .map(|(module, wanted)| Names::new(module, wanted))
                .collect::<PyResult<Vec<_>>>()
        };
        let [_, _, pattern, _, _, reading @ ..] = modules;
        Ok(Self {
            changes: pattern.clone().unbind(),
            regex: pattern
                .as_any()
                .get_item("re")?
                .getattr("Pattern")?
                .unbind(),
            modules: names(modules, &WANTED)?,
            modules_to_read: names(reading, &WANTED_TO_READ)?,
            readers: patterns
                .iter()
                .zip(READING)
                .map(|(class, wanted)| Class::new(class, wanted))
                .collect::<PyResult<_>>()?,
            backends: classes(backends, &["match_file"])?,
            patterns: classes(patterns, &["match_file", "include", "regex"])?,
            is_same: is_same.clone().unbind(),
        })
    }

    /// Whether the modules are as they were.
    pub fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        self.are_unchanged(py, &self.modules)
    }

    fn are_unchanged(&self, py: Python<'_>, modules: &[Names]) -> PyResult<bool> {
        for module in modules {
            if !module.is_unchanged(self.is_same.bind(py))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether Rust can read lines for a class of patterns.
    pub fn can_read(&self, class: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = class.py();
        let own = self.readers.iter().find(|own| class.is(&own.class));
        Ok(own.is_some_and(|own| own.is_unchanged(py))
            && self.are_unchanged(py, &self.modules_to_read)?)
    }

    /// The object that every change of a pattern replaces.
    pub fn last_change<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let names = self.changes.bind(py).as_any();
        names.get_item(intern!(py, "_last_change"))
    }

    /// Whether a backend still has the class with this number.
    pub fn is_backend(&self, backend: &Bound<'_, PyAny>, number: usize) -> bool {
        class_of(backend, &self.backends) == Some(number)
    }

    /// Whether the classes with these numbers are as they were.
    pub fn are_classes_unchanged(&self, py: Python<'_>, backend: usize, patterns: u32) -> bool {
        let used = self.patterns.iter().enumerate();
        self.backends
            .get(backend)
            .is_some_and(|class| class.is_unchanged(py))
            && used
                .filter(|(number, _)| patterns & (1 << number) != 0)
                .all(|(_, class)| class.is_unchanged(py))
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for names in self.modules.iter().chain(&self.modules_to_read) {
            visit.call(&names.live)?;
            visit.call(&names.saved)?;
            for (_, value) in &names.wanted {
                visit.call(value)?;
            }
        }
        let classes = self.backends.iter().chain(&self.patterns);
        for class in classes.chain(&self.readers) {
            visit.call(&class.class)?;
            for (_, value) in &class.attributes {
                visit.call(value)?;
            }
        }
        visit.call(&self.changes)?;
        visit.call(&self.is_same)
    }
}

/// The number of the class that an object has.
pub fn class_of(object: &Bound<'_, PyAny>, classes: &[Class]) -> Option<usize> {
    let own = object.get_type_ptr().cast();
    classes.iter().position(|class| class.class.as_ptr() == own)
}
