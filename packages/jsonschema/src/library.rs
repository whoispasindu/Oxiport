//! What the Rust code knows about the Python code of the library.

pub mod references;

use std::collections::HashMap;
use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyType};
use pyo3::{PyTraverseError, PyVisit, intern};

use crate::failures::Failures;
use crate::formats::Formats;
use crate::guard::{Module, Names};
use crate::keyword::{Keyword, LEGACY, MODERN};
use crate::kinds::{TESTS, Test};
use crate::patterns::Patterns;
use crate::rules::Rules;
use crate::stop::{Found, Stop, known};
use crate::uris::Joiner;
use crate::validation::validate;
use crate::values::{dict, sure, text};
use references::Referencing;

/// Parts of the library that only some keywords need.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    Equality,
    Patterns,
    Properties,
    Unevaluated,
    Formats,
}

/// Names of the library that the Rust code repeats, by the modules in which they are.
const BASE: [(&str, &[&str]); 7] = [
    (
        "_keywords",
        &["ValidationError", "ensure_list", "extras_msg"],
    ),
    ("_legacy_keywords", &["ValidationError", "_utils"]),
    ("_types", &["UndefinedTypeCheck", "is_integer", "numbers"]),
    ("_utils", &["ensure_list", "extras_msg", "urlsplit"]),
    ("_format", &[]),
    (
        "exceptions",
        &["ValidationError", "_unset", "best_match", "deque"],
    ),
    (
        "validators",
        &[
            "_META_SCHEMAS",
            "_REMOTE_WARNING_REGISTRY",
            "_UNSET",
            "exceptions",
            "validator_for",
        ],
    ),
];
const EQUALITY: [(&str, &[&str]); 2] = [
    ("_keywords", &["equal", "uniq"]),
    (
        "_utils",
        &[
            "Mapping",
            "Sequence",
            "_mapping_equal",
            "_sequence_equal",
            "equal",
            "itertools",
            "unbool",
            "uniq",
        ],
    ),
];
const PATTERNS: [(&str, &[&str]); 3] = [
    ("_keywords", &["re"]),
    ("_legacy_keywords", &["re"]),
    ("_utils", &["re"]),
];
const PROPERTIES: [(&str, &[&str]); 1] = [("_keywords", &["find_additional_properties"])];
const FIND: [&str; 2] = [
    "find_evaluated_item_indexes_by_schema",
    "find_evaluated_property_keys_by_schema",
];
const UNEVALUATED: [(&str, &[&str]); 4] = [
    ("_keywords", &FIND),
    ("_legacy_keywords", &FIND),
    ("_utils", &FIND),
    ("_utils", &["is_valid"]),
];
const FORMATS: [(&str, &[&str]); 2] = [
    (
        "_format",
        &["FormatError", "_RE_DATE", "date", "ipaddress", "re"],
    ),
    ("_keywords", &["FormatError"]),
];

/// The Python objects that the Rust code uses or compares with.
#[derive(Debug)]
pub struct Core {
    keywords: HashMap<usize, Keyword>,
    tests: HashMap<usize, Test>,
    functions: Vec<Py<PyAny>>,
    modules: Vec<Module>,
    base: Names,
    parts: [Names; 5],
    pub referencing: Referencing,
    pub patterns: Patterns,
    pub formats: Formats,
    pub joiner: Joiner,
    pub failures: Failures,
    meta_schemas: Py<PyAny>,
    pub registry: Py<PyAny>,
    pub type_checker: Py<PyAny>,
    items: Py<PyAny>,
    ignore_siblings: Py<PyAny>,
    finder: Py<PyAny>,
    frame: Py<PyAny>,
    limit: Py<PyAny>,
}

type Modules<'a, 'py> = &'a Bound<'py, PyDict>;

fn module<'py>(modules: Modules<'_, 'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    modules.as_any().get_item(name)
}

fn names(modules: Modules<'_, '_>, list: &[(&str, &[&str])]) -> PyResult<Names> {
    let mut names = Names::default();
    for (name, globals) in list {
        names.add_globals(&module(modules, name)?, globals)?;
    }
    Ok(names)
}

