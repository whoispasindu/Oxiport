//! What Python can call.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::autofit;
use crate::cell::{Cells, Kind, integer};
use crate::guard::Watch;
use crate::name;
use crate::sheet::Sheet;
use crate::store::{Open, Value};
use crate::strings;
use crate::table::{Row, Slot, Table};

/// The classes and functions of the library.
#[pyclass(frozen, module = "oxiport_xlsxwriter._core")]
#[derive(Debug)]
pub struct Library {
    /// `Worksheet`
    sheet: Py<PyAny>,
    /// `SharedStringTable`
    pub strings: Py<PyAny>,
    pub cells: Cells,
    /// `datetime.date` and `datetime.datetime`
    dates: [Py<PyAny>; 2],
    /// `FUTURE_FUNCTIONS`
    pub functions: Py<PyDict>,
    /// For each kind of value.
    stores: Vec<Watch>,
    /// `CHAR_WIDTHS`
    widths: Py<PyDict>,
    reads_names: Watch,
    reads_widths: Watch,
    writes_rows: Watch,
    writes_strings: Watch,
}

impl Library {
    /// Whether a class is `Worksheet` or takes over how it handles attributes.
    pub fn is_sheet(&self, class: &Bound<'_, PyAny>) -> bool {
        let sheet = self.sheet.bind(class.py());
        class.is(sheet)
            || ["__getattribute__", "__setattr__"].iter().all(|name| {
                let known = sheet.getattr(*name);
                known.is_ok_and(|known| class.getattr(*name).is_ok_and(|now| now.is(&known)))
            })
    }

    /// Whether a date has a time, if it has one of the two usual classes.
    pub fn date_class(&self, date: &Bound<'_, PyAny>) -> Option<bool> {
        let own = date.get_type_ptr().cast();
        let position = self.dates.iter().position(|class| class.as_ptr() == own)?;
        Some(position == 1)
    }

    /// Whether the methods for a kind of value are as they were.
    pub fn can_store(&self, kind: Kind, class: &Bound<'_, PyAny>, own: &Bound<'_, PyDict>) -> bool {
        let watch = self.stores.get(kind.number());
        watch.is_some_and(|watch| watch.is_unchanged(class, own))
    }

    /// The row and column at the start of the arguments, and how many arguments they are.
    fn place(
        &self,
        sheet: &Bound<'_, PyAny>,
        arguments: &Bound<'_, PyTuple>,
    ) -> Option<(i64, i64, usize)> {
        let first = arguments.get_item(0).ok()?;
        if let Ok(name) = first.cast_exact::<PyString>() {
            let (row, column) = name::read(&name.to_cow().ok()?)?;
            let class = sheet.get_type().into_any();
            let own = PyDict::new(sheet.py());
            let is_same = self.reads_names.is_unchanged(&class, &own);
            return is_same.then_some((row, column, 1));
        }
        let second = arguments.get_item(1).ok()?;
        Some((integer(&first)?, integer(&second)?, 2))
    }
}

fn own_names<'py>(object: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let names = object.getattr(intern!(object.py(), "__dict__"))?;
    Ok(names.cast_into::<PyDict>()?)
}

