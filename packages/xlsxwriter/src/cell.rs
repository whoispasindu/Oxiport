//! The cells of a sheet, as Rust keeps them and as Python sees them.

use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt, PyString, PyTuple};

/// The kinds of cells. `Any` stands for `write()`, which finds out itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Any,
    Number,
    String,
    Formula,
    Blank,
    Boolean,
    Datetime,
}

impl Kind {
    pub const COUNT: usize = 7;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Any,
        Self::Number,
        Self::String,
        Self::Formula,
        Self::Blank,
        Self::Boolean,
        Self::Datetime,
    ];

    pub fn number(self) -> usize {
        self as usize
    }

    /// The method that stores such a value, and the class of its cell.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Any => ("_write", "CellBlankTuple"),
            Self::Number => ("_write_number", "CellNumberTuple"),
            Self::String => ("_write_string", "CellStringTuple"),
            Self::Formula => ("_write_formula", "CellFormulaTuple"),
            Self::Blank => ("_write_blank", "CellBlankTuple"),
            Self::Boolean => ("_write_boolean", "CellBooleanTuple"),
            Self::Datetime => ("_write_datetime", "CellDatetimeTuple"),
        }
    }
}

/// What a cell has, apart from its format.
#[derive(Debug)]
pub enum Cell {
    Float(f64),
    Integer(i64),
    /// A number with another class, such as `Decimal`.
    Number(Py<PyAny>),
    Date(f64),
    /// The number of a shared string.
    Shared(i64),
    /// A string that goes into the cell itself.
    Text(Py<PyAny>),
    Boolean(i64),
    Blank,
    /// A formula and its result. Without one it is 0.
    Formula(Box<(String, Option<Py<PyAny>>)>),
    /// Everything else, as Python stored it.
    Object(Py<PyAny>),
}

/// The classes that belong to cells.
#[derive(Debug)]
pub struct Cells {
    /// In the order of `Kind`.
    pub classes: Vec<Py<PyAny>>,
    /// `tuple.__new__`
    pub new: Py<PyAny>,
    pub format: Py<PyAny>,
    /// The classes of files that only collect text.
    pub files: Vec<Py<PyAny>>,
}

/// A small whole number of exactly the class `int`.
pub fn integer(value: &Bound<'_, PyAny>) -> Option<i64> {
    value.cast_exact::<PyInt>().ok()?.extract().ok()
}

impl Cells {
    fn kind(&self, cell: &Bound<'_, PyAny>) -> Option<Kind> {
        let own = cell.get_type_ptr().cast();
        let mut known = self.classes.iter().zip(Kind::ALL).skip(1);
        known.find_map(|(class, kind)| (class.as_ptr() == own).then_some(kind))
    }

    /// Reads a cell that Python made. Gives its format too.
    pub fn read<'py>(&self, object: &Bound<'py, PyAny>) -> (Cell, Option<Bound<'py, PyAny>>) {
        let read = || {
            let kind = self.kind(object)?;
            let cell = object.cast::<PyTuple>().ok()?;
            let content = cell.get_item(0).ok()?;
            if kind == Kind::Blank {
                return Some((Cell::Blank, content));
            }
            let format = cell.get_item(1).ok()?;
            let is_float = content.is_exact_instance_of::<PyFloat>();
            let float = || content.extract::<f64>().ok();
            let cell = match kind {
                Kind::Number if is_float => Cell::Float(float()?),
                Kind::Number => match integer(&content) {
                    Some(number) => Cell::Integer(number),
                    None => Cell::Number(content.unbind()),
                },
                Kind::Datetime if is_float => Cell::Date(float()?),
                Kind::Boolean => Cell::Boolean(integer(&content)?),
                Kind::String => match integer(&content) {
                    Some(number) => Cell::Shared(number),
                    None if content.is_exact_instance_of::<PyString>() => {
                        Cell::Text(content.unbind())
                    }
                    None => return None,
                },
                Kind::Formula => {
                    let text = content.cast_exact::<PyString>().ok()?.to_cow().ok()?;
                    let result = cell.get_item(2).ok()?;
                    Cell::Formula(Box::new((text.into_owned(), Some(result.unbind()))))
                }
                _ => return None,
            };
            Some((cell, format))
        };
        match read() {
            Some((cell, format)) => (cell, Some(format).filter(|format| !format.is_none())),
            None => (Cell::Object(object.clone().unbind()), None),
        }
    }

    /// Makes the cell that Python knows.
    pub fn make<'py>(
        &self,
        py: Python<'py>,
        cell: &Cell,
        format: Option<&Py<PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let new = |kind: Kind, content: Bound<'py, PyAny>| {
            let class = self.classes.get(kind.number());
            self.new.bind(py).call1((class, (content, format)))
        };
        let number = |number: i64| number.into_pyobject(py).map(Bound::into_any);
        match cell {
            Cell::Float(value) => new(Kind::Number, PyFloat::new(py, *value).into_any()),
            Cell::Integer(value) => new(Kind::Number, number(*value)?),
            Cell::Number(value) => new(Kind::Number, value.bind(py).clone()),
            Cell::Date(value) => new(Kind::Datetime, PyFloat::new(py, *value).into_any()),
            Cell::Shared(value) => new(Kind::String, number(*value)?),
            Cell::Text(value) => new(Kind::String, value.bind(py).clone()),
            Cell::Boolean(value) => new(Kind::Boolean, number(*value)?),
            Cell::Blank => {
                let class = self.classes.get(Kind::Blank.number());
                self.new.bind(py).call1((class, (format,)))
            }
            Cell::Formula(formula) => {
                let class = self.classes.get(Kind::Formula.number());
                let result = match &formula.1 {
                    Some(result) => result.bind(py).clone(),
                    None => number(0)?,
                };
                let cell = (formula.0.as_str(), format, result);
                self.new.bind(py).call1((class, cell))
            }
            Cell::Object(object) => Ok(object.bind(py).clone()),
        }
    }
}
