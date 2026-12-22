//! The arguments of `tabulate`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyList, PyString, PyTuple};

use crate::align::{Align, RowAlign};
use crate::cell::Text;
use crate::stop::{Outcome, Stop};

/// One value for all columns, or one for each of the first columns.
pub enum PerColumn<T> {
    /// For all columns.
    Same(T),
    /// For the first columns.
    Each(Vec<T>),
}

impl<T> PerColumn<T> {
    /// The value for a column, if there is one.
    pub fn get(&self, column: usize) -> Option<&T> {
        match self {
            Self::Same(value) => Some(value),
            Self::Each(values) => values.get(column),
        }
    }
}

/// The columns in which numbers are read.
pub enum Numbers {
    /// All or none of them.
    All(bool),
    /// All but these, counted from the end if negative.
    Except(Vec<isize>),
}

impl Numbers {
    /// Tells for each column whether to read numbers.
    pub fn expand(&self, columns: usize) -> Outcome<Vec<bool>> {
        match self {
            Self::All(all) => Ok(vec![*all; columns]),
            Self::Except(skipped) => {
                let mut expanded = vec![true; columns];
                for &index in skipped {
                    let index = if index < 0 {
                        columns.checked_add_signed(index)
                    } else {
                        usize::try_from(index).ok()
                    };
                    let column = index.and_then(|index| expanded.get_mut(index));
                    *column.ok_or(Stop::LeaveToPython)? = false;
                }
                Ok(expanded)
            }
        }
    }
}

/// The width of columns before their texts are wrapped.
pub type Widths = Option<PerColumn<Option<usize>>>;

/// How texts are wrapped.
pub struct Wrapping<'py> {
    /// The widths of the columns.
    pub columns: Widths,
    /// The widths of the headers.
    pub headers: Widths,
    /// Whether to break long words, and whether to break words at hyphens.
    pub breaks: (bool, bool),
    /// The text for `None`, as the caller gave it.
    pub missing: Bound<'py, PyAny>,
}

/// All arguments that say how the table looks.
pub struct Options<'py> {
    /// The name of the format, or a format.
    pub table_format: Bound<'py, PyAny>,
    /// Format specifications for floats.
    pub float_formats: PerColumn<Text>,
    /// Format specifications for whole numbers.
    pub int_formats: PerColumn<Text>,
    /// The alignment of numbers, and `None` for the default.
    pub numbers: Option<Align>,
    /// The alignment of texts, and `None` for the default.
    pub texts: Option<Align>,
    /// The texts for `None`.
    pub missing: PerColumn<Text>,
    /// Where to read numbers.
    pub parsed: Numbers,
    /// The alignment of all columns.
    pub all_columns: Option<Align>,
    /// The alignment of single columns.
    pub columns: Vec<Align>,
    /// Whether spaces around texts stay.
    pub keeps_spaces: bool,
    /// The alignment of all headers.
    pub all_headers: Option<Align>,
    /// The alignment of single headers.
    pub headers: Vec<Align>,
    /// The alignment of rows.
    pub rows: PerColumn<RowAlign>,
    /// How to wrap texts.
    pub wrapping: Wrapping<'py>,
}

impl<'py> Options<'py> {
    /// Reads the arguments, unless there is one that only Python supports.
    pub fn read(values: &Bound<'py, PyTuple>) -> Outcome<Self> {
        let get = |index| values.get_item(index);
        Ok(Self {
            table_format: get(0)?,
            float_formats: texts(&get(1)?)?,
            int_formats: texts(&get(2)?)?,
            numbers: chosen_align(&get(3)?)?,
            texts: chosen_align(&get(4)?)?,
            missing: texts(&get(5)?)?,
            parsed: numbers(&get(6)?)?,
            all_columns: optional_align(&get(7)?)?,
            columns: aligns(&get(8)?)?,
            keeps_spaces: flag(&get(9)?)?,
            all_headers: optional_align(&get(11)?)?,
            headers: aligns(&get(12)?)?,
            rows: row_aligns(&get(13)?)?,
            wrapping: Wrapping {
                columns: widths(&get(10)?, true)?,
                headers: widths(&get(14)?, false)?,
                breaks: (flag(&get(15)?)?, flag(&get(16)?)?),
                missing: get(5)?,
            },
        })
    }
}