#[pymethods]
impl Library {
    /// Takes the names in `worksheet`, `sharedstrings`, `xmlwriter` and `utility`, the class `Format`, and classes of files.
    #[new]
    fn new(
        worksheet: &Bound<'_, PyDict>,
        sharedstrings: &Bound<'_, PyDict>,
        xmlwriter: &Bound<'_, PyDict>,
        utility: &Bound<'_, PyDict>,
        format: &Bound<'_, PyAny>,
        files: Vec<Py<PyAny>>,
    ) -> PyResult<Self> {
        let py = worksheet.py();
        let name = |name| worksheet.as_any().get_item(name);
        let sheet = name("Worksheet")?;
        let table = sharedstrings.as_any().get_item("SharedStringTable")?;
        let writer = sharedstrings.as_any().get_item("SharedStrings")?;
        let stores = Kind::ALL
            .into_iter()
            .map(|kind| {
                let method = kind.names().0;
                let watch = |other| Watch::new(&sheet, &[method, "_check_dimensions", other]);
                match kind {
                    Kind::String => watch("_write_token_as_string")?
                        .class(&table, &["_get_shared_string_index"]),
                    Kind::Formula => {
                        let names = [
                            "_has_dynamic_function",
                            "FUTURE_FUNCTIONS",
                            "RE_FUNCTION_NAME",
                        ];
                        watch("_prepare_formula")?.module(worksheet, &names)
                    }
                    Kind::Datetime => watch("_convert_date_time")?
                        .module(worksheet, &["_datetime_to_excel_datetime"]),
                    _ => Watch::new(&sheet, &[method, "_check_dimensions"]),
                }
            })
            .collect::<PyResult<_>>()?;
        let datetime = name("datetime")?;
        let escapes = ["re_control_chars_1", "re_control_chars_2", "xml_escapes"];
        Ok(Self {
            reads_names: Watch::new(&sheet, &[])?.module(worksheet, &["xl_cell_to_rowcol"])?,
            reads_widths: Watch::new(&sheet, &[])?
                .module(worksheet, &["xl_pixel_width"])?
                .module(utility, &["CHAR_WIDTHS"])?,
            widths: utility
                .as_any()
                .get_item("CHAR_WIDTHS")?
                .cast_into::<PyDict>()?
                .unbind(),
            writes_rows: Watch::new(&sheet, &ROW_METHODS)?
                .module(worksheet, &ROW_NAMES)?
                .module(xmlwriter, &escapes)?
                .class(format, &["_get_xf_index"])?,
            writes_strings: Watch::new(&writer, &STRING_METHODS)?
                .module(sharedstrings, &["_preserve_whitespace"])?
                .module(xmlwriter, &escapes)?,
            stores,
            cells: Cells {
                classes: Kind::ALL
                    .into_iter()
                    .map(|kind| Ok(name(kind.names().1)?.unbind()))
                    .collect::<PyResult<_>>()?,
                new: py.get_type::<PyTuple>().getattr("__new__")?.unbind(),
                format: format.clone().unbind(),
                files,
            },
            dates: [
                datetime.getattr("date")?.unbind(),
                datetime.getattr("datetime")?.unbind(),
            ],
            functions: name("FUTURE_FUNCTIONS")?.cast_into::<PyDict>()?.unbind(),
            strings: table.unbind(),
            sheet: sheet.unbind(),
        })
    }

