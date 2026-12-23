//! Recognising the small methods that most providers are made of, by comparing their bytecode with a model's.

use std::collections::HashMap;
use std::sync::Mutex;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBytes, PyString, PyTuple};

/// What is done with an element drawn from an attribute of the provider.
#[derive(Clone, Copy, PartialEq)]
pub enum Finish {
    Parse,
    Numerify,
    Bothify,
}

/// A method that draws from `source` and then goes through the steps.
pub struct Shape {
    pub source: Py<PyString>,
    pub finish: &'static [Finish],
    /// Whether the method asks `hasattr` first.
    is_optional: bool,
}

/// The steps of the functions in `_models.py`, in the same order.
const MODELS: [&[Finish]; 8] = [
    &[],
    &[Finish::Numerify],
    &[Finish::Bothify],
    &[Finish::Parse],
    &[Finish::Parse],
    &[Finish::Parse, Finish::Numerify],
    &[Finish::Parse, Finish::Numerify],
    &[],
];

/// How many functions are remembered. Programs that make functions without end get Python for the rest.
const MOST: usize = 4096;

struct Model {
    code: Vec<u8>,
    names: Vec<String>,
    constants: Vec<Option<String>>,
    finish: &'static [Finish],
}

/// The classes of functions and of bound methods.
struct Classes {
    function: Py<PyAny>,
    method: Py<PyAny>,
}

struct Seen {
    _code: Py<PyAny>,
    shape: Option<Shape>,
}

/// The models, and what is known about the functions seen so far.
pub struct Shapes {
    models: PyOnceLock<(Classes, Vec<Model>)>,
    seen: Mutex<HashMap<usize, Seen>>,
}

fn is_simple(code: &Bound<'_, PyAny>) -> PyResult<bool> {
    const VARIABLE_ARGUMENTS: u32 = 0x04 | 0x08;
    const GENERATORS: u32 = 0x20 | 0x80 | 0x100 | 0x200;
    let flags: u32 = code.getattr("co_flags")?.extract()?;
    let count = |name| code.getattr(name)?.extract::<u32>();
    Ok(flags & (VARIABLE_ARGUMENTS | GENERATORS) == 0
        && count("co_argcount")? == 1
        && count("co_kwonlyargcount")? == 0)
}

fn bytecode(code: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    Ok(code
        .getattr("co_code")?
        .cast::<PyBytes>()?
        .as_bytes()
        .to_vec())
}

fn names(code: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    code.getattr("co_names")?.extract()
}

/// The texts among the constants of the code.
fn constants(code: &Bound<'_, PyAny>) -> PyResult<Vec<Option<String>>> {
    let constants = code.getattr("co_consts")?;
    let texts = constants.try_iter()?.map(|value| Ok(value?.extract().ok()));
    texts.collect()
}

impl Model {
    /// The place where the model says `SOURCE` holds the name of the attribute that is drawn from.
    fn source<'a>(&self, names: &'a [String]) -> Option<&'a String> {
        let mut source = None;
        for (mine, name) in self.names.iter().zip(names) {
            match mine.as_str() {
                "SOURCE" => source = Some(name),
                "OTHER" => {}
                mine if mine == name => {}
                _ => return None,
            }
        }
        source.filter(|_| names.len() == self.names.len())
    }

    /// Whether the constants that the code uses are the same, where `SOURCE` is the name found.
    fn has_constants(&self, constants: &[Option<String>], source: &str) -> bool {
        let source = source.to_owned();
        self.constants.iter().enumerate().all(|(index, mine)| {
            mine.as_deref() != Some("SOURCE") || constants.get(index) == Some(&Some(source.clone()))
        })
    }
}

impl Shapes {
    pub fn new() -> Self {
        Self {
            models: PyOnceLock::new(),
            seen: Mutex::new(HashMap::new()),
        }
    }

    /// Learn the model functions and the class of bound methods.
    pub fn learn(&self, models: &Bound<'_, PyTuple>, method: &Bound<'_, PyAny>) -> PyResult<()> {
        let py = models.py();
        let function = models.get_item(0)?.get_type().into_any().unbind();
        let models = models.iter().zip(MODELS).map(|(model, finish)| {
            let code = model.getattr("__code__")?;
            Ok(Model {
                code: bytecode(&code)?,
                names: names(&code)?,
                constants: constants(&code)?,
                finish,
            })
        });
        let models = models.collect::<PyResult<Vec<_>>>()?;
        let method = method.clone().unbind();
        let _ = self.models.set(py, (Classes { function, method }, models));
        Ok(())
    }

    fn examine(&self, code: &Bound<'_, PyAny>) -> PyResult<Option<Shape>> {
        let py = code.py();
        let Some((_, models)) = self.models.get(py) else {
            return Ok(None);
        };
        if !is_simple(code)? {
            return Ok(None);
        }
        let (bytes, names, constants) = (bytecode(code)?, names(code)?, constants(code)?);
        let found = models
            .iter()
            .filter(|model| model.code == bytes)
            .find_map(|model| {
                let source = model.source(&names)?;
                model
                    .has_constants(&constants, source)
                    .then_some((source, model))
            });
        Ok(found.map(|(source, model)| Shape {
            source: PyString::intern(py, source).unbind(),
            finish: model.finish,
            is_optional: model.names.iter().any(|name| name == "hasattr"),
        }))
    }

    /// The provider and the shape behind a bound method, if it has one.
    pub fn of<'py>(
        &self,
        method: &Bound<'py, PyAny>,
    ) -> PyResult<Option<(Bound<'py, PyAny>, Shape)>> {
        let py = method.py();
        let Some((classes, _)) = self.models.get(py) else {
            return Ok(None);
        };
        if !method.get_type().is(&classes.method) {
            return Ok(None);
        }
        let function = method.getattr(intern!(py, "__func__"))?;
        if !function.get_type().is(&classes.function) {
            return Ok(None);
        }
        let code = function.getattr(intern!(py, "__code__"))?;
        let Some(shape) = self.look_up(&code)? else {
            return Ok(None);
        };
        if shape.is_optional {
            let globals = function.getattr(intern!(py, "__globals__"))?;
            if globals.contains(intern!(py, "hasattr"))? {
                return Ok(None);
            }
        }
        Ok(Some((method.getattr(intern!(py, "__self__"))?, shape)))
    }

    fn look_up(&self, code: &Bound<'_, PyAny>) -> PyResult<Option<Shape>> {
        let (py, key) = (code.py(), code.as_ptr() as usize);
        if let Ok(seen) = self.seen.lock()
            && let Some(known) = seen.get(&key)
        {
            return Ok(known.shape.as_ref().map(|shape| shape.clone_ref(py)));
        }
        let shape = self.examine(code)?;
        let copy = shape.as_ref().map(|shape| shape.clone_ref(py));
        if let Ok(mut seen) = self.seen.lock()
            && seen.len() < MOST
        {
            let _code = code.clone().unbind();
            seen.insert(key, Seen { _code, shape });
        }
        Ok(copy)
    }
}

impl Shape {
    fn clone_ref(&self, py: Python<'_>) -> Self {
        Self {
            source: self.source.clone_ref(py),
            finish: self.finish,
            is_optional: self.is_optional,
        }
    }
}