impl Core {
    fn new(modules: Modules<'_, '_>, probe: Py<PyAny>) -> PyResult<Self> {
        let py = modules.py();
        let validators = module(modules, "validators")?;
        let legacy = module(modules, "_legacy_keywords")?;
        let types = module(modules, "_types")?;
        let formats = module(modules, "_format")?;
        let sys = py.import("sys")?;
        let re = py.import("re")?;
        let meta_schemas = validators.getattr("_META_SCHEMAS")?;
        let mut base = names(modules, &BASE)?;
        base.add_attributes(&types.getattr("TypeChecker")?, &["is_type"])?;
        base.add_attributes(
            &meta_schemas.get_type(),
            &["__getitem__", "get", "normalize"],
        )?;
        let mut parts = [
            names(modules, &EQUALITY)?,
            names(modules, &PATTERNS)?,
            names(modules, &PROPERTIES)?,
            names(modules, &UNEVALUATED)?,
            names(modules, &FORMATS)?,
        ];
        parts[Part::Patterns as usize].add_attributes(&re, &["compile", "search"])?;
        parts[Part::Formats as usize]
            .add_attributes(&formats.getattr("FormatChecker")?, &["check"])?;
        let defaults = validators.getattr("create")?.getattr("__defaults__")?;
        let mut core = Self {
            keywords: HashMap::new(),
            tests: HashMap::new(),
            functions: Vec::new(),
            modules: modules
                .values()
                .iter()
                .map(|module| Module::new(&module))
                .collect::<PyResult<_>>()?,
            base,
            parts,
            referencing: Referencing::new(&validators, &legacy, probe)?,
            patterns: Patterns::new(&re)?,
            formats: Formats::read(&formats)?,
            joiner: Joiner::new(py)?,
            failures: Failures::default(),
            meta_schemas: meta_schemas.unbind(),
            registry: validators.getattr("_REMOTE_WARNING_REGISTRY")?.unbind(),
            type_checker: types.getattr("TypeChecker")?.unbind(),
            items: defaults.get_item(-1)?.unbind(),
            ignore_siblings: legacy.getattr("ignore_ref_siblings")?.unbind(),
            finder: validators
                .getattr("Draft202012Validator")?
                .getattr("iter_errors")?
                .unbind(),
            frame: sys.getattr("_getframe")?.unbind(),
            limit: sys.getattr("getrecursionlimit")?.unbind(),
        };
        core.add_functions(modules)?;
        Ok(core)
    }

    fn add_functions(&mut self, modules: Modules<'_, '_>) -> PyResult<()> {
        for (name, list) in [("_keywords", MODERN), ("_legacy_keywords", LEGACY)] {
            let module = module(modules, name)?;
            for (name, keyword) in list {
                let function = module.getattr(*name)?;
                self.keywords.insert(function.as_ptr() as usize, *keyword);
                self.functions.push(function.unbind());
            }
        }
        let types = module(modules, "_types")?;
        for (name, test) in TESTS {
            let function = types.getattr(name)?;
            self.tests.insert(function.as_ptr() as usize, test);
            self.functions.push(function.unbind());
        }
        let checkers = types
            .getattr("draft6_type_checker")?
            .getattr("_type_checkers")?;
        let function = checkers.get_item("integer")?;
        self.tests
            .insert(function.as_ptr() as usize, Test::WholeNumber);
        self.functions.push(function.unbind());
        Ok(())
    }

    /// The keyword that a function of the library checks.
    pub fn keyword(&self, function: &Bound<'_, PyAny>) -> Option<Keyword> {
        self.keywords.get(&(function.as_ptr() as usize)).copied()
    }

    /// The type that a function of the library looks for.
    pub fn test(&self, function: &Bound<'_, PyAny>) -> Option<Test> {
        self.tests.get(&(function.as_ptr() as usize)).copied()
    }

    /// Whether siblings of `$ref` count, for one of the two functions of the library that decide it.
    pub fn is_legacy(&self, applicable: &Py<PyAny>) -> Option<bool> {
        if applicable.is(&self.items) {
            return Some(false);
        }
        applicable.is(&self.ignore_siblings).then_some(true)
    }

    /// Stops the work if the program has changed the library.
    pub fn check(&self, py: Python<'_>) -> Found<()> {
        self.modules
            .iter()
            .try_for_each(|module| module.check(py))?;
        self.base.check(py)
    }

    /// Does the same for a part of the library that is needed now.
    pub fn check_part(&self, py: Python<'_>, part: Part) -> Found<()> {
        self.parts
            .get(part as usize)
            .map_or(Ok(()), |names| names.check(py))
    }

