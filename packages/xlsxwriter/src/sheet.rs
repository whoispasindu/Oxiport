//! The rows and cells of a sheet as XML.

use std::borrow::Cow;
use std::collections::BTreeMap;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyInt, PyString};

use crate::cell::{Cell, Cells};
use crate::escape::{needs_preserve, push_data, push_string};
use crate::name::{push, push_integer};
use crate::number;
use crate::output::Output;
use crate::style::Styles;
use crate::table::{Row, Slot, Table};

/// So many rows share the attribute `spans`.
const BLOCK: i64 = 16;

/// A sheet that is being written.
pub struct Sheet<'a, 'py> {
    sheet: &'a Bound<'py, PyAny>,
    cells: &'a Cells,
    output: Output<'py>,
    styles: Styles<'a, 'py>,
    /// The first and last column.
    columns: (i64, i64),
    /// The first and last row.
    pub rows: (i64, i64),
    row_info: Bound<'py, PyDict>,
    col_info: Bound<'py, PyDict>,
    is_constant: bool,
    /// The end of the tag `<row>` if there is nothing special about a row.
    ending: Option<&'static str>,
}

impl<'a, 'py> Sheet<'a, 'py> {
    /// Gives nothing if something about the sheet is unusual.
    pub fn new(
        sheet: &'a Bound<'py, PyAny>,
        names: &'a Bound<'py, PyDict>,
        cells: &'a Cells,
    ) -> PyResult<Option<Self>> {
        let py = sheet.py();
        let dict = |name| {
            names
                .get_item(name)
                .map(|value| value?.cast_into_exact::<PyDict>().ok())
        };
        let (Some(row_info), Some(col_info), Some(output), Some(columns), Some(rows)) = (
            dict(intern!(py, "row_info"))?,
            dict(intern!(py, "col_info"))?,
            Output::new(names, &cells.files),
            range(names, intern!(py, "dim_colmin"), intern!(py, "dim_colmax"))?,
            range(names, intern!(py, "dim_rowmin"), intern!(py, "dim_rowmax"))?,
        ) else {
            return Ok(None);
        };
        let height = sheet.getattr(intern!(py, "default_row_height"))?;
        let is_usual = height.eq(sheet.getattr(intern!(py, "original_row_height"))?)?;
        let is_2010 = sheet.getattr(intern!(py, "excel_version"))?.eq(2010)?;
        Ok(Some(Self {
            sheet,
            cells,
            output,
            styles: Styles::new(&cells.format),
            columns,
            rows,
            row_info,
            col_info,
            is_constant: sheet.getattr(intern!(py, "constant_memory"))?.is_truthy()?,
            ending: is_usual.then_some(if is_2010 {
                " x14ac:dyDescent=\"0.25\">"
            } else {
                ">"
            }),
        }))
    }

    /// Writes all rows. Gives `false` if the original code has to do it.
    pub fn write(mut self, table: &Table) -> PyResult<bool> {
        let py = self.sheet.py();
        let Some(others) = self.other_rows()? else {
            return Ok(false);
        };
        let mut rows: Vec<_> = table
            .rows
            .iter()
            .filter(|row| !row.cells.is_empty())
            .collect();
        rows.sort_by_key(|row| row.number);
        let has_cells = |number: &i64| rows.binary_search_by_key(number, |row| row.number).is_ok();
        let empty = others.keys().filter(|number| !has_cells(number));
        let empty: Vec<_> = empty.map(|number| Row::new(*number)).collect();
        let mut rows: Vec<&Row> = rows.into_iter().chain(&empty).collect();
        rows.sort_by_key(|row| row.number);
        let (first, last) = self.rows;
        rows.retain(|row| (first..=last).contains(&row.number));
        let spans = PyDict::new(py);
        self.sheet.setattr(intern!(py, "row_spans"), &spans)?;
        for block in rows.chunk_by(|row, other| row.number / BLOCK == other.number / BLOCK) {
            let span = span_of(block, self.columns, &others);
            if let (Some(row), Some(span)) = (block.first(), &span) {
                spans.set_item(row.number / BLOCK, span)?;
            }
            for row in block {
                self.row(row, &table.formats, span.as_deref())?;
            }
        }
        self.output.flush()?;
        Ok(true)
    }

    /// Writes the row of the mode `constant_memory` that is complete. Gives `false` if the original code has to do it.
    pub fn write_single(mut self, row: &Row, formats: &[Py<PyAny>]) -> PyResult<bool> {
        let py = self.sheet.py();
        let is_empty = row.cells.is_empty();
        if is_empty && !self.row_info.contains(row.number)? {
            let comments = self.sheet.getattr(intern!(py, "comments"))?;
            return Ok(!comments.contains(row.number)?);
        }
        self.row(row, formats, None)?;
        self.output.flush()?;
        Ok(true)
    }

