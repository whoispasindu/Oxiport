//! Splits hosts, as long as the program has not changed the library.

use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyString, PyType};

use crate::host;
use crate::suffixes::{Found, Stop, Suffixes};

const EXTRACT_METHODS: [&str; 4] = [
    "__call__",
    "extract_str",
    "_extract_netloc",
    "_get_tld_extractor",
];
const SPLIT_METHODS: [&str; 3] = [
    "suffix_index",
    "tlds_incl_private_trie",
    "tlds_excl_private_trie",
];
const RESULT_METHODS: [&str; 1] = ["__init__"];
const EXTRACT_FIELDS: usize = 7;
const SPLIT_FIELDS: usize = 8;

/// Splits URLs with the table of a `TLDExtract`.
#[pyclass(frozen, module = "oxiport_tldextract._core")]
pub struct Reader {
    library: PyOnceLock<Library>,
    is_paused: AtomicBool,
}

struct Library {
    result: Class,
    extract: Class,
    split: Class,
}

/// A class of the library with the methods that Rust stands in for.
struct Class {
    class: Py<PyType>,
    methods: Vec<(Py<PyString>, Option<Py<PyAny>>)>,
    fields: usize,
}

#[pymethods]
impl Reader {
    #[new]
    fn new() -> Self {
        Self {
            library: PyOnceLock::new(),
            is_paused: AtomicBool::new(false),
        }
    }

    /// Takes the contents of the module `tldextract`.
    fn start(&self, py: Python<'_>, names: &Bound<'_, PyDict>) -> PyResult<()> {
        let library = Library {
            result: Class::new(names, "ExtractResult", &RESULT_METHODS, 0)?,
            extract: Class::new(names, "TLDExtract", &EXTRACT_METHODS, EXTRACT_FIELDS)?,
            split: Class::new(
                names,
                "_PublicSuffixListTLDExtractor",
                &SPLIT_METHODS,
                SPLIT_FIELDS,
            )?,
        };
        self.library.get_or_init(py, || library);
        Ok(())
    }

    /// Leaves everything to Python for as long as the library is changed.
    fn pause(&self, is_paused: bool) {
        self.is_paused.store(is_paused, Ordering::Relaxed);
    }

    /// Splits the host of a URL, or gives nothing if Python has to do it.
    fn extract<'py>(
        &self,
        tool: &Bound<'py, PyAny>,
        url: &Bound<'py, PyAny>,
        with_private: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = tool.py();
        let Some(library) = self.library(py) else {
            return Ok(None);
        };
        let (Some(fields), Ok(url)) = (
            library.extract.fields_of(tool)?,
            url.cast_exact::<PyString>(),
        ) else {
            return Ok(None);
        };
        let Some(extractor) = fields.get_item(intern!(py, "_extractor"))? else {
            return Ok(None);
        };
        let Ok(url) = url.to_cow() else {
            return Ok(None);
        };
        let name = host::with_ascii_dots(host::lenient_netloc(&url));
        library.split(&extractor, &name, with_private)
    }

    /// Splits a host with full stops, or gives nothing if Python has to do it.
    fn split<'py>(
        &self,
        extractor: &Bound<'py, PyAny>,
        name: &Bound<'py, PyAny>,
        with_private: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let (Some(library), Ok(name)) =
            (self.library(extractor.py()), name.cast_exact::<PyString>())
        else {
            return Ok(None);
        };
        match name.to_cow() {
            Ok(name) => library.split(extractor, &name, with_private),
            Err(_) => Ok(None),
        }
    }
}

impl Reader {
    fn library(&self, py: Python<'_>) -> Option<&Library> {
        if self.is_paused.load(Ordering::Relaxed) {
            None
        } else {
            self.library.get(py)
        }
    }
}

impl Class {
    fn new(
        names: &Bound<'_, PyDict>,
        name: &str,
        methods: &[&str],
        fields: usize,
    ) -> PyResult<Self> {
        let class = names.as_any().get_item(name)?.cast_into::<PyType>()?;
        let methods = methods.iter().map(|method| {
            let method = PyString::intern(names.py(), method);
            let found = class.getattr_opt(&method)?;
            Ok((method.unbind(), found.map(Bound::unbind)))
        });
        Ok(Self {
            methods: methods.collect::<PyResult<_>>()?,
            class: class.unbind(),
            fields,
        })
    }

    /// Whether this class has the original methods.
    fn is_original(&self, py: Python<'_>) -> PyResult<bool> {
        let class = self.class.bind(py);
        for (name, method) in &self.methods {
            if let Some(method) = method
                && !class
                    .getattr_opt(name.bind(py))?
                    .is_some_and(|found| found.is(method))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The contents of an object, if the object and this class have the original methods.
    fn fields_of<'py>(&self, object: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyDict>>> {
        let py = object.py();
        if !object.get_type().is(&self.class) || !self.is_original(py)? {
            return Ok(None);
        }
        let fields = object
            .getattr(intern!(py, "__dict__"))?
            .cast_into::<PyDict>()?;
        if fields.len() != self.fields {
            for (name, _) in &self.methods {
                if fields.contains(name)? {
                    return Ok(None);
                }
            }
        }
        Ok(Some(fields))
    }
}

impl Library {
    fn split<'py>(
        &self,
        extractor: &Bound<'py, PyAny>,
        name: &str,
        with_private: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = extractor.py();
        let Some(fields) = self.split.fields_of(extractor)? else {
            return Ok(None);
        };
        if !self.result.is_original(py)? {
            return Ok(None);
        }
        if name.starts_with('[') && name.ends_with(']') {
            return if host::is_plain_ipv6(name) {
                self.result(py, name, None, true)
            } else {
                Ok(None)
            };
        }
        let with_private = if with_private.is_none() {
            fields.get_item(intern!(py, "include_psl_private_domains"))?
        } else {
            Some(with_private.clone())
        };
        let Some(Ok(with_private)) = with_private.map(|value| value.cast_into_exact::<PyBool>())
        else {
            return Ok(None);
        };
        let Some(Ok(table)) = fields
            .get_item(intern!(py, "_suffixes"))?
            .map(|table| table.cast_into::<Suffixes>())
        else {
            return Ok(None);
        };
        match table.get().find(py, name, with_private.is_true()) {
            Ok(found) => {
                let is_whole = found.is_none() && host::is_ipv4(name);
                self.result(py, name, found, is_whole)
            }
            Err(Stop::LeaveToPython) => Ok(None),
            Err(Stop::Raise(error)) => Err(error),
        }
    }

    fn result<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        found: Option<Found>,
        is_whole: bool,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let found = found.unwrap_or(Found {
            public: name.len() + 1,
            registry: name.len() + 1,
            is_private: false,
        });
        let rest = name
            .get(..found.public.saturating_sub(1))
            .unwrap_or_default();
        let (subdomain, domain) = if is_whole {
            ("", name)
        } else {
            rest.rsplit_once('.').unwrap_or(("", rest))
        };
        let suffix = PyString::new(py, name.get(found.public..).unwrap_or_default());
        let registry = if found.is_private {
            PyString::new(py, name.get(found.registry..).unwrap_or_default())
        } else {
            suffix.clone()
        };
        let fields = (subdomain, domain, suffix, found.is_private, registry);
        self.result
            .class
            .bind(py)
            .call1(fields.into_pyobject(py)?)
            .map(Some)
    }
}
