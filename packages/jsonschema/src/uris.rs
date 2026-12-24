//! Joins URIs with the functions of Python and remembers the results, which depend only on the texts.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pyo3::prelude::*;
use pyo3::{PyTraverseError, PyVisit};

use crate::stop::Found;

/// How many texts are kept from one call to the next.
const LIMIT: usize = 4096;

/// The number of a URI.
pub type Uri = usize;

#[derive(Debug, Default)]
struct Table {
    names: Vec<Arc<str>>,
    numbers: HashMap<Arc<str>, Uri>,
    joined: HashMap<(Uri, Arc<str>), Uri>,
    split: HashMap<Uri, (Uri, Arc<str>)>,
}

/// URIs and what comes out when they are joined.
#[derive(Debug, Default)]
pub struct Uris(Mutex<Table>);

impl Uris {
    fn table(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The number of a URI.
    pub fn number(&self, name: &str) -> Uri {
        let mut table = self.table();
        if let Some(number) = table.numbers.get(name) {
            return *number;
        }
        let name: Arc<str> = name.into();
        let number = table.names.len();
        table.names.push(name.clone());
        table.numbers.insert(name, number);
        number
    }

    /// The text of a URI.
    pub fn name(&self, uri: Uri) -> Arc<str> {
        self.table().names.get(uri).cloned().unwrap_or_default()
    }
}

/// The functions of `urllib.parse`, with a table that is replaced when it has become large.
#[derive(Debug)]
pub struct Joiner {
    urljoin: Py<PyAny>,
    urldefrag: Py<PyAny>,
    uris: Mutex<Arc<Uris>>,
}

impl Joiner {
    pub fn new(py: Python<'_>) -> PyResult<Self> {
        let parse = py.import("urllib.parse")?;
        Ok(Self {
            urljoin: parse.getattr("urljoin")?.unbind(),
            urldefrag: parse.getattr("urldefrag")?.unbind(),
            uris: Mutex::default(),
        })
    }

    /// The table for a new piece of work.
    pub fn uris(&self) -> Arc<Uris> {
        let mut uris = self.uris.lock().unwrap_or_else(PoisonError::into_inner);
        let is_large = {
            let table = uris.table();
            table.names.len() + table.joined.len() > LIMIT
        };
        if is_large {
            *uris = Arc::default();
        }
        uris.clone()
    }

    /// Does what `urljoin` does.
    pub fn join(&self, py: Python<'_>, uris: &Uris, base: Uri, reference: &str) -> Found<Uri> {
        let key = (base, Arc::from(reference));
        if let Some(uri) = uris.table().joined.get(&key) {
            return Ok(*uri);
        }
        let joined = self
            .urljoin
            .bind(py)
            .call1((&*uris.name(base), reference))?;
        let uri = uris.number(&joined.extract::<String>()?);
        uris.table().joined.insert(key, uri);
        Ok(uri)
    }

    /// Does what `urldefrag` does.
    pub fn split(&self, py: Python<'_>, uris: &Uris, uri: Uri) -> Found<(Uri, Arc<str>)> {
        if let Some(parts) = uris.table().split.get(&uri) {
            return Ok(parts.clone());
        }
        let parts = self.urldefrag.bind(py).call1((&*uris.name(uri),))?;
        let (rest, fragment): (String, String) = parts.extract()?;
        let parts = (uris.number(&rest), Arc::from(fragment));
        uris.table().split.insert(uri, parts.clone());
        Ok(parts)
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.urljoin)?;
        visit.call(&self.urldefrag)
    }
}
