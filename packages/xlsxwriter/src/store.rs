//! Puts values into the cells of a sheet.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyString};

use crate::cell::{Cell, Kind, integer};
use crate::date;
use crate::formula::plain;
use crate::library::Library;
use crate::table::{Slot, Table};

/// The smallest and largest row, and the smallest and largest column.
type Limits = [i64; 4];

/// Longer strings may have more characters than a cell can hold.
const LONGEST: usize = 16_383;
const LINKS: [&str; 8] = [
    "http://",
    "https://",
    "ftp://",
    "ftps://",
    "mailto:",
    "internal:",
    "external:",
    "file://",
];

/// What the program wants to store.
#[derive(Clone, Copy)]
pub struct Value<'a, 'py> {
    pub kind: Kind,
    pub token: &'a Bound<'py, PyAny>,
    pub format: Option<&'a Bound<'py, PyAny>>,
    /// The result of a formula.
    pub result: Option<&'a Bound<'py, PyAny>>,
}

/// The strings of all sheets.
struct Strings<'py> {
    names: Bound<'py, PyDict>,
    table: Bound<'py, PyDict>,
    count: i64,
    unique: i64,
}

/// A sheet that gets cells. It must be opened again after any Python code ran.
pub struct Open<'a, 'py> {
    library: &'a Library,
    sheet: &'a Bound<'py, PyAny>,
    class: Bound<'py, PyAny>,
    names: Bound<'py, PyDict>,
    /// Nothing if Python code has asked for the dictionary.
    table: Option<Bound<'py, Table>>,
    /// The dimensions of the sheet, as far as this is known.
    limits: Option<Limits>,
    /// The row that is not written yet in the mode `constant_memory`.
    previous: Option<i64>,
    strings: Option<Strings<'py>>,
    /// The kinds of values that Rust can store, as far as this is known.
    checked: [bool; Kind::COUNT],
}

fn number(names: &Bound<'_, PyDict>, name: &Bound<'_, PyString>) -> Option<i64> {
    integer(&names.get_item(name).ok()??)
}

fn is_true(names: &Bound<'_, PyDict>, name: &Bound<'_, PyString>) -> Option<bool> {
    names.get_item(name).ok()??.is_truthy().ok()
}

fn table<'py>(names: &Bound<'py, PyDict>) -> Option<Bound<'py, Table>> {
    let table = names.get_item(intern!(names.py(), "table")).ok()??;
    table.cast_into().ok()
}

impl<'py> Strings<'py> {
    fn new(sheet: &Bound<'py, PyDict>, class: &Py<PyAny>) -> Option<Self> {
        let py = sheet.py();
        let strings = sheet.get_item(intern!(py, "str_table")).ok()??;
        if strings.get_type_ptr().cast() != class.as_ptr() {
            return None;
        }
        let names = strings.getattr(intern!(py, "__dict__")).ok()?;
        let names = names.cast_into::<PyDict>().ok()?;
        let table = names.get_item(intern!(py, "string_table")).ok()??;
        Some(Self {
            table: table.cast_into_exact().ok()?,
            count: number(&names, intern!(py, "count"))?,
            unique: number(&names, intern!(py, "unique_count"))?,
            names,
        })
    }

    /// The number of a string.
    fn index(&mut self, string: &Bound<'py, PyAny>) -> PyResult<Cell> {
        let py = string.py();
        let index = if let Some(index) = self.table.get_item(string)? {
            integer(&index).map_or_else(|| Cell::Text(index.unbind()), Cell::Shared)
        } else {
            let index = self.unique;
            self.table.set_item(string, index)?;
            self.unique += 1;
            self.names
                .set_item(intern!(py, "unique_count"), self.unique)?;
            Cell::Shared(index)
        };
        self.count += 1;
        self.names.set_item(intern!(py, "count"), self.count)?;
        Ok(index)
    }
}

impl<'a, 'py> Open<'a, 'py> {
    /// Gives nothing if something about the sheet is unusual.
    pub fn new(library: &'a Library, sheet: &'a Bound<'py, PyAny>) -> Option<Self> {
        let py = sheet.py();
        let names = sheet.getattr(intern!(py, "__dict__")).ok()?;
        let names = names.cast_into_exact::<PyDict>().ok()?;
        let class = sheet.get_type().into_any();
        if !library.is_sheet(&class) {
            return None;
        }
        let is_constant = is_true(&names, intern!(py, "constant_memory"))?;
        let previous = is_constant.then(|| number(&names, intern!(py, "previous_row")));
        Some(Self {
            library,
            sheet,
            class,
            table: Some(table(&names)?),
            limits: None,
            previous: match previous {
                Some(previous) => Some(previous?),
                None => None,
            },
            strings: None,
            names,
            checked: [false; Kind::COUNT],
        })
    }