    /// Does what the methods `write()`, `write_number()` and so on do. `kind` is a number of `Kind`.
    fn write<'py>(
        &self,
        sheet: &Bound<'py, PyAny>,
        arguments: &Bound<'py, PyTuple>,
        kind: usize,
    ) -> PyResult<Option<i64>> {
        let Some((row, column, start)) = self.place(sheet, arguments) else {
            return Ok(None);
        };
        let count = arguments.len() - start;
        let (Some(kind), 1..=3) = (Kind::ALL.get(kind), count) else {
            return Ok(None);
        };
        let token = arguments.get_item(start)?;
        let format = (count > 1)
            .then(|| arguments.get_item(start + 1))
            .transpose()?;
        let result = (count > 2)
            .then(|| arguments.get_item(start + 2))
            .transpose()?;
        let Some(mut open) = Open::new(self, sheet) else {
            return Ok(None);
        };
        let value = Value {
            kind: *kind,
            token: &token,
            format: format.as_ref(),
            result: result.as_ref(),
        };
        if *kind == Kind::Any && !open.is_write_unchanged() {
            return Ok(None);
        }
        open.put(row, column, value)
    }

    /// Does what `write_row()` and `write_column()` do. Gives nothing if the original code has to do it.
    fn write_many<'py>(
        &self,
        sheet: &Bound<'py, PyAny>,
        row: &Bound<'py, PyAny>,
        column: &Bound<'py, PyAny>,
        data: &Bound<'py, PyAny>,
        format: &Bound<'py, PyAny>,
        is_row: bool,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = sheet.py();
        let (Some(mut row), Some(mut column)) = (integer(row), integer(column)) else {
            return Ok(None);
        };
        let is_plain =
            data.is_exact_instance_of::<PyList>() || data.is_exact_instance_of::<PyTuple>();
        let mut open = None;
        for (number, token) in data.try_iter()?.enumerate() {
            let token = token?;
            if number % 1024 == 1023 {
                open = None;
                py.detach(std::thread::yield_now);
                py.check_signals()?;
            }
            if !is_plain || open.is_none() {
                open = Open::new(self, sheet).filter(Open::is_write_unchanged);
            }
            let value = Value {
                kind: Kind::Any,
                token: &token,
                format: Some(format),
                result: None,
            };
            let done = match &mut open {
                Some(open) => open.put(row, column, value)?,
                None => None,
            };
            if let Some(error) = done {
                if error != 0 {
                    return Ok(Some(error.into_pyobject(py)?.into_any()));
                }
            } else {
                open = None;
                let error =
                    sheet.call_method1(intern!(py, "_write"), (row, column, &token, format))?;
                if error.is_truthy()? {
                    return Ok(Some(error));
                }
            }
            *(if is_row { &mut column } else { &mut row }) += 1;
        }
        Ok(Some(0_i64.into_pyobject(py)?.into_any()))
    }

    /// Does what `_write_rows()` does. Gives `false` if the original code has to do it.
    fn write_rows(&self, sheet: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = sheet.py();
        let names = own_names(sheet)?;
        let table = names.get_item(intern!(py, "table"))?;
        let (true, Some(table)) = (
            self.writes_rows.is_unchanged(&sheet.get_type(), &names),
            table,
        ) else {
            return Ok(false);
        };
        let Some(writer) = Sheet::new(sheet, &names, &self.cells)? else {
            return Ok(false);
        };
        let (first, last) = writer.rows;
        if let Ok(table) = table.cast::<Table>() {
            let mut cells = std::mem::take(&mut *table.try_borrow_mut()?);
            let done = writer.write(&cells);
            if matches!(done, Ok(true)) {
                cells.add_rows(first, last);
            }
            *table.try_borrow_mut()? = cells;
            return done;
        }
        let Ok(table) = table.cast::<PyDict>() else {
            return Ok(false);
        };
        let cells = Table::read(table, &self.cells);
        if !cells.map_or(Ok(false), |cells| writer.write(&cells))? {
            return Ok(false);
        }
        for row in first..=last {
            table.as_any().get_item(row)?;
        }
        Ok(true)
    }

    /// Does what `_write_single_row()` does. Gives `false` if the original code has to do it.
    fn write_single_row(
        &self,
        sheet: &Bound<'_, PyAny>,
        current: &Bound<'_, PyAny>,
    ) -> PyResult<bool> {
        let py = sheet.py();
        let names = own_names(sheet)?;
        let row = names.get_item(intern!(py, "previous_row"))?;
        let table = names.get_item(intern!(py, "table"))?;
        let (Some(row), Some(table)) = (row.as_ref().and_then(integer), table) else {
            return Ok(false);
        };
        let Ok(table) = table.cast::<Table>() else {
            return Ok(false);
        };
        if !self.writes_rows.is_unchanged(&sheet.get_type(), &names) {
            return Ok(false);
        }
        let Some(writer) = Sheet::new(sheet, &names, &self.cells)? else {
            return Ok(false);
        };
        let mut cells = std::mem::take(&mut *table.try_borrow_mut()?);
        let empty = Row::new(row);
        names.set_item(intern!(py, "previous_row"), current)?;
        let done = writer.write_single(cells.row(row).unwrap_or(&empty), &cells.formats);
        match done {
            Ok(true) => cells.clear(),
            Ok(false) => names.set_item(intern!(py, "previous_row"), row)?,
            Err(_) => (),
        }
        *table.try_borrow_mut()? = cells;
        done
    }

    /// Stores a cell that Python made. Gives `false` if there is only the dictionary for that.
    fn put(
        &self,
        table: &Bound<'_, PyAny>,
        row: &Bound<'_, PyAny>,
        column: &Bound<'_, PyAny>,
        cell: &Bound<'_, PyAny>,
    ) -> PyResult<bool> {
        let (Ok(table), Ok(row), Ok(column)) =
            (table.cast::<Table>(), row.extract(), column.extract())
        else {
            return Ok(false);
        };
        let (cell, format) = self.cells.read(cell);
        let mut table = table.try_borrow_mut()?;
        let format = table.format(format.as_ref());
        table.set(
            row,
            Slot {
                column,
                format,
                cell,
            },
        );
        Ok(true)
    }

    /// A table without cells.
    fn table(&self) -> Table {
        Table::default()
    }

    /// Puts all cells into a dictionary, or those between two rows and two columns.
    #[pyo3(signature = (table, dictionary, limits=None))]
    fn fill(
        &self,
        table: &Bound<'_, Table>,
        dictionary: &Bound<'_, PyAny>,
        limits: Option<[i64; 4]>,
    ) -> PyResult<()> {
        let table = table.try_borrow()?;
        let rows = match limits {
            Some([first, last, ..]) => table.between(first, last),
            None => table.rows.iter().collect(),
        };
        let columns = limits.map(|[_, _, first, last]| (first, last));
        table.fill(&rows, columns, dictionary, &self.cells)
    }

    /// The largest width in each column for `autofit()`. Gives nothing if the original code has to do it.
    fn widths<'py>(&self, sheet: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyDict>>> {
        let py = sheet.py();
        let names = own_names(sheet)?;
        let is_constant = sheet.getattr(intern!(py, "constant_memory"))?.is_truthy()?;
        if is_constant || !self.reads_widths.is_unchanged(&sheet.get_type(), &names) {
            return Ok(None);
        }
        let table = names.get_item(intern!(py, "table"))?;
        let Some(table) = table.and_then(|table| table.cast_into::<Table>().ok()) else {
            return Ok(None);
        };
        autofit::widths(&names, &*table.try_borrow()?, self.widths.bind(py))
    }

    /// Does what `_write_sst_strings()` does. Gives `false` if the original code has to do it.
    fn write_strings(&self, strings: &Bound<'_, PyAny>) -> PyResult<bool> {
        let names = own_names(strings)?;
        if !self
            .writes_strings
            .is_unchanged(&strings.get_type(), &names)
        {
            return Ok(false);
        }
        strings::write(strings, &names, &self.cells.files)
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        let watches = [
            &self.reads_names,
            &self.reads_widths,
            &self.writes_rows,
            &self.writes_strings,
        ];
        for watch in self.stores.iter().chain(watches) {
            watch.traverse(&visit)?;
        }
        let objects = [
            &self.sheet,
            &self.strings,
            &self.cells.new,
            &self.cells.format,
        ];
        let objects = objects
            .into_iter()
            .chain(&self.dates)
            .chain(&self.cells.classes);
        objects
            .chain(&self.cells.files)
            .try_for_each(|object| visit.call(object))?;
        visit.call(&self.widths)?;
        visit.call(&self.functions)
    }
}

const ROW_METHODS: [&str; 17] = [
    "_calculate_spans",
    "_write_row",
    "_write_empty_row",
    "_write_cell",
    "_write_cell_value",
    "_xml_start_tag",
    "_xml_start_tag_unencoded",
    "_xml_end_tag",
    "_xml_empty_tag",
    "_xml_data_element",
    "_xml_string_element",
    "_xml_number_element",
    "_xml_formula_element",
    "_xml_inline_string",
    "_escape_attributes",
    "_escape_data",
    "_escape_control_characters",
];
const ROW_NAMES: [&str; 4] = [
    "FORMULA_ERROR_CODES",
    "_get_formula_result_type",
    "_preserve_whitespace",
    "xl_rowcol_to_cell_fast",
];
const STRING_METHODS: [&str; 5] = [
    "_write_si",
    "_xml_rich_si_element",
    "_xml_si_element",
    "_escape_data",
    "_escape_control_characters",
];
