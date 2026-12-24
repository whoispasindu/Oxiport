//! The types of JSON Schema.

use pyo3::prelude::*;

use crate::library::Core;
use crate::stop::{Found, Stop};
use crate::values::{Value, look};

/// The name of a type.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Any,
    Array,
    Boolean,
    Integer,
    Null,
    Number,
    Object,
    String,
}

/// All types.
const KINDS: [(&str, Kind); 8] = [
    ("any", Kind::Any),
    ("array", Kind::Array),
    ("boolean", Kind::Boolean),
    ("integer", Kind::Integer),
    ("null", Kind::Null),
    ("number", Kind::Number),
    ("object", Kind::Object),
    ("string", Kind::String),
];

impl Kind {
    /// The type with a name.
    pub fn named(name: &str) -> Option<Self> {
        KINDS
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, kind)| *kind)
    }
}

/// A function of `_types` that tells whether something has a type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Test {
    Any,
    Array,
    Boolean,
    Integer,
    /// Also floats without a fraction.
    WholeNumber,
    Null,
    Number,
    Object,
    String,
}

/// The names of the functions in `_types`.
pub const TESTS: [(&str, Test); 8] = [
    ("is_any", Test::Any),
    ("is_array", Test::Array),
    ("is_bool", Test::Boolean),
    ("is_integer", Test::Integer),
    ("is_null", Test::Null),
    ("is_number", Test::Number),
    ("is_object", Test::Object),
    ("is_string", Test::String),
];

/// What a `TypeChecker` does for each type. There is nothing for unknown types and for functions of the program.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tests([Option<Test>; 8]);

impl Tests {
    /// Reads a `TypeChecker`.
    pub fn read(checker: &Bound<'_, PyAny>, core: &Core) -> Found<Self> {
        let functions = checker.getattr("_type_checkers")?;
        let mut tests = Self::default();
        for (place, (name, _)) in tests.0.iter_mut().zip(KINDS) {
            let function = functions.call_method1("get", (name,))?;
            *place = core.test(&function);
        }
        Ok(tests)
    }

    /// Whether something has a type.
    pub fn holds(&self, kind: Kind, instance: &Bound<'_, PyAny>) -> Found<bool> {
        let test = self
            .0
            .get(kind as usize)
            .copied()
            .flatten()
            .ok_or(Stop::Unsure)?;
        let value = look(instance);
        Ok(match (test, value) {
            (Test::Any, _) => true,
            (_, Value::Other) => return Err(Stop::Unsure),
            (Test::Array, Value::List(_))
            | (Test::Boolean, Value::Bool(_))
            | (Test::Integer | Test::WholeNumber | Test::Number, Value::Int)
            | (Test::Null, Value::Null)
            | (Test::Number, Value::Float(_))
            | (Test::Object, Value::Dict(_))
            | (Test::String, Value::Text(_)) => true,
            (Test::WholeNumber, Value::Float(value)) => value.is_finite() && value.trunc() == value,
            _ => false,
        })
    }
}
