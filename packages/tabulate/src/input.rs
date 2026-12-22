//! Rows and headers from the usual Python containers.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple};

use crate::cell::{Cell, Text};
use crate::options::items;
use crate::stop::{Outcome, Stop};

/// The values of a row.
pub type Row<'py> = Vec<Cell<'py>>;

/// What goes into the table.
pub struct Input<'py> {
    /// The rows without the separating lines.
    pub rows: Vec<Row<'py>>,
    /// The places of the separating lines among all rows.
    pub separators: Vec<usize>,
    /// The texts above the columns.
    pub headers: Vec<Text>,
    /// How many empty headers were added in front.
    pub added_headers: usize,
}

enum Headers {
    Given(Vec<Text>),
    Keys,
    FirstRow,
}

/// The rows, and the headers if the argument asks for keys.
type Table<'py> = (Vec<Row<'py>>, Option<Vec<Text>>);

impl<'py> Input<'py> {
    /// Reads the arguments of `tabulate`.
    pub fn read(
        data: &Bound<'py, PyAny>,
        headers: &Bound<'py, PyAny>,
        show_index: &Bound<'py, PyAny>,
    ) -> Outcome<Self> {
        let shows_index = read_show_index(show_index)?;
        let headers = read_headers(headers)?;
        let (mut rows, keys) = match data.cast_exact::<PyDict>() {
            Ok(columns) => read_columns(columns, &headers)?,
            Err(_) => read_rows(&items(data)?, &headers)?,
        };
        let headers = match headers {
            Headers::Given(headers) => headers,
            Headers::Keys => keys.unwrap_or_default(),
            Headers::FirstRow if rows.is_empty() => Vec::new(),
            Headers::FirstRow => header_texts(&rows.remove(0))?,
        };
        let first_length = rows.first().map_or(0, |row| match row.is_separator() {
            true if shows_index => 1,
            _ => row.len() + usize::from(shows_index),
        });
        let mut input = Self {
            rows,
            separators: Vec::new(),
            headers,
            added_headers: 0,
        };
        input.take_separators();
        if shows_index {
            input.number_rows();
        }
        input.fill_headers(first_length);
        Ok(input)
    }

    /// Reads the results of `_normalize_tabular_data`.
    pub fn read_normalized(
        rows: &Bound<'py, PyAny>,
        headers: &Bound<'py, PyAny>,
        added_headers: usize,
    ) -> Outcome<Self> {
        let rows = rows
            .cast_exact::<PyList>()
            .map_err(|_| Stop::LeaveToPython)?;
        let rows = rows
            .iter()
            .map(|row| read_row(&row))
            .collect::<Outcome<_>>()?;
        let headers = items(headers)?
            .iter()
            .map(Text::read)
            .collect::<Outcome<_>>()?;
        let mut input = Self {
            rows,
            separators: Vec::new(),
            headers,
            added_headers,
        };
        input.take_separators();
        Ok(input)
    }

    fn take_separators(&mut self) {
        let mut index = 0;
        let separators = &mut self.separators;
        self.rows.retain(|row| {
            let is_separator = row.is_separator();
            if is_separator {
                separators.push(index);
            }
            index += 1;
            !is_separator
        });
    }

    fn number_rows(&mut self) {
        for (row, number) in self.rows.iter_mut().zip(0..) {
            row.insert(0, Cell::Int(number));
        }
    }

    fn fill_headers(&mut self, columns: usize) {
        if !self.headers.is_empty() {
            self.added_headers = columns.saturating_sub(self.headers.len());
            let added =
                std::iter::repeat_with(|| Text::Owned(String::new())).take(self.added_headers);
            self.headers.splice(0..0, added);
        }
    }
}

trait MaybeSeparator {
    fn is_separator(&self) -> bool;
}

impl MaybeSeparator for Row<'_> {
    fn is_separator(&self) -> bool {
        self.iter().take(2).any(Cell::is_separator)
    }
}

fn read_show_index(value: &Bound<'_, PyAny>) -> Outcome<bool> {
    if value.is_none() {
        return Ok(false);
    }
    if let Ok(flag) = value.cast_exact::<PyBool>() {
        return Ok(flag.is_true());
    }
    match &*Text::read(value)? {
        "default" | "never" => Ok(false),
        "always" => Ok(true),
        _ => Err(Stop::LeaveToPython),
    }
}

fn read_headers(value: &Bound<'_, PyAny>) -> Outcome<Headers> {
    if value.is_exact_instance_of::<PyString>() {
        return match &*Text::read(value)? {
            "keys" => Ok(Headers::Keys),
            "firstrow" => Ok(Headers::FirstRow),
            _ => Err(Stop::LeaveToPython),
        };
    }
    items(value)?
        .iter()
        .map(header_text)
        .collect::<Outcome<_>>()
        .map(Headers::Given)
}

fn header_text(value: &Bound<'_, PyAny>) -> Outcome<Text> {
    match Cell::read(value.clone())? {
        Cell::Text(text) => Ok(text),
        cell => cell.text().map(Text::Owned).ok_or(Stop::LeaveToPython),
    }
}