    /// Stops the work if the original could run into the limit for recursion.
    pub fn check_stack(&self, py: Python<'_>, frames: usize) -> Found<()> {
        let limit: usize = self.limit.bind(py).call0()?.extract()?;
        let room = sure(limit.checked_sub(frames))?;
        match self.frame.bind(py).call1((room,)) {
            Ok(_) => Err(Stop::Unsure),
            Err(error) if error.is_instance_of::<pyo3::exceptions::PyValueError>(py) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// The class for a value of `$schema`, as in `validator_for`.
    pub fn validator_for<'py>(
        &self,
        schema: &Bound<'py, PyAny>,
    ) -> Found<Option<Bound<'py, PyType>>> {
        let py = schema.py();
        sure(text(schema))?;
        let meta_schemas = self.meta_schemas.bind(py);
        let uri = meta_schemas.call_method1(intern!(py, "normalize"), (schema,))?;
        let store = meta_schemas.getattr(intern!(py, "store"))?;
        let found = sure(dict(&store))?.get_item(uri)?;
        found.map(|found| sure(found.cast_into().ok())).transpose()
    }

    /// The rules of a class, which its methods know.
    pub fn rules<'py>(&self, cls: &Bound<'py, PyType>) -> Found<Bound<'py, Rules>> {
        let py = cls.py();
        let method = cls.getattr(intern!(py, "iter_errors"))?;
        let code = method.getattr(intern!(py, "__code__"))?;
        if !code.is(&self.finder.bind(py).getattr(intern!(py, "__code__"))?) {
            return Err(Stop::Unsure);
        }
        for cell in method.getattr(intern!(py, "__closure__"))?.try_iter()? {
            if let Ok(rules) = cell?
                .getattr(intern!(py, "cell_contents"))?
                .cast_into::<Rules>()
            {
                return Ok(rules);
            }
        }
        Err(Stop::Unsure)
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.functions
            .iter()
            .try_for_each(|function| visit.call(function))?;
        self.modules
            .iter()
            .try_for_each(|module| module.traverse(visit))?;
        self.parts
            .iter()
            .try_for_each(|names| names.traverse(visit))?;
        self.base.traverse(visit)?;
        self.referencing.traverse(visit)?;
        self.patterns.traverse(visit)?;
        self.formats.traverse(visit)?;
        self.joiner.traverse(visit)?;
        for object in [
            &self.meta_schemas,
            &self.registry,
            &self.type_checker,
            &self.items,
        ] {
            visit.call(object)?;
        }
        for object in [
            &self.ignore_siblings,
            &self.finder,
            &self.frame,
            &self.limit,
        ] {
            visit.call(object)?;
        }
        Ok(())
    }
}

/// The library `oxiport_jsonschema`, once all its modules are loaded.
#[pyclass(frozen, module = "oxiport_jsonschema._core")]
#[derive(Debug, Default)]
pub struct Library {
    core: OnceLock<Core>,
}

impl Library {
    /// The Python objects, if everything is loaded.
    pub fn core(&self) -> Found<&Core> {
        sure(self.core.get())
    }
}

#[pymethods]
impl Library {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// Remembers the modules the way they are now. `probe` compares `resolve` with the library `referencing`.
    fn fill(&self, modules: &Bound<'_, PyDict>, probe: Py<PyAny>) -> PyResult<()> {
        let core = Core::new(modules, probe)?;
        self.core.get_or_init(|| core);
        Ok(())
    }

    /// Makes the rules for a new class.
    fn rules(
        slf: Bound<'_, Self>,
        applicable_validators: Py<PyAny>,
        specification: Py<PyAny>,
    ) -> Rules {
        Rules::new(slf.unbind(), applicable_validators, specification)
    }

    /// What is known before `jsonschema.validate` makes a validator.
    fn validate<'py>(
        &self,
        cls: &Bound<'py, PyType>,
        instance: &Bound<'py, PyAny>,
        schema: &Bound<'py, PyAny>,
        format_checker: &Bound<'py, PyAny>,
    ) -> PyResult<u8> {
        let Some(core) = self.core.get() else {
            return Ok(0);
        };
        Ok(known(validate(core, cls, instance, schema, format_checker))?.unwrap_or(0))
    }

    /// What a reference stands for: the schema, the base URI in it and the URIs around it.
    fn resolve<'py>(
        &self,
        resolver: Bound<'py, PyAny>,
        reference: &Bound<'py, PyString>,
    ) -> PyResult<Option<references::Answer<'py>>> {
        let Some(core) = self.core.get() else {
            return Ok(None);
        };
        known(references::resolve(core, resolver, reference))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.core.get().map_or(Ok(()), |core| core.traverse(&visit))
    }
}