    /// The rows with other information than cells, and the first and last column of their comments.
    fn other_rows(&self) -> PyResult<Option<Others>> {
        let comments = self.sheet.getattr(intern!(self.sheet.py(), "comments"))?;
        let Ok(comments) = comments.cast::<PyDict>() else {
            return Ok(None);
        };
        let mut others = BTreeMap::new();
        for row in self.row_info.keys() {
            let Ok(row) = row.extract::<i64>() else {
                return Ok(None);
            };
            others.insert(row, None);
        }
        let (first, last) = self.columns;
        for (row, columns) in comments {
            let columns = columns.cast_into::<PyDict>().ok().and_then(|columns| {
                let columns = columns
                    .keys()
                    .iter()
                    .map(|column| column.extract::<i64>().ok());
                columns.collect::<Option<Vec<_>>>()
            });
            let (Ok(row), Some(mut columns)) = (row.extract::<i64>(), columns) else {
                return Ok(None);
            };
            columns.retain(|column| (first..=last).contains(column));
            let first = columns.iter().min().copied();
            others.insert(row, first.zip(columns.iter().max().copied()));
        }
        Ok(Some(others))
    }

    fn row(&mut self, row: &Row, formats: &[Py<PyAny>], span: Option<&str>) -> PyResult<()> {
        let py = self.sheet.py();
        let info = if self.row_info.is_empty() {
            None
        } else {
            self.row_info.get_item(row.number)?
        };
        if row.cells.is_empty() {
            self.output.flush()?;
            let name = intern!(py, "_write_empty_row");
            self.sheet.call_method1(name, (row.number, span, info))?;
            return Ok(());
        }
        let row_format = self.start(row.number, info.as_ref(), span)?;
        for slot in row.between(self.columns) {
            let format = formats.get(slot.format.wrapping_sub(1));
            let start = self.output.text.len();
            if !self.cell(row.number, slot, format, row_format.as_ref())? {
                self.output.text.truncate(start);
                self.output.flush()?;
                let cell = self.cells.make(py, &slot.cell, format)?;
                self.sheet
                    .call_method1(intern!(py, "_write_cell"), (row.number, slot.column, cell))?;
            }
        }
        self.output.text.push_str("</row>");
        self.output.flush_if_full()
    }

    /// Writes the tag `<row>`. Gives the format of the row.
    fn start(
        &mut self,
        row: i64,
        info: Option<&Bound<'py, PyAny>>,
        span: Option<&str>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = self.sheet.py();
        let (None, Some(ending)) = (info, self.ending) else {
            self.output.flush()?;
            self.sheet
                .call_method1(intern!(py, "_write_row"), (row, span, info))?;
            let Some(info) = info else {
                return Ok(None);
            };
            let format = info.getattr(intern!(py, "row_format"))?;
            return Ok(format.is_truthy()?.then_some(format));
        };
        let text = &mut self.output.text;
        text.push_str("<row r=\"");
        push_integer(text, row + 1);
        text.push('"');
        if let Some(span) = span {
            text.push_str(" spans=\"");
            text.push_str(span);
            text.push('"');
        }
        text.push_str(ending);
        Ok(None)
    }

