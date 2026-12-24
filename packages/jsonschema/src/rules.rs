//! What the methods of a validator class ask.

use std::sync::{Mutex, OnceLock, PoisonError};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use pyo3::{PyTraverseError, PyVisit};

use crate::guard::Names;
use crate::kinds::Tests;
use crate::library::{Core, Library};
use crate::scopes::{Scopes, Source};
use crate::stop::{Found, Stop, known};
use crate::validation::is_valid_schema;
use crate::values::{Value, dict, list, look, sure};
use crate::walk::{Class, Walk};

/// The methods of a class that the Rust code repeats.
const METHODS: [&str; 8] = [
    "__attrs_post_init__",
    "__init__",
    "_validate_reference",
    "descend",
    "evolve",
    "is_type",
    "is_valid",
    "iter_errors",
];

/// What belongs to a class that `create` has made.
#[pyclass(frozen, module = "oxiport_jsonschema._core")]
#[derive(Debug)]
pub struct Rules {
    library: Py<Library>,
    applicable_validators: Py<PyAny>,
    specification: Py<PyAny>,
    /// The address of the class, its methods and the function behind `check_schema`.
    own: OnceLock<(usize, Names, Py<PyAny>)>,
    /// The type checker that was read last.
    tests: Mutex<Option<(Py<PyAny>, Tests)>>,
}

impl Rules {
    pub fn new(
        library: Py<Library>,
        applicable_validators: Py<PyAny>,
        specification: Py<PyAny>,
    ) -> Self {
        Self {
            library,
            applicable_validators,
            specification,
            own: OnceLock::new(),
            tests: Mutex::default(),
        }
    }

    /// Reads a class. It has to be the one that these rules are for.
    pub fn class<'py>(&self, core: &Core, object: &Bound<'py, PyType>) -> Found<Class<'py>> {
        let py = object.py();
        let (address, methods, _) = sure(self.own.get())?;
        sure((*address == object.as_ptr() as usize).then_some(()))?;
        methods.check(py)?;
        let is_legacy = sure(core.is_legacy(&self.applicable_validators))?;
        let specification = sure(
            core.referencing
                .specification_number(self.specification.bind(py)),
        )?;
        let validators = object.getattr(intern!(py, "VALIDATORS"))?;
        let checker = object.getattr(intern!(py, "TYPE_CHECKER"))?;
        Ok(Class {
            object: object.clone(),
            validators: sure(dict(&validators))?.clone(),
            tests: self.tests(core, &checker)?,
            is_legacy,
            specification,
        })
    }

    /// Stops the work if the program has replaced `check_schema`.
    pub fn check_schema_function(&self, object: &Bound<'_, PyType>) -> Found<()> {
        let py = object.py();
        let method = object.getattr(intern!(py, "check_schema"))?;
        let (.., check) = sure(self.own.get())?;
        sure(
            method
                .getattr(intern!(py, "__func__"))?
                .is(check)
                .then_some(()),
        )
    }

    fn tests(&self, core: &Core, checker: &Bound<'_, PyAny>) -> Found<Tests> {
        let kept = self.tests.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((known, tests)) = kept.as_ref()
            && known.is(checker)
        {
            return Ok(*tests);
        }
        drop(kept);
        sure(checker.get_type().is(&core.type_checker).then_some(()))?;
        let tests = Tests::read(checker, core)?;
        let new = Some((checker.clone().unbind(), tests));
        let old = std::mem::replace(
            &mut *self.tests.lock().unwrap_or_else(PoisonError::into_inner),
            new,
        );
        drop(old);
        Ok(tests)
    }

    /// Prepares the work for a validator.
    fn walk<'a, 'py>(
        &self,
        core: &'a Core,
        validator: &Bound<'py, PyAny>,
        resolver: Option<&Bound<'py, PyAny>>,
    ) -> Found<Walk<'a, 'py>> {
        let py = validator.py();
        core.check(py)?;
        let object = validator.get_type();
        let is_own = self
            .own
            .get()
            .is_some_and(|(address, ..)| *address == object.as_ptr() as usize);
        let class = if is_own {
            self.class(core, &object)?
        } else {
            core.rules(&object)?.get().class(core, &object)?
        };
        let is_old = !validator.getattr(intern!(py, "_ref_resolver"))?.is_none();
        sure((!is_old).then_some(()))?;
        let format_checker = validator.getattr(intern!(py, "format_checker"))?;
        let resolver = match resolver {
            Some(resolver) => resolver.clone(),
            None => validator.getattr(intern!(py, "_resolver"))?,
        };
        let scopes = Scopes::new(core, Source::Resolver(resolver));
        Ok(Walk::new(core, class, scopes, &format_checker))
    }

    fn find_valid<'py>(
        &self,
        validator: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
    ) -> Found {
        let py = validator.py();
        let core = self.library.get().core()?;
        core.failures.clear();
        let mut walk = self.walk(core, validator, None)?;
        let schema = validator.getattr(intern!(py, "schema"))?;
        let schema = match look(&schema) {
            Value::Bool(true) => return Ok(true),
            Value::Bool(false) => {
                return walk
                    .refuse(instance)
                    .and_then(|valid| walk.finish().map(|()| valid));
            }
            Value::Dict(schema) => schema,
            _ => return Err(Stop::Unsure),
        };
        let keywords = validator.getattr(intern!(py, "_validators"))?;
        for index in 0..sure(list(&keywords))?.len() {
            if !check_entry(&mut walk, &keywords, index, instance, schema)? {
                walk.finish()?;
                return Ok(false);
            }
        }
        walk.finish()?;
        Ok(true)
    }

    /// Gives nothing if all keywords are fine.
    fn find_skip<'py>(
        &self,
        validator: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        start: usize,
    ) -> Found<Option<usize>> {
        let py = validator.py();
        let keywords = validator.getattr(intern!(py, "_validators"))?;
        let size = sure(list(&keywords))?.len();
        if start >= size {
            return Ok(Some(start));
        }
        let core = self.library.get().core()?;
        core.failures.clear();
        let mut walk = self.walk(core, validator, None)?;
        let schema = validator.getattr(intern!(py, "schema"))?;
        let schema = sure(dict(&schema))?;
        let mut index = start;
        while index < size {
            match check_entry(&mut walk, &keywords, index, instance, schema) {
                Ok(true) => index += 1,
                Ok(false) | Err(Stop::Unsure) => break,
                Err(error) => return Err(error),
            }
        }
        walk.finish()?;
        Ok((start > 0 || index < size).then_some(index))
    }
}

