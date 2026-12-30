//! Notices when a program has changed something that the Rust code repeats.

use std::sync::atomic::{AtomicUsize, Ordering};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::{Found, Stop};

/// The names of a module or a class, and what they stood for when the library was loaded.
#[derive(Debug)]
struct Names {
    live: Py<PyAny>,
    saved: Py<PyAny>,
    /// How many names there are. A new one can hide a function of Python itself.
    count: AtomicUsize,
    /// The names that matter, with their values.
    wanted: Vec<(Py<PyString>, Py<PyAny>)>,
}

impl Names {
    fn new(live: &Bound<'_, PyAny>, wanted: &[&str]) -> PyResult<Self> {
        let py = live.py();
        let wanted = wanted
            .iter()
            .map(|name| {
                let name = PyString::intern(py, name);
                Ok((name.clone().unbind(), live.get_item(name)?.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.call_method0("copy")?.unbind(),
            count: AtomicUsize::new(live.len()?),
            wanted,
        })
    }

    fn functions(live: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = live.py();
        let func_type = py.import("types")?.getattr("FunctionType")?;
        let mut wanted = Vec::new();
        for entry in live.call_method0("items")?.try_iter()? {
            let pair = entry?;
            let key = pair.get_item(0)?;
            let value = pair.get_item(1)?;
            if value.is_instance(&func_type)?
                && let Ok(name) = key.cast_exact::<PyString>()
            {
                wanted.push((name.clone().unbind(), value.unbind()));
            }
        }
        Ok(Self {
            live: live.clone().unbind(),
            saved: live.call_method0("copy")?.unbind(),
            count: AtomicUsize::new(live.len()?),
            wanted,
        })
    }

    fn is_unchanged(&self, py: Python<'_>) -> PyResult<bool> {
        let live = self.live.bind(py);
        for (name, value) in &self.wanted {
            if !live.get_item(name)?.is(value) {
                return Ok(false);
            }
        }
        Ok(live.len()? == self.count.load(Ordering::Relaxed))
    }

    fn check(&self, is_same: &Bound<'_, PyAny>) -> Found<()> {
        let py = is_same.py();
        if matches!(self.is_unchanged(py), Ok(true)) {
            return Ok(());
        }
        if !is_same.call1((&self.live, &self.saved))?.is_truthy()? {
            return Err(Stop::NotMine);
        }
        self.count
            .store(self.live.bind(py).len()?, Ordering::Relaxed);
        Ok(())
    }

    fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.live)?;
        visit.call(&self.saved)?;
        for (_, value) in &self.wanted {
            visit.call(value)?;
        }
        Ok(())
    }
}

/// Save all opcode names because changing one can give an ignored record a meaning.
fn opcodes(sheet: &Bound<'_, PyAny>) -> PyResult<(Names, std::collections::HashSet<u16>)> {
    let keys = sheet
        .cast::<pyo3::types::PyDict>()?
        .keys()
        .extract::<Vec<String>>()?;
    let mut names = vec![
        "Sheet",
        "Rowinfo",
        "array",
        "unpack",
        "unpack_RK",
        "unpack_string",
        "unpack_unicode",
        "BIFF_FIRST_UNICODE",
        "BYTES_ORD",
        "BYTES_LITERAL",
        "UNICODE_LITERAL",
        "xrange",
        "bofcodes",
    ];
    let mut codes = sheet
        .get_item("bofcodes")?
        .extract::<Vec<u16>>()?
        .into_iter()
        .collect::<std::collections::HashSet<_>>();
    for name in &keys {
        if name.starts_with("XL_") {
            names.push(name);
            if let Ok(code) = sheet.get_item(name)?.extract::<u16>() {
                codes.insert(code);
            }
        }
    }
    Ok((Names::new(sheet, &names)?, codes))
}

