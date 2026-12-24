//! Finds what a reference stands for, like the `Resolver` of the library `referencing`.

mod lookup;
mod pointer;

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::intern;
use pyo3::prelude::*;

use crate::library::Core;
use crate::stop::{Found, Stop};
use crate::uris::{Uri, Uris};
use crate::values::{Value, look, sure, text};

/// The number of a scope. The first one is the scope in which the work starts.
pub type ScopeId = usize;

/// What a recursive reference finds in the scopes around.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Outermost {
    Nothing,
    Uri(Uri),
    Unknown,
}

/// The state of a `Resolver`, without the parts that make no difference.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Scope {
    base: Uri,
    /// Whether the registry is the one in which all schemas inside of schemas were looked for.
    is_crawled: bool,
    has_previous: bool,
    /// The scopes around, from the inside to the outside. Of those with the same URI, only the outermost is there.
    around: Vec<Uri>,
    recursive: Outermost,
}

/// Where the first scope comes from.
#[derive(Debug)]
pub enum Source<'py> {
    /// A `Resolver`.
    Resolver(Bound<'py, PyAny>),
    /// A schema that `__attrs_post_init__` would put into the usual registry.
    Schema(Bound<'py, PyAny>, usize),
}

/// A schema in a registry.
#[derive(Clone, Debug)]
struct Resource<'py> {
    contents: Bound<'py, PyAny>,
    specification: usize,
}

/// All scopes of a piece of work.
#[derive(Debug)]
pub struct Scopes<'a, 'py> {
    core: &'a Core,
    is_trusted: bool,
    uris: Arc<Uris>,
    source: Source<'py>,
    registry: Option<Bound<'py, PyAny>>,
    root: Option<(Uri, Resource<'py>)>,
    crawled: Option<Bound<'py, PyAny>>,
    list: Vec<Scope>,
    numbers: HashMap<Scope, ScopeId>,
    resources: HashMap<(Uri, bool), Option<Resource<'py>>>,
    targets: HashMap<(ScopeId, usize), Target<'py>>,
}

/// What a reference stands for. The reference itself is there to keep its address in use.
type Target<'py> = (Bound<'py, PyAny>, Bound<'py, PyAny>, ScopeId);

impl<'a, 'py> Scopes<'a, 'py> {
    pub fn new(core: &'a Core, source: Source<'py>) -> Self {
        Self {
            core,
            is_trusted: false,
            uris: core.joiner.uris(),
            source,
            registry: None,
            root: None,
            crawled: None,
            list: Vec::new(),
            numbers: HashMap::new(),
            resources: HashMap::new(),
            targets: HashMap::new(),
        }
    }

    /// Leaves out the comparison with the installed version of `referencing`.
    pub fn trust(mut self) -> Self {
        self.is_trusted = true;
        self
    }

    /// The URI of a scope and the URIs of the scopes around it.
    pub fn describe(&mut self, py: Python<'py>, id: ScopeId) -> Found<(String, Vec<String>)> {
        let scope = self.scope(py, id)?;
        let around = scope
            .around
            .iter()
            .map(|uri| self.uris.name(*uri).to_string());
        Ok((self.uris.name(scope.base).to_string(), around.collect()))
    }

    /// Reads the first scope, which many pieces of work do not need.
    fn load(&mut self, py: Python<'py>) -> Found<()> {
        if !self.list.is_empty() {
            return Ok(());
        }
        if !self.is_trusted {
            self.core.referencing.check(py)?;
        }
        let scope = match &self.source {
            Source::Resolver(resolver) => {
                let resolver = resolver.clone();
                self.read(&resolver)?
            }
            Source::Schema(schema, specification) => {
                let resource = Resource {
                    contents: schema.clone(),
                    specification: *specification,
                };
                self.registry = Some(self.core.registry.bind(py).clone());
                self.start(resource)?
            }
        };
        self.numbers.insert(scope.clone(), 0);
        self.list.push(scope);
        Ok(())
    }

    fn start(&mut self, resource: Resource<'py>) -> Found<Scope> {
        let id = self
            .core
            .referencing
            .specification(resource.specification)?
            .id(&resource.contents)?;
        let base = self.uris.number(&id.unwrap_or_default());
        self.root = Some((base, resource));
        Ok(Scope {
            base,
            is_crawled: false,
            has_previous: false,
            around: Vec::new(),
            recursive: Outermost::Nothing,
        })
    }