    /// Writes a cell. Gives `false` if the original code has to do it.
    fn cell(
        &mut self,
        row: i64,
        slot: &Slot,
        format: Option<&Py<PyAny>>,
        row_format: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<bool> {
        if matches!(slot.cell, Cell::Object(_)) {
            return Ok(false);
        }
        let py = self.sheet.py();
        self.output.text.push_str("<c r=\"");
        push(&mut self.output.text, row, slot.column);
        self.output.text.push('"');
        self.style(
            slot.column,
            format.map(|format| format.bind(py)),
            row_format,
        )?;
        let text = &mut self.output.text;
        match &slot.cell {
            Cell::Blank => {
                text.push_str("/>");
                return Ok(true);
            }
            Cell::Float(value) | Cell::Date(value) => {
                text.push_str("><v>");
                if !value.is_finite() {
                    return Ok(false);
                }
                number::push(text, *value);
            }
            Cell::Integer(value) => {
                text.push_str("><v>");
                #[expect(clippy::cast_precision_loss, reason = "Python does the same")]
                number::push(text, *value as f64);
            }
            Cell::Number(value) => {
                text.push_str("><v>");
                let format = py
                    .import(intern!(py, "builtins"))?
                    .getattr(intern!(py, "format"))?;
                text.push_str(
                    &format
                        .call1((value, intern!(py, ".16G")))?
                        .str()?
                        .to_cow()?,
                );
            }
            Cell::Shared(index) if !self.is_constant => {
                text.push_str(" t=\"s\"><v>");
                push_integer(text, *index);
            }
            Cell::Boolean(value) => {
                text.push_str(" t=\"b\"><v>");
                push_integer(text, *value);
            }
            Cell::Text(string) if self.is_constant => {
                return Ok(push_inline(text, string.bind(py)));
            }
            Cell::Formula(formula) => {
                let result = formula.1.as_ref().map(|result| result.bind(py));
                return push_formula(text, &formula.0, result);
            }
            Cell::Shared(_) | Cell::Text(_) | Cell::Object(_) => return Ok(false),
        }
        text.push_str("</v></c>");
        Ok(true)
    }

    /// Writes the number of the format that a cell, its row or its column has.
    fn style(
        &mut self,
        column: i64,
        format: Option<&Bound<'py, PyAny>>,
        row_format: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<()> {
        let text = &mut self.output.text;
        if let Some(format) = format
            && format.is_truthy()?
        {
            return self.styles.push(text, format);
        }
        if let Some(format) = row_format {
            return self.styles.push(text, format);
        }
        if self.col_info.is_empty() {
            return Ok(());
        }
        let Some(info) = self.col_info.get_item(column)? else {
            return Ok(());
        };
        let format = info.getattr(intern!(info.py(), "column_format"))?;
        if format.is_none() {
            return Ok(());
        }
        self.styles.push(text, &format)
    }
}

/// Rows with other information than cells, and the first and last column of their comments.
type Others = BTreeMap<i64, Option<(i64, i64)>>;

/// The attribute `spans` for a block of rows.
fn span_of(rows: &[&Row], columns: (i64, i64), others: &Others) -> Option<String> {
    let ends = rows.iter().flat_map(|row| {
        let comments = others.get(&row.number).copied().flatten();
        [row.ends(columns), comments]
    });
    let (first, last) = ends
        .flatten()
        .reduce(|(first, last), (other, end)| (first.min(other), last.max(end)))?;
    Some(format!("{}:{}", first + 1, last + 1))
}

/// Two numbers of a sheet if both are integers.
pub fn range(
    names: &Bound<'_, PyDict>,
    first: &Bound<'_, PyString>,
    last: &Bound<'_, PyString>,
) -> PyResult<Option<(i64, i64)>> {
    let number = |name| {
        names
            .get_item(name)
            .map(|value| value?.extract::<i64>().ok())
    };
    Ok(number(first)?.zip(number(last)?))
}

/// Writes a string into the cell itself.
fn push_inline(text: &mut String, string: &Bound<'_, PyAny>) -> bool {
    let string = string.cast_exact::<PyString>().ok();
    let Some(string) = string.and_then(|string| string.to_cow().ok()) else {
        return false;
    };
    text.push_str(" t=\"inlineStr\"><is><t>");
    let start = text.len();
    push_string(text, &string, false);
    if text.get(start..).is_some_and(needs_preserve) {
        text.insert_str(start - 1, " xml:space=\"preserve\"");
    }
    text.push_str("</t></is></c>");
    true
}

/// Writes a formula and its result.
fn push_formula(
    text: &mut String,
    formula: &str,
    result: Option<&Bound<'_, PyAny>>,
) -> PyResult<bool> {
    let Some(result) = result else {
        text.push_str("><f>");
        push_data(text, formula);
        text.push_str("</f><v>0</v></c>");
        return Ok(true);
    };
    let is_number =
        result.is_exact_instance_of::<PyInt>() || result.is_exact_instance_of::<PyFloat>();
    if !is_number && !result.is_exact_instance_of::<PyString>() {
        return Ok(false);
    }
    let Ok(result) = result.str()?.to_cow().map(Cow::into_owned) else {
        return Ok(false);
    };
    text.push_str(match (is_number, result.as_str()) {
        (true, _) | (false, "") => "",
        (false, result) if ERRORS.contains(&result) => " t=\"e\"",
        _ => " t=\"str\"",
    });
    text.push_str("><f>");
    push_data(text, formula);
    text.push_str("</f><v>");
    push_data(text, &result);
    text.push_str("</v></c>");
    Ok(true)
}

/// `FORMULA_ERROR_CODES`
const ERRORS: [&str; 8] = [
    "#DIV/0!",
    "#N/A",
    "#NAME?",
    "#NULL!",
    "#NUM!",
    "#REF!",
    "#VALUE!",
    "#GETTING_DATA",
];