    /// Stores a value and gives the answer of `write()`. Gives nothing if the original code has to do it.
    pub fn put(&mut self, row: i64, column: i64, value: Value<'_, 'py>) -> PyResult<Option<i64>> {
        let kind = match value.kind {
            Kind::Any => self.kind(value.token),
            kind => self.checked_kind(kind, value.token),
        };
        let Some(kind) = kind.filter(|kind| self.is_unchanged(*kind)) else {
            return Ok(None);
        };
        let is_text =
            matches!(value.kind, Kind::Any) && value.token.is_exact_instance_of::<PyString>();
        if is_text && !self.is_unchanged(Kind::String) {
            return Ok(None);
        }
        if self.table.is_none() || (value.result.is_some() && kind != Kind::Formula) {
            return Ok(None);
        }
        let format = value.format.filter(|format| !format.is_none());
        if kind == Kind::Blank && format.is_none() {
            return Ok(Some(0));
        }
        let is_shared = kind == Kind::String && self.previous.is_none();
        if is_shared && self.strings.is_none() {
            self.strings = Strings::new(&self.names, &self.library.strings);
        }
        let Some(mut cell) = self
            .cell(kind, value)?
            .filter(|_| !is_shared || self.strings.is_some())
        else {
            return Ok(None);
        };
        match self.enter(row, column)? {
            Some(true) => (),
            Some(false) => return Ok(Some(-1)),
            None => return Ok(None),
        }
        if let Some(strings) = self.strings.as_mut().filter(|_| is_shared) {
            cell = strings.index(value.token)?;
        }
        let default = if kind == Kind::Datetime && format.is_none() {
            let default = self
                .names
                .get_item(intern!(self.names.py(), "default_date_format"))?;
            default.filter(|format| !format.is_none())
        } else {
            None
        };
        self.set(row, column, cell, format.or(default.as_ref()))?;
        Ok(Some(0))
    }