    fn read(&mut self, resolver: &Bound<'py, PyAny>) -> Found<Scope> {
        let py = resolver.py();
        if !resolver.get_type().is(&self.core.referencing.resolver) {
            return Err(Stop::Unsure);
        }
        let base = resolver.getattr(intern!(py, "_base_uri"))?;
        let base = self.uris.number(&sure(text(&base))?.to_cow()?);
        let registry = resolver.getattr(intern!(py, "_registry"))?;
        if !registry.get_type().is(&self.core.referencing.registry) {
            return Err(Stop::Unsure);
        }
        self.registry = Some(registry);
        let mut previous = Vec::new();
        for uri in resolver.getattr(intern!(py, "_previous"))?.try_iter()? {
            previous.push(self.uris.number(&sure(text(&uri?))?.to_cow()?));
        }
        let mut scope = Scope {
            base,
            is_crawled: false,
            has_previous: false,
            around: Vec::new(),
            recursive: Outermost::Nothing,
        };
        for uri in previous.into_iter().rev() {
            self.push(py, &mut scope, uri)?;
        }
        Ok(scope)
    }

    fn scope(&mut self, py: Python<'py>, id: ScopeId) -> Found<Scope> {
        self.load(py)?;
        sure(self.list.get(id).cloned())
    }

    fn number(&mut self, scope: Scope) -> ScopeId {
        if let Some(id) = self.numbers.get(&scope) {
            return *id;
        }
        let id = self.list.len();
        self.list.push(scope.clone());
        self.numbers.insert(scope, id);
        id
    }

    /// Adds a URI to the scopes around.
    fn push(&mut self, py: Python<'py>, scope: &mut Scope, uri: Uri) -> Found<()> {
        scope.has_previous = true;
        if !scope.around.contains(&uri) {
            scope.around.insert(0, uri);
        }
        scope.recursive = match (
            self.is_recursive(py, uri, scope.is_crawled)?,
            scope.recursive,
        ) {
            (Some(false), _) => Outermost::Nothing,
            (Some(true), Outermost::Nothing) => Outermost::Uri(uri),
            (Some(true), outer) => outer,
            (None, _) => Outermost::Unknown,
        };
        Ok(())
    }

    /// Whether a recursive reference goes on to the scopes around this URI.
    fn is_recursive(&mut self, py: Python<'py>, uri: Uri, is_crawled: bool) -> Found<Option<bool>> {
        let name = self.uris.name(uri);
        let is_absolute = ["http://", "https://", "urn:"]
            .iter()
            .any(|start| name.starts_with(start));
        if !is_absolute || name.contains('#') {
            return Ok(None);
        }
        let Some(resource) = self.resource(py, uri, is_crawled)? else {
            return Ok(None);
        };
        is_recursive(&resource.contents)
    }

    /// Does what `Resolver._evolve` does.
    fn evolve(
        &mut self,
        py: Python<'py>,
        scope: &Scope,
        base: Uri,
        is_crawled: bool,
    ) -> Found<Scope> {
        let mut next = scope.clone();
        next.is_crawled = is_crawled;
        if !self.uris.name(scope.base).is_empty() && (!scope.has_previous || base != scope.base) {
            self.push(py, &mut next, scope.base)?;
        }
        next.base = base;
        Ok(next)
    }

    /// Does what `Resolver.in_subresource` does for a schema with an identifier.
    pub fn enter(&mut self, py: Python<'py>, id: ScopeId, name: &str) -> Found<ScopeId> {
        let scope = self.scope(py, id)?;
        let scope = self.inside(py, scope, name)?;
        Ok(self.number(scope))
    }

    fn inside(&self, py: Python<'py>, mut scope: Scope, name: &str) -> Found<Scope> {
        scope.base = self.core.joiner.join(py, &self.uris, scope.base, name)?;
        Ok(scope)
    }
}

/// The value of `$recursiveAnchor`, if it is clear.
fn is_recursive(schema: &Bound<'_, PyAny>) -> Found<Option<bool>> {
    let schema = match look(schema) {
        Value::Dict(schema) => schema,
        Value::Bool(_) => return Ok(Some(false)),
        _ => return Ok(None),
    };
    let anchor = schema.get_item(intern!(schema.py(), "$recursiveAnchor"))?;
    Ok(match anchor.as_ref().map(look) {
        None => Some(false),
        Some(Value::Bool(value)) => Some(value),
        _ => None,
    })
}
