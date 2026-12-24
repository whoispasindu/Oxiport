//! Goes through a schema and an instance together, in the order of the original.

mod messages;

use std::collections::{HashMap, HashSet};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyType};

use crate::failures::Trail;
use crate::keyword::Keyword;
use crate::kinds::{Kind, Tests};
use crate::library::{Core, Part};
use crate::scopes::{ScopeId, Scopes};
use crate::stop::{Found, Stop, Watch};
use crate::values::{Value, items, look, sure, text};

/// How many schemas may be inside of each other. The stack of a small thread has room for them.
const DEEPEST: usize = 100;
/// The room for functions that call no more schemas, in frames of Python.
const LEAVES: usize = 100;
/// A class that `create` has made.
#[derive(Debug)]
pub struct Class<'py> {
    pub object: Bound<'py, PyType>,
    pub validators: Bound<'py, PyDict>,
    pub tests: Tests,
    /// Whether `$ref` hides the other keywords next to it.
    pub is_legacy: bool,
    pub specification: usize,
}

/// Which validator the original would have at a place.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub class: usize,
    pub scope: ScopeId,
    /// Whether the original looks for all errors, and not only for the first one.
    pub all: bool,
}

/// Collects what the parts of a keyword give.
#[derive(Clone, Copy, Debug)]
pub struct Tally {
    all: bool,
    pub is_valid: bool,
}

impl Tally {
    pub fn new(at: Place) -> Self {
        Self {
            all: at.all,
            is_valid: true,
        }
    }

    /// Adds a result, and tells whether the original stops here.
    pub fn ends_with(&mut self, is_valid: bool) -> bool {
        self.is_valid &= is_valid;
        !is_valid && !self.all
    }
}

/// One piece of work.
pub struct Walk<'a, 'py> {
    pub py: Python<'py>,
    pub core: &'a Core,
    pub scopes: Scopes<'a, 'py>,
    /// The table of the `FormatChecker`, if there is one.
    pub format_checker: Option<Bound<'py, PyAny>>,
    pub format_table: Option<Bound<'py, PyDict>>,
    pub joined_patterns: HashMap<usize, (Bound<'py, PyDict>, Option<Bound<'py, PyString>>)>,
    classes: Vec<Class<'py>>,
    dialects: Vec<(Bound<'py, PyAny>, usize, usize)>,
    checked: u8,
    shown: HashSet<usize>,
    trail: Trail,
    pub watch: Watch,
    level: usize,
    frames: usize,
    most_frames: usize,
}

impl Drop for Walk<'_, '_> {
    fn drop(&mut self) {
        self.core.failures.keep(&self.trail);
    }
}

impl<'a, 'py> Walk<'a, 'py> {
    pub fn new(
        core: &'a Core,
        class: Class<'py>,
        scopes: Scopes<'a, 'py>,
        format_checker: &Bound<'py, PyAny>,
    ) -> Self {
        Self {
            py: class.object.py(),
            core,
            scopes,
            format_checker: (!format_checker.is_none()).then(|| format_checker.clone()),
            format_table: None,
            joined_patterns: HashMap::new(),
            classes: vec![class],
            dialects: Vec::new(),
            checked: 0,
            shown: HashSet::new(),
            trail: Trail::default(),
            watch: Watch::default(),
            level: 0,
            frames: 0,
            most_frames: 0,
        }
    }

    /// The place at which the work starts.
    pub fn start(&self) -> Place {
        Place {
            class: 0,
            scope: 0,
            all: false,
        }
    }

    /// Makes sure that the original would not have run into the limit for recursion.
    pub fn finish(&self) -> Found<()> {
        self.core.check_stack(self.py, self.most_frames + LEAVES)
    }

    /// Makes sure that a program has not changed a part of the library.
    pub fn rely_on(&mut self, part: Part) -> Found<()> {
        let bit = 1 << part as u8;
        if self.checked & bit == 0 {
            self.core.check_part(self.py, part)?;
            self.checked |= bit;
        }
        Ok(())
    }

    fn class(&self, at: Place) -> Found<&Class<'py>> {
        sure(self.classes.get(at.class))
    }