    fn set(
        &self,
        row: i64,
        column: i64,
        cell: Cell,
        format: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<()> {
        let py = self.sheet.py();
        let Some(table) = &self.table else {
            let format = format.map(|format| format.clone().unbind());
            let cell = self.library.cells.make(py, &cell, format.as_ref())?;
            let table = self.sheet.getattr(intern!(py, "table"))?;
            return table.get_item(row)?.set_item(column, cell);
        };
        let mut table = table.try_borrow_mut()?;
        let format = table.format(format);
        table.set(
            row,
            Slot {
                column,
                format,
                cell,
            },
        );
        Ok(())
    }

    /// The kind of value that `write()` finds.
    fn kind(&self, token: &Bound<'py, PyAny>) -> Option<Kind> {
        let py = token.py();
        let handlers = self.names.get_item(intern!(py, "write_handlers")).ok()??;
        if !handlers
            .cast_exact::<PyDict>()
            .is_ok_and(|handlers| handlers.is_empty())
        {
            return None;
        }
        if let Ok(text) = token.cast_exact::<PyString>() {
            return self.text_kind(&text.to_cow().ok()?);
        }
        if token.is_none() {
            return Some(Kind::Blank);
        }
        [Kind::Number, Kind::Boolean, Kind::Datetime]
            .into_iter()
            .find_map(|kind| self.checked_kind(kind, token))
    }

    fn text_kind(&self, text: &str) -> Option<Kind> {
        let py = self.names.py();
        if text.is_empty() {
            return Some(Kind::Blank);
        }
        let is_formula = text.starts_with('=') || text.starts_with("{=");
        if is_formula && is_true(&self.names, intern!(py, "strings_to_formulas"))? {
            return text.starts_with('=').then_some(Kind::Formula);
        }
        let is_link = text.contains(':') && LINKS.iter().any(|link| text.starts_with(link));
        if is_link || is_true(&self.names, intern!(py, "strings_to_numbers"))? {
            return None;
        }
        let is_short = text.len() <= LONGEST || text.chars().count() <= LONGEST;
        is_short.then_some(Kind::String)
    }

    /// Whether Rust can store a value of this kind.
    fn checked_kind(&self, kind: Kind, token: &Bound<'py, PyAny>) -> Option<Kind> {
        let is_usual = match kind {
            Kind::Number => match token.cast::<PyFloat>() {
                Ok(number) => number.value().is_finite(),
                Err(_) => integer(token).is_some(),
            },
            Kind::String => {
                let text = token.cast_exact::<PyString>().ok()?;
                text.len().is_ok_and(|length| length <= LONGEST)
            }
            Kind::Formula => token.is_exact_instance_of::<PyString>(),
            Kind::Boolean => token.is_exact_instance_of::<PyBool>(),
            Kind::Datetime => self.library.date_class(token).is_some(),
            Kind::Blank => true,
            Kind::Any => false,
        };
        is_usual.then_some(kind)
    }

    /// Whether `write()` is as it was.
    pub fn is_write_unchanged(&self) -> bool {
        self.library.can_store(Kind::Any, &self.class, &self.names)
    }

    fn is_unchanged(&mut self, kind: Kind) -> bool {
        let Some(checked) = self.checked.get_mut(kind.number()) else {
            return false;
        };
        if !*checked {
            *checked = self.library.can_store(kind, &self.class, &self.names);
        }
        *checked
    }

    /// What the cell will have. Shared strings get their number later.
    fn cell(&self, kind: Kind, value: Value<'_, 'py>) -> PyResult<Option<Cell>> {
        let token = value.token;
        Ok(match kind {
            Kind::Number => Some(match (integer(token), token.cast_exact::<PyFloat>()) {
                (Some(number), _) => Cell::Integer(number),
                (None, Ok(number)) => Cell::Float(number.value()),
                (None, Err(_)) => Cell::Number(token.clone().unbind()),
            }),
            Kind::String => Some(Cell::Text(token.clone().unbind())),
            Kind::Formula => self.formula(token).map(|formula| {
                let result = value.result.map(|result| result.clone().unbind());
                Cell::Formula(Box::new((formula, result)))
            }),
            Kind::Datetime => self.date(token)?.map(Cell::Date),
            Kind::Boolean => Some(Cell::Boolean(token.is_truthy()?.into())),
            Kind::Blank => Some(Cell::Blank),
            Kind::Any => None,
        })
    }

    fn formula(&self, token: &Bound<'py, PyAny>) -> Option<String> {
        let text = token.cast_exact::<PyString>().ok()?.to_cow().ok()?;
        plain(&text, self.library.functions.bind(token.py())).map(str::to_owned)
    }

    fn date(&self, token: &Bound<'py, PyAny>) -> PyResult<Option<f64>> {
        let Some(has_time) = self.library.date_class(token) else {
            return Ok(None);
        };
        let Some(is_1904) = is_true(&self.names, intern!(token.py(), "date_1904")) else {
            return Ok(None);
        };
        date::number(token, has_time, is_1904)
    }

    /// Does what `_check_dimensions` does, and writes the row before if it is complete.
    fn enter(&mut self, row: i64, column: i64) -> PyResult<Option<bool>> {
        let is_known = self.limits.is_some_and(|[top, bottom, left, right]| {
            (top..=bottom).contains(&row) && (left..=right).contains(&column)
        });
        if !is_known {
            let (Some(rows), Some(columns)) = (
                number(&self.names, intern!(self.names.py(), "xls_rowmax")),
                number(&self.names, intern!(self.names.py(), "xls_colmax")),
            ) else {
                return Ok(None);
            };
            if !(0..rows).contains(&row) || !(0..columns).contains(&column) {
                return Ok(Some(false));
            }
        }
        if self.previous.is_some_and(|previous| row < previous) {
            return Ok(Some(false));
        }
        if !is_known {
            let Some(limits) = self.grow(row, column)? else {
                return Ok(None);
            };
            self.limits = Some(limits);
        }
        if self.previous.is_some_and(|previous| row > previous) {
            let py = self.sheet.py();
            self.sheet
                .call_method1(intern!(py, "_write_single_row"), (row,))?;
            self.previous = number(&self.names, intern!(py, "previous_row"));
            self.checked = [false; Kind::COUNT];
            self.limits = None;
            self.table = table(&self.names);
        }
        Ok(Some(true))
    }

    /// Makes the dimensions of the sheet large enough for a cell.
    fn grow(&self, row: i64, column: i64) -> PyResult<Option<Limits>> {
        let py = self.names.py();
        let places = [
            (intern!(py, "dim_rowmin"), row),
            (intern!(py, "dim_rowmax"), row),
            (intern!(py, "dim_colmin"), column),
            (intern!(py, "dim_colmax"), column),
        ];
        let mut limits = [0; 4];
        let mut is_changed = [false; 4];
        for (number, ((name, value), limit)) in places.iter().zip(&mut limits).enumerate() {
            let known = self.names.get_item(name)?;
            let known = known.filter(|known| !known.is_none());
            let old = known.as_ref().and_then(integer);
            *limit = match old {
                Some(old) if number % 2 == 0 => old.min(*value),
                Some(old) => old.max(*value),
                None if known.is_none() => *value,
                None => return Ok(None),
            };
            if let Some(is_changed) = is_changed.get_mut(number) {
                *is_changed = old != Some(*limit);
            }
        }
        for (((name, _), limit), is_changed) in places.iter().zip(limits).zip(is_changed) {
            if is_changed {
                self.names.set_item(name, limit)?;
            }
        }
        Ok(Some(limits))
    }
}