/// Checks a keyword in the list that a validator has made.
fn check_entry<'py>(
    walk: &mut Walk<'_, 'py>,
    keywords: &Bound<'py, PyAny>,
    index: usize,
    instance: &Bound<'py, PyAny>,
    schema: &Bound<'py, PyDict>,
) -> Found {
    let entry = sure(list(keywords))?.get_item(index)?;
    let entry = sure(entry.cast_exact::<PyTuple>().ok())?;
    walk.is_known_function(&entry.get_item(0)?, &entry.get_item(2)?, instance, schema)
}

#[pymethods]
impl Rules {
    /// Remembers the class, which exists only after the rules.
    fn attach(&self, cls: &Bound<'_, PyType>) -> PyResult<()> {
        let mut methods = Names::default();
        methods.add_attributes(cls.as_any(), &METHODS)?;
        let check = cls.getattr("check_schema")?.getattr("__func__")?.unbind();
        self.own
            .get_or_init(|| (cls.as_ptr() as usize, methods, check));
        Ok(())
    }

    /// Whether the instance is valid, or nothing if that is not known.
    fn is_valid<'py>(
        &self,
        validator: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
    ) -> PyResult<Option<bool>> {
        known(self.find_valid(validator, instance))
    }

    /// The next one of the validator's keywords that the original code has to look at. It is -1 if all are fine
    /// from the first one on.
    fn skip<'py>(
        &self,
        validator: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        start: usize,
    ) -> PyResult<isize> {
        let next = match known(self.find_skip(validator, instance, start))? {
            Some(None) if start == 0 => return Ok(-1),
            Some(Some(next)) => next,
            _ => start,
        };
        Ok(isize::try_from(next).unwrap_or(0))
    }

    /// The first keyword of a schema inside that the original code has to look at, or -1 if there is none.
    fn skip_below<'py>(
        &self,
        validator: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyAny>,
        resolver: &Bound<'py, PyAny>,
    ) -> PyResult<isize> {
        let has_resolver = !resolver.is_none();
        let find = || {
            let schema = sure(dict(schema))?;
            let core = self.library.get().core()?;
            let end = core.failures.find(schema, instance, 0);
            if end == Some(0) || core.failures.is_useless(schema, 0) {
                return Ok(0);
            }
            let mut walk = self.walk(core, validator, has_resolver.then_some(resolver))?;
            let hides = walk.is_legacy(walk.start())?;
            let at = if has_resolver {
                walk.evolve(walk.start(), schema)?
            } else {
                walk.enter(walk.start(), schema)?
            };
            let first = walk.first_unknown(at, instance, schema, hides, (0, end))?;
            walk.finish()?;
            core.failures.learn(schema, 0, first == Some(0));
            Ok(first.map_or(-1, |index| isize::try_from(index).unwrap_or(0)))
        };
        Ok(known(find())?.unwrap_or(0))
    }

    /// The next keyword of a schema inside that the original code has to look at.
    fn skip_rest<'py>(
        &self,
        validator: &Bound<'py, PyAny>,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyAny>,
        start: usize,
    ) -> PyResult<usize> {
        let find = || {
            let schema = sure(dict(schema))?;
            if start >= schema.len() {
                return Ok(start);
            }
            let core = self.library.get().core()?;
            let end = core.failures.find(schema, instance, start);
            if end == Some(start) || core.failures.is_useless(schema, start) {
                return Ok(start);
            }
            let hides = sure(core.is_legacy(&self.applicable_validators))?;
            let mut walk = self.walk(core, validator, None)?;
            let first = walk.first_unknown(walk.start(), instance, schema, hides, (start, end))?;
            walk.finish()?;
            core.failures.learn(schema, start, first == Some(start));
            Ok(first.unwrap_or(schema.len()))
        };
        Ok(known(find())?.unwrap_or(start))
    }

    /// Whether it is known that there is nothing wrong with the schema.
    fn is_valid_schema<'py>(
        &self,
        cls: &Bound<'py, PyType>,
        schema: &Bound<'py, PyAny>,
        format_checker: &Bound<'py, PyAny>,
    ) -> PyResult<bool> {
        let find = || {
            let core = self.library.get().core()?;
            core.check(cls.py())?;
            let class = self.class(core, cls)?;
            is_valid_schema(core, class, schema, Some(format_checker))
        };
        Ok(known(find())?.unwrap_or(false))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.library)?;
        visit.call(&self.applicable_validators)?;
        visit.call(&self.specification)?;
        if let Some((_, methods, check)) = self.own.get() {
            visit.call(check)?;
            methods.traverse(&visit)?;
        }
        if let Ok(tests) = self.tests.try_lock()
            && let Some((checker, _)) = tests.as_ref()
        {
            visit.call(checker)?;
        }
        Ok(())
    }
}