    /// Does what `Validator.is_type` does.
    pub fn is_type(&self, at: Place, instance: &Bound<'py, PyAny>, kind: Kind) -> Found {
        self.class(at)?.tests.holds(kind, instance)
    }

    /// Does what `Validator.descend` does.
    pub fn descend(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyAny>,
    ) -> Found {
        match look(schema) {
            Value::Bool(true) => Ok(true),
            Value::Bool(false) => self.refuse(instance),
            Value::Dict(dict) => {
                let hides = self.is_legacy(at)?;
                let at = self.enter(at, dict)?;
                self.nest(2, |walk| walk.apply(at, instance, dict, hides))
            }
            _ => Err(Stop::Unsure),
        }
    }

    /// Does what `validator.evolve(schema=...).is_valid(...)` does.
    pub fn is_valid(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyAny>,
    ) -> Found {
        match look(schema) {
            Value::Bool(true) => Ok(true),
            Value::Bool(false) => self.refuse(instance),
            Value::Dict(dict) => {
                let at = Place {
                    all: false,
                    ..self.evolve(at, dict)?
                };
                let hides = self.is_legacy(at)?;
                self.nest(5, |walk| walk.apply(at, instance, dict, hides))
            }
            _ => Err(Stop::Unsure),
        }
    }

    /// Goes to what a reference stands for.
    pub fn refer(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        reference: &Bound<'py, PyAny>,
    ) -> Found {
        let (schema, scope) = self.scopes.lookup(at.scope, sure(text(reference))?)?;
        self.descend_to(Place { scope, ..at }, instance, &schema)
    }

    /// Does what `Validator.descend` does with a new resolver.
    pub fn descend_to(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyAny>,
    ) -> Found {
        match look(schema) {
            Value::Dict(dict) => {
                let hides = self.is_legacy(at)?;
                let at = self.evolve(at, dict)?;
                self.nest(3, |walk| walk.apply(at, instance, dict, hides))
            }
            _ => self.descend(at, instance, schema),
        }
    }

    /// The place inside of a schema, which may have an own URI.
    pub fn enter(&mut self, at: Place, schema: &Bound<'py, PyDict>) -> Found<Place> {
        let specification = self.class(at)?.specification;
        let id = self
            .core
            .referencing
            .specification(specification)?
            .id_in(schema)?;
        let scope = match id {
            Some(id) => self.scopes.enter(self.py, at.scope, &id)?,
            None => at.scope,
        };
        self.evolve(Place { scope, ..at }, schema)
    }

    /// The place with the class that the schema asks for.
    pub fn evolve(&mut self, at: Place, schema: &Bound<'py, PyDict>) -> Found<Place> {
        let Some(dialect) = schema.get_item(intern!(self.py, "$schema"))? else {
            return Ok(at);
        };
        let known = |(uri, class, _): &&(Bound<'py, PyAny>, usize, usize)| {
            uri.is(&dialect) && *class == at.class
        };
        if let Some((_, _, class)) = self.dialects.iter().find(known) {
            return Ok(Place {
                class: *class,
                ..at
            });
        }
        let class = match self.core.validator_for(&dialect)? {
            Some(object) => self.number_of(object)?,
            None => at.class,
        };
        self.dialects.push((dialect, at.class, class));
        Ok(Place { class, ..at })
    }

    fn number_of(&mut self, object: Bound<'py, PyType>) -> Found<usize> {
        if let Some(number) = self
            .classes
            .iter()
            .position(|class| class.object.is(&object))
        {
            return Ok(number);
        }
        let class = self.core.rules(&object)?.get().class(self.core, &object)?;
        self.classes.push(class);
        Ok(self.classes.len() - 1)
    }

    /// Counts how deep the original would be inside of itself.
    pub fn nest<T>(&mut self, frames: usize, work: impl FnOnce(&mut Self) -> Found<T>) -> Found<T> {
        self.watch.step(self.py)?;
        if self.level >= DEEPEST {
            return Err(Stop::Unsure);
        }
        self.level += 1;
        self.frames += frames;
        self.most_frames = self.most_frames.max(self.frames);
        let result = work(self);
        self.frames -= frames;
        self.level -= 1;
        result
    }