/// The items of a `list` or a `tuple`, but not of a subclass.
pub fn items<'py>(value: &Bound<'py, PyAny>) -> Outcome<Vec<Bound<'py, PyAny>>> {
    if let Ok(list) = value.cast_exact::<PyList>() {
        return Ok(list.iter().collect());
    }
    let tuple = value
        .cast_exact::<PyTuple>()
        .map_err(|_| Stop::LeaveToPython)?;
    Ok(tuple.iter().collect())
}

fn each<'py, T>(
    value: &Bound<'py, PyAny>,
    read: impl Fn(&Bound<'py, PyAny>) -> Outcome<T>,
) -> Outcome<Vec<T>> {
    items(value)?.iter().map(read).collect()
}

fn flag(value: &Bound<'_, PyAny>) -> Outcome<bool> {
    value
        .cast_exact::<PyBool>()
        .map(|flag| flag.is_true())
        .map_err(|_| Stop::LeaveToPython)
}

fn whole<'py, T: FromPyObjectOwned<'py>>(value: &Bound<'py, PyAny>) -> Outcome<T> {
    let number = value
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::LeaveToPython)?;
    number.extract().map_err(|_| Stop::LeaveToPython)
}

fn texts(value: &Bound<'_, PyAny>) -> Outcome<PerColumn<Text>> {
    if value.is_exact_instance_of::<PyString>() {
        return Text::read(value).map(PerColumn::Same);
    }
    each(value, Text::read).map(PerColumn::Each)
}

/// Reads an alignment that has a default.
fn chosen_align(value: &Bound<'_, PyAny>) -> Outcome<Option<Align>> {
    if value.is_exact_instance_of::<PyString>() && &*Text::read(value)? == "default" {
        return Ok(None);
    }
    Align::read(value).map(Some)
}

fn optional_align(value: &Bound<'_, PyAny>) -> Outcome<Option<Align>> {
    if value.is_none() {
        Ok(None)
    } else {
        Align::read(value).map(Some)
    }
}

fn aligns(value: &Bound<'_, PyAny>) -> Outcome<Vec<Align>> {
    if value.is_none() {
        Ok(Vec::new())
    } else {
        each(value, Align::read)
    }
}

fn numbers(value: &Bound<'_, PyAny>) -> Outcome<Numbers> {
    if let Ok(disabled) = flag(value) {
        return Ok(Numbers::All(!disabled));
    }
    each(value, whole).map(Numbers::Except)
}

fn row_aligns(value: &Bound<'_, PyAny>) -> Outcome<PerColumn<RowAlign>> {
    if value.is_none() || value.is_exact_instance_of::<PyString>() {
        return RowAlign::read(value).map(PerColumn::Same);
    }
    if !value.is_exact_instance_of::<PyList>() {
        return Err(Stop::LeaveToPython);
    }
    each(value, RowAlign::read).map(PerColumn::Each)
}

fn width(value: &Bound<'_, PyAny>) -> Outcome<Option<usize>> {
    if value.is_none() {
        return Ok(None);
    }
    let width: usize = whole(value)?;
    if width == 0 {
        Err(Stop::LeaveToPython)
    } else {
        Ok(Some(width))
    }
}

fn widths(value: &Bound<'_, PyAny>, allows_tuple: bool) -> Outcome<Widths> {
    if value.is_none() {
        return Ok(None);
    }
    if value.is_exact_instance_of::<PyInt>() {
        return width(value).map(PerColumn::Same).map(Some);
    }
    if value.is_exact_instance_of::<PyTuple>() && !allows_tuple {
        return Err(Stop::LeaveToPython);
    }
    each(value, width).map(PerColumn::Each).map(Some)
}
