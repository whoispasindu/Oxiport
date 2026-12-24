//! Looks for schemas and anchors in the registry.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyString;

use super::{Outermost, Resource, Scope, ScopeId, Scopes, Source, is_recursive};
use crate::stop::{Found, Stop};
use crate::uris::Uri;
use crate::values::sure;

/// An `Anchor` or a `DynamicAnchor`.
struct Anchor<'py> {
    is_dynamic: bool,
    resource: Resource<'py>,
}

impl<'py> Scopes<'_, 'py> {
    /// Does what `Resolver.lookup` does. Gives the schema and the scope in it.
    pub fn lookup(
        &mut self,
        id: ScopeId,
        reference: &Bound<'py, PyString>,
    ) -> Found<(Bound<'py, PyAny>, ScopeId)> {
        let key = (id, reference.as_ptr() as usize);
        if let Some((_, contents, scope)) = self.targets.get(&key) {
            return Ok((contents.clone(), *scope));
        }
        let py = reference.py();
        let scope = self.scope(py, id)?;
        let (contents, scope) = self.find(py, &scope, &reference.to_cow()?)?;
        let scope = self.number(scope);
        let target = (reference.clone().into_any(), contents.clone(), scope);
        self.targets.insert(key, target);
        Ok((contents, scope))
    }

    /// Does what `lookup_recursive_ref` does.
    pub fn lookup_recursive(
        &mut self,
        py: Python<'py>,
        id: ScopeId,
    ) -> Found<(Bound<'py, PyAny>, ScopeId)> {
        let scope = self.scope(py, id)?;
        let (contents, mut next) = self.find(py, &scope, "#")?;
        let mut contents = contents;
        if sure(is_recursive(&contents)?)? {
            match scope.recursive {
                Outermost::Nothing => {}
                Outermost::Uri(uri) => {
                    (contents, next) = self.find(py, &scope, &self.uris.name(uri))?
                }
                Outermost::Unknown => return Err(Stop::Unsure),
            }
        }
        Ok((contents, self.number(next)))
    }

    fn find(
        &mut self,
        py: Python<'py>,
        scope: &Scope,
        reference: &str,
    ) -> Found<(Bound<'py, PyAny>, Scope)> {
        let (uri, fragment) = if let Some(fragment) = reference.strip_prefix('#') {
            (scope.base, fragment.into())
        } else {
            let joined = self
                .core
                .joiner
                .join(py, &self.uris, scope.base, reference)?;
            self.core.joiner.split(py, &self.uris, joined)?
        };
        let (resource, is_crawled) = match self.resource(py, uri, scope.is_crawled)? {
            Some(resource) => (resource, scope.is_crawled),
            None => (sure(self.resource(py, uri, true)?)?, true),
        };
        if fragment.starts_with('/') {
            let next = self.evolve(py, scope, uri, is_crawled)?;
            return self.follow(py, resource, &fragment, next);
        }
        if fragment.is_empty() {
            return Ok((resource.contents, self.evolve(py, scope, uri, is_crawled)?));
        }
        let (anchor, is_crawled) = self.anchor(py, uri, &fragment, is_crawled)?;
        let next = self.evolve(py, scope, uri, is_crawled)?;
        self.resolve(py, sure(anchor)?, &fragment, next)
    }

    /// Does what the method `resolve` of anchors does.
    fn resolve(
        &mut self,
        py: Python<'py>,
        anchor: Anchor<'py>,
        name: &str,
        scope: Scope,
    ) -> Found<(Bound<'py, PyAny>, Scope)> {
        let mut last = anchor.resource;
        if !anchor.is_dynamic {
            return Ok((last.contents, scope));
        }
        for &uri in &scope.around {
            if let (Some(found), _) = self.anchor(py, uri, name, scope.is_crawled)?
                && found.is_dynamic
            {
                last = found.resource;
            }
        }
        let id = self
            .core
            .referencing
            .specification(last.specification)?
            .id(&last.contents)?;
        let scope = match id {
            Some(id) => self.inside(py, scope, &id)?,
            None => scope,
        };
        Ok((last.contents, scope))
    }

    /// The schema with a URI in the registry, before or after looking for schemas inside of schemas.
    pub(super) fn resource(
        &mut self,
        py: Python<'py>,
        uri: Uri,
        is_crawled: bool,
    ) -> Found<Option<Resource<'py>>> {
        if let Some(known) = self.resources.get(&(uri, is_crawled)) {
            return Ok(known.clone());
        }
        let found = match &self.root {
            Some((root, resource)) if !is_crawled && *root == uri => Some(resource.clone()),
            _ => {
                let resources = self
                    .registry(py, is_crawled)?
                    .getattr(intern!(py, "_resources"))?;
                let found = resources.call_method1(intern!(py, "get"), (&*self.uris.name(uri),))?;
                (!found.is_none())
                    .then(|| self.read_resource(&found))
                    .transpose()?
            }
        };
        self.resources.insert((uri, is_crawled), found.clone());
        Ok(found)
    }

    fn read_resource(&self, resource: &Bound<'py, PyAny>) -> Found<Resource<'py>> {
        let py = resource.py();
        if !resource.get_type().is(&self.core.referencing.resource) {
            return Err(Stop::Unsure);
        }
        let specification = resource.getattr(intern!(py, "_specification"))?;
        Ok(Resource {
            contents: resource.getattr(intern!(py, "contents"))?,
            specification: sure(self.core.referencing.specification_number(&specification))?,
        })
    }

    /// The registry, before or after looking for schemas inside of schemas.
    fn registry(&mut self, py: Python<'py>, is_crawled: bool) -> Found<Bound<'py, PyAny>> {
        let registry = sure(self.registry.clone())?;
        if !is_crawled {
            return Ok(registry);
        }
        if let Some(crawled) = &self.crawled {
            return Ok(crawled.clone());
        }
        let full = match (&self.source, &self.root) {
            (Source::Schema(..), Some((uri, root))) => {
                let specification = self
                    .core
                    .referencing
                    .specification_object(py, root.specification)?;
                let resource = specification.call_method1("create_resource", (&root.contents,))?;
                registry.call_method1("with_resource", (&*self.uris.name(*uri), resource))?
            }
            _ => registry,
        };
        self.check_uncrawled(&full)?;
        let crawled = full.call_method0("crawl")?;
        self.crawled = Some(crawled.clone());
        Ok(crawled)
    }

    /// Stops the work if the search would call functions of a specification that the program has made.
    fn check_uncrawled(&self, registry: &Bound<'py, PyAny>) -> Found<()> {
        let py = registry.py();
        let resources = registry.getattr(intern!(py, "_resources"))?;
        for uri in registry.getattr(intern!(py, "_uncrawled"))?.try_iter()? {
            self.read_resource(&resources.get_item(uri?)?)?;
        }
        Ok(())
    }

    /// Does what `Registry.anchor` does. There is nothing if it would raise `NoSuchAnchor`.
    fn anchor(
        &mut self,
        py: Python<'py>,
        uri: Uri,
        name: &str,
        is_crawled: bool,
    ) -> Found<(Option<Anchor<'py>>, bool)> {
        if let Some(anchor) = self.anchor_in(py, uri, name, is_crawled)? {
            return Ok((Some(anchor), is_crawled));
        }
        if let Some(anchor) = self.anchor_in(py, uri, name, true)? {
            return Ok((Some(anchor), true));
        }
        let resource = sure(self.resource(py, uri, is_crawled)?)?;
        let id = self
            .core
            .referencing
            .specification(resource.specification)?
            .id(&resource.contents)?;
        if let Some(id) = id {
            let canonical = self.uris.number(&id);
            if let Some(anchor) = self.anchor_in(py, canonical, name, true)? {
                return Ok((Some(anchor), true));
            }
        }
        if name.contains('/') {
            return Err(Stop::Unsure);
        }
        Ok((None, is_crawled))
    }

    fn anchor_in(
        &mut self,
        py: Python<'py>,
        uri: Uri,
        name: &str,
        is_crawled: bool,
    ) -> Found<Option<Anchor<'py>>> {
        let anchors = self
            .registry(py, is_crawled)?
            .getattr(intern!(py, "_anchors"))?;
        let key = (&*self.uris.name(uri), name);
        let found = anchors.call_method1(intern!(py, "get"), (key,))?;
        if found.is_none() {
            return Ok(None);
        }
        let is_dynamic = found.get_type().is(&self.core.referencing.dynamic_anchor);
        if !is_dynamic && !found.get_type().is(&self.core.referencing.anchor) {
            return Err(Stop::Unsure);
        }
        let resource = self.read_resource(&found.getattr(intern!(py, "resource"))?)?;
        Ok(Some(Anchor {
            is_dynamic,
            resource,
        }))
    }
}
