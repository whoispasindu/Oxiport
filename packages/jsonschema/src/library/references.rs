//! What the Rust code knows about the library `referencing`.

use std::sync::atomic::{AtomicU8, Ordering};

use pyo3::prelude::*;
use pyo3::types::PyString;
use pyo3::{PyTraverseError, PyVisit};

use super::Core;
use crate::guard::Names;
use crate::scopes::{Scopes, Source};
use crate::specification::Specification;
use crate::stop::{Found, Stop};
use crate::values::sure;

/// The names of the specifications in `referencing.jsonschema`.
const DRAFTS: [&str; 6] = [
    "DRAFT3",
    "DRAFT4",
    "DRAFT6",
    "DRAFT7",
    "DRAFT201909",
    "DRAFT202012",
];
/// The methods that the Rust code repeats.
const METHODS: [(&str, &[&str]); 3] = [
    (
        "Resolver",
        &["_evolve", "dynamic_scope", "in_subresource", "lookup"],
    ),
    ("Registry", &["anchor", "crawl", "get_or_retrieve"]),
    ("Resource", &["id", "pointer"]),
];

const UNTRIED: u8 = 0;
const SAME: u8 = 1;
const DIFFERENT: u8 = 2;

/// A schema, the base URI in it and the URIs around it.
pub type Answer<'py> = (Bound<'py, PyAny>, String, Vec<String>);

/// The classes, functions and specifications of `referencing`.
#[derive(Debug)]
pub struct Referencing {
    pub resolver: Py<PyAny>,
    pub registry: Py<PyAny>,
    pub resource: Py<PyAny>,
    pub anchor: Py<PyAny>,
    pub dynamic_anchor: Py<PyAny>,
    unquote: Py<PyAny>,
    specifications: Vec<(Py<PyAny>, Specification)>,
    names: Names,
    probe: Py<PyAny>,
    state: AtomicU8,
}

impl Referencing {
    pub fn new(
        validators: &Bound<'_, PyAny>,
        legacy: &Bound<'_, PyAny>,
        probe: Py<PyAny>,
    ) -> PyResult<Self> {
        let py = validators.py();
        let core = py.import("referencing._core")?;
        let jsonschema = py.import("referencing.jsonschema")?;
        let mut names = Names::default();
        names.add_globals(validators, &["SPECIFICATIONS", "referencing"])?;
        names.add_globals(legacy, &["lookup_recursive_ref"])?;
        for (name, methods) in METHODS {
            names.add_attributes(&core.getattr(name)?, methods)?;
        }
        let opaque = core.getattr("Specification")?.getattr("OPAQUE")?;
        let mut specifications = vec![(opaque.unbind(), Specification::opaque())];
        for name in DRAFTS {
            let object = jsonschema.getattr(name)?;
            if let Some(specification) = Specification::read(&object, &jsonschema)? {
                specifications.push((object.unbind(), specification));
            }
        }
        Ok(Self {
            resolver: core.getattr("Resolver")?.unbind(),
            registry: core.getattr("Registry")?.unbind(),
            resource: core.getattr("Resource")?.unbind(),
            anchor: core.getattr("Anchor")?.unbind(),
            dynamic_anchor: jsonschema.getattr("DynamicAnchor")?.unbind(),
            unquote: py.import("urllib.parse")?.getattr("unquote")?.unbind(),
            specifications,
            names,
            probe,
            state: AtomicU8::new(UNTRIED),
        })
    }

    /// Stops the work if the installed version does something else than the Rust code, or if a program has changed it.
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        self.names.check(py)?;
        if self.state.load(Ordering::Relaxed) == UNTRIED {
            self.state.store(DIFFERENT, Ordering::Relaxed);
            let is_same = self
                .probe
                .bind(py)
                .call0()
                .and_then(|found| found.is_truthy());
            let state = match is_same {
                Ok(true) => SAME,
                Ok(false) => DIFFERENT,
                Err(_) => UNTRIED,
            };
            self.state.store(state, Ordering::Relaxed);
            is_same?;
        }
        if self.state.load(Ordering::Relaxed) == SAME {
            Ok(())
        } else {
            Err(Stop::Unsure)
        }
    }

    /// The specification with a number.
    pub fn specification(&self, number: usize) -> Found<&Specification> {
        sure(
            self.specifications
                .get(number)
                .map(|(_, specification)| specification),
        )
    }

    /// The Python object of the specification with a number.
    pub fn specification_object<'py>(
        &self,
        py: Python<'py>,
        number: usize,
    ) -> Found<&Bound<'py, PyAny>> {
        sure(
            self.specifications
                .get(number)
                .map(|(object, _)| object.bind(py)),
        )
    }

    /// The number of a specification.
    pub fn specification_number(&self, object: &Bound<'_, PyAny>) -> Option<usize> {
        self.specifications
            .iter()
            .position(|(known, _)| known.is(object))
    }

    /// Does what `unquote` does.
    pub fn unquote(&self, py: Python<'_>, pointer: &str) -> Found<String> {
        if !pointer.contains('%') {
            return Ok(pointer.to_owned());
        }
        Ok(self.unquote.bind(py).call1((pointer,))?.extract()?)
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.specifications
            .iter()
            .try_for_each(|(object, _)| visit.call(object))?;
        for object in [&self.resolver, &self.registry, &self.resource, &self.anchor] {
            visit.call(object)?;
        }
        for object in [&self.dynamic_anchor, &self.unquote, &self.probe] {
            visit.call(object)?;
        }
        self.names.traverse(visit)
    }
}

/// Does what `Resolver.lookup` does, without the comparison that uses this function.
pub fn resolve<'py>(
    core: &Core,
    resolver: Bound<'py, PyAny>,
    reference: &Bound<'py, PyString>,
) -> Found<Answer<'py>> {
    let py = resolver.py();
    let mut scopes = Scopes::new(core, Source::Resolver(resolver)).trust();
    let (contents, scope) = if reference.to_cow()? == "$recursiveRef" {
        scopes.lookup_recursive(py, 0)?
    } else {
        scopes.lookup(0, reference)?
    };
    let (base, around) = scopes.describe(py, scope)?;
    Ok((contents, base, around))
}