const FORMAT_NAMES: &[&str] = &[
    "XF",
    "XFAlignment",
    "XFProtection",
    "XFBorder",
    "XFBackground",
    "upkbits",
    "upkbitsL",
    "unpack",
    "handle_xf",
];
const SST_NAMES: &[&str] = &[
    "unpack_SST_table",
    "unpack",
    "BYTES_ORD",
    "unicode",
    "UNICODE_LITERAL",
    "xrange",
];

/// Definitions used by the workbook readers.
#[derive(Debug)]
pub struct Guard {
    sst: Names,
    formats: Names,
    pub opcodes: std::collections::HashSet<u16>,
    cells: Vec<Names>,
    same: Py<PyAny>,
    pub sheet: Py<PyAny>,
    pub book: Py<PyAny>,
    pub array: Py<PyAny>,
    pub row_info: Py<PyAny>,
    pub mmap: Py<PyAny>,
    method: Py<PyAny>,
}

impl Guard {
    /// Remember the definitions at import time.
    pub fn new(
        book: &Bound<'_, PyAny>,
        sheet: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let biff = book.py().import("oxiport_xlrd.biffh")?;
        let sheet_type = sheet.get_item("Sheet")?;
        let book_type = book.get_item("Book")?;
        let row_info = sheet.get_item("Rowinfo")?;
        let (sheet_names, opcodes) = opcodes(sheet)?;
        let cells = vec![
            sheet_names,
            Names::new(book, &["Book", "unpack"])?,
            Names::new(
                &biff.dict(),
                &["unpack", "unicode", "BYTES_ORD", "UNICODE_LITERAL"],
            )?,
            Names::new(
                &sheet_type.getattr("__dict__")?,
                &[
                    "put_cell_ragged",
                    "put_cell_unragged",
                    "read",
                    "string_record_contents",
                ],
            )?,
            Names::new(&book_type.getattr("__dict__")?, &["get_record_parts"])?,
            Names::functions(&row_info.getattr("__dict__")?)?,
        ];
        Ok(Self {
            opcodes,
            formats: Names::new(
                &book.get_item("formatting")?.getattr("__dict__")?,
                FORMAT_NAMES,
            )?,
            sst: Names::new(book, SST_NAMES)?,
            cells,
            same: same.clone().unbind(),
            sheet: sheet_type.unbind(),
            book: book_type.unbind(),
            array: sheet.get_item("array")?.unbind(),
            row_info: row_info.unbind(),
            mmap: book.py().import("mmap")?.getattr("mmap")?.unbind(),
            method: book.py().import("types")?.getattr("MethodType")?.unbind(),
        })
    }

    pub fn check_format(&self, book: &Bound<'_, PyAny>) -> Found<()> {
        if !book.get_type().is(&self.book) {
            return Err(Stop::NotMine);
        }
        self.formats.check(self.same.bind(book.py()))
    }

    pub fn check_sst(&self, py: Python<'_>) -> Found<()> {
        self.sst.check(self.same.bind(py))
    }

    pub fn check_cells(&self, sheet: &Bound<'_, PyAny>, book: &Bound<'_, PyAny>) -> Found<()> {
        if !sheet.get_type().is(&self.sheet) || !book.get_type().is(&self.book) {
            return Err(Stop::NotMine);
        }
        for group in &self.cells {
            group.check(self.same.bind(sheet.py()))?;
        }
        Ok(())
    }

    pub fn method(
        &self,
        obj: &Bound<'_, PyAny>,
        method: &Bound<'_, PyAny>,
        name: &str,
    ) -> Found<()> {
        if !method.get_type().is(&self.method)
            || !method.getattr("__self__")?.is(obj)
            || !method
                .getattr("__func__")?
                .is(obj.get_type().getattr(name)?)
        {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    /// Show references to Python's cycle collector.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.formats.traverse(visit)?;
        self.sst.traverse(visit)?;
        for names in &self.cells {
            names.traverse(visit)?;
        }
        for value in [
            &self.same,
            &self.sheet,
            &self.book,
            &self.array,
            &self.row_info,
            &self.mmap,
            &self.method,
        ] {
            visit.call(value)?;
        }
        Ok(())
    }
}