fn header_texts(row: &Row<'_>) -> Outcome<Vec<Text>> {
    row.iter()
        .map(|cell| cell.text().map(Text::Owned).ok_or(Stop::LeaveToPython))
        .collect()
}

/// Reads a `list`, a `tuple` or a text that asks for a line.
fn read_row<'py>(row: &Bound<'py, PyAny>) -> Outcome<Row<'py>> {
    if let Ok(list) = row.cast_exact::<PyList>() {
        return list.iter().map(Cell::read).collect();
    }
    if let Ok(tuple) = row.cast_exact::<PyTuple>() {
        return tuple.iter().map(Cell::read).collect();
    }
    let text = Text::read(row)?;
    if text.len() == 1 && text.is_separator() {
        Ok(vec![Cell::Text(text)])
    } else {
        Err(Stop::LeaveToPython)
    }
}

fn read_rows<'py>(data: &[Bound<'py, PyAny>], headers: &Headers) -> Outcome<Table<'py>> {
    let Some(first) = data.first() else {
        return Ok((Vec::new(), None));
    };
    if first.is_exact_instance_of::<PyDict>() {
        return read_dicts(data, headers);
    }
    if first.is_exact_instance_of::<PyString>() {
        return Err(Stop::LeaveToPython);
    }
    let rows = data.iter().map(read_row).collect::<Outcome<Vec<_>>>()?;
    let keys = match (headers, rows.first()) {
        (Headers::Keys, Some(row)) => Some(
            (0..row.len())
                .map(|index| Text::Owned(index.to_string()))
                .collect(),
        ),
        _ => None,
    };
    Ok((rows, keys))
}

fn read_dicts<'py>(data: &[Bound<'py, PyAny>], headers: &Headers) -> Outcome<Table<'py>> {
    let is_supported = match headers {
        Headers::Keys => true,
        Headers::Given(headers) => headers.is_empty(),
        Headers::FirstRow => false,
    };
    if !is_supported {
        return Err(Stop::LeaveToPython);
    }
    let dicts = data
        .iter()
        .map(|row| row.cast_exact::<PyDict>().map_err(|_| Stop::LeaveToPython));
    let dicts = dicts.collect::<Outcome<Vec<_>>>()?;
    let keys = unique_keys(&dicts)?;
    let rows = dicts
        .iter()
        .map(|dict| read_dict(dict, &keys))
        .collect::<Outcome<_>>()?;
    Ok((
        rows,
        Some(keys.iter().map(header_text).collect::<Outcome<_>>()?),
    ))
}

fn unique_keys<'py>(dicts: &[&Bound<'py, PyDict>]) -> Outcome<Vec<Bound<'py, PyAny>>> {
    let Some(first) = dicts.first() else {
        return Ok(Vec::new());
    };
    let known = PyDict::new(first.py());
    let mut keys: Vec<Bound<'py, PyAny>> = Vec::with_capacity(first.len());
    for dict in dicts {
        if dict.len() == keys.len()
            && dict
                .iter()
                .zip(&keys)
                .all(|((key, _), known)| key.is(known))
        {
            continue;
        }
        for (key, _) in dict.iter() {
            if !key.is_exact_instance_of::<PyString>() {
                return Err(Stop::LeaveToPython);
            }
            if !known.contains(&key)? {
                known.set_item(&key, true)?;
                keys.push(key);
            }
        }
    }
    Ok(keys)
}

fn read_dict<'py>(dict: &Bound<'py, PyDict>, keys: &[Bound<'py, PyAny>]) -> Outcome<Row<'py>> {
    if dict.len() == keys.len() && dict.iter().zip(keys).all(|((key, _), known)| key.is(known)) {
        return dict.iter().map(|(_, value)| Cell::read(value)).collect();
    }
    keys.iter()
        .map(|key| dict.get_item(key)?.map_or(Ok(Cell::Missing), Cell::read))
        .collect()
}

/// Reads a `dict` of columns.
fn read_columns<'py>(columns: &Bound<'py, PyDict>, headers: &Headers) -> Outcome<Table<'py>> {
    let keys = match headers {
        Headers::Keys => {
            let keys = columns.call_method0(intern!(columns.py(), "keys"))?;
            Some(
                keys.try_iter()?
                    .map(|key| header_text(&key?))
                    .collect::<Outcome<_>>()?,
            )
        }
        _ => None,
    };
    let columns = columns
        .iter()
        .map(|(_, column)| items(&column))
        .collect::<Outcome<Vec<_>>>()?;
    let count = columns.iter().map(Vec::len).max().unwrap_or(0);
    let read = |row: usize| {
        let cells = columns.iter().map(|column| {
            column
                .get(row)
                .cloned()
                .map_or(Ok(Cell::Missing), Cell::read)
        });
        cells.collect::<Outcome<Row<'py>>>()
    };
    Ok(((0..count).map(read).collect::<Outcome<_>>()?, keys))
}