    /// Whether the class lets `$ref` hide the keywords next to it. `descend` asks the class of the
    /// validator that it belongs to, also if the schema wants another one.
    pub fn is_legacy(&self, at: Place) -> Found {
        Ok(self.class(at)?.is_legacy)
    }

    /// Checks all keywords of a schema.
    fn apply(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyDict>,
        hides: bool,
    ) -> Found {
        let mark = self.trail.mark();
        let mut index = 0;
        let result = self.check_all(at, instance, schema, hides, &mut index);
        match result {
            Ok(true) => self.trail.go_back(mark),
            _ => self.trail.add(schema, instance, index),
        }
        result
    }

    /// Does the work of `apply`, and gives the place of the first keyword that is not fine.
    fn check_all(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyDict>,
        hides: bool,
        first: &mut usize,
    ) -> Found {
        if let Some(reference) = self.only_reference(schema, hides)? {
            let key = intern!(self.py, "$ref");
            return self.check_keyword(at, key, &reference, instance, schema);
        }
        let mut tally = Tally::new(at);
        for (index, item) in items(schema).enumerate() {
            let (key, value) = item?;
            if tally.is_valid {
                *first = index;
            }
            if tally.ends_with(self.check_keyword(at, &key, &value, instance, schema)?) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    /// The first keyword from `start` on that the original has to look at, or nothing if there is none.
    /// `end` is a keyword that is known to be one.
    pub fn first_unknown(
        &mut self,
        at: Place,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyDict>,
        hides: bool,
        (start, end): (usize, Option<usize>),
    ) -> Found<Option<usize>> {
        if let Some(reference) = self.only_reference(schema, hides)? {
            let key = intern!(self.py, "$ref");
            let is_known = start > 0 || self.is_known(at, key, &reference, instance, schema)?;
            return Ok((!is_known).then_some(0));
        }
        for (index, item) in items(schema).enumerate().skip(start) {
            let (key, value) = item?;
            let mark = self.trail.mark();
            if end == Some(index) || !self.is_known(at, &key, &value, instance, schema)? {
                return Ok(Some(index));
            }
            self.trail.go_back(mark);
        }
        Ok(None)
    }

    fn is_known(
        &mut self,
        at: Place,
        key: &Bound<'py, PyAny>,
        value: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyDict>,
    ) -> Found {
        match self.check_keyword(at, key, value, instance, schema) {
            Err(Stop::Unsure) => Ok(false),
            result => result,
        }
    }

    /// Whether a function finds nothing, for the list that a validator has made of its keywords.
    pub fn is_known_function(
        &mut self,
        function: &Bound<'py, PyAny>,
        value: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyDict>,
    ) -> Found {
        let keyword = sure(self.core.keyword(function))?;
        self.check(self.start(), keyword, value, instance, schema)
    }

    /// The value of `$ref`, if it hides the other keywords.
    fn only_reference(
        &self,
        schema: &Bound<'py, PyDict>,
        hides: bool,
    ) -> Found<Option<Bound<'py, PyAny>>> {
        if !hides {
            return Ok(None);
        }
        let reference = schema.get_item(intern!(self.py, "$ref"))?;
        Ok(reference.filter(|reference| !reference.is_none()))
    }

    fn check_keyword(
        &mut self,
        at: Place,
        key: &Bound<'py, PyAny>,
        value: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyDict>,
    ) -> Found {
        sure(text(key))?;
        let Some(function) = self.class(at)?.validators.get_item(key)? else {
            return Ok(true);
        };
        let keyword = sure(self.core.keyword(&function))?;
        self.check(at, keyword, value, instance, schema)
    }

    /// The keyword that a class has under a name.
    pub fn keyword(&self, at: Place, name: &str) -> Found<Option<Keyword>> {
        let function = self.class(at)?.validators.get_item(name)?;
        function
            .map(|function| sure(self.core.keyword(&function)))
            .transpose()
    }
}
