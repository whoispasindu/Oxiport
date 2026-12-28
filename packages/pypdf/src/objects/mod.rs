//! Read a complete array or dictionary entries using a growing BytesIO window.

pub mod header;
mod reader;
mod reference;

use crate::content::classes::{EncodingMode, encoding_mode};
use crate::library::{Library, convert::exact_usize};
use crate::stop::{Found, Stop, Watch};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use reader::{Options, Reader};

fn window<'py>(
    stream: &Bound<'py, PyAny>,
    options: &Options<'_, 'py>,
    budget: usize,
    entries: bool,
) -> Found<(Bound<'py, PyAny>, usize)> {
    let py = stream.py();
    let start = stream
        .call_method0(intern!(py, "tell"))?
        .extract::<usize>()?;
    let mut size = 1024usize;
    loop {
        let chunk = stream.call_method1(intern!(py, "read"), (size,))?;
        let data = chunk
            .cast_exact::<PyBytes>()
            .map_err(|_| Stop::NotMine)?
            .as_bytes();
        let mut reader = Reader {
            options,
            data,
            pos: 0,
            budget,
            watch: Watch::default(),
        };
        let result = if entries {
            reader.dictionary(1)
        } else {
            reader.array(1)
        };
        let pos = if result.is_ok() {
            start.checked_add(reader.pos).ok_or(Stop::NotMine)?
        } else {
            start
        };
        stream.call_method1(intern!(py, "seek"), (pos,))?;
        match result {
            Ok(obj) => return Ok((obj, reader.budget)),
            Err(Stop::NotMine)
                if data.len() == size
                    && data.len().saturating_sub(reader.pos) <= 1024.max(size / 4)
                    && size < (1 << 24) =>
            {
                size *= 4;
            }
            Err(stop) => return Err(stop),
        }
    }
}

impl Library {
    pub(crate) fn object<'py>(
        &self,
        stream: &Bound<'py, PyAny>,
        pdf: &Bound<'py, PyAny>,
        forced: &Bound<'py, PyAny>,
        budget: &Bound<'py, PyAny>,
        entries: bool,
    ) -> Found<Bound<'py, PyAny>> {
        let py = stream.py();
        if !stream.get_type().is(&self.bytes_io) {
            return Err(Stop::NotMine);
        }
        let attrs = stream.getattr(intern!(py, "__dict__"))?;
        if !attrs.cast_exact::<PyDict>().is_ok_and(|d| d.is_empty()) {
            return Err(Stop::NotMine);
        }
        self.guard.check_objects(py)?;
        let encoding = encoding_mode(Some(forced));
        if encoding == EncodingMode::Other {
            return Err(Stop::NotMine);
        }
        let remaining = intern!(py, "remaining_budget");
        let amount = if budget.is_none() {
            usize::MAX
        } else if budget.get_type().is(&self.content.budget) {
            exact_usize(&budget.getattr(remaining).map_err(|_| Stop::NotMine)?)?
        } else {
            return Err(Stop::NotMine);
        };
        let cfg = self.content.get_configuration.bind(py).call0()?;
        let options = Options {
            pdf,
            classes: &self.content,
            encoding,
            array: exact_usize(&cfg.getattr(intern!(py, "array_maximum_element_count"))?)?,
            dictionary: exact_usize(
                &cfg.getattr(intern!(py, "dictionary_maximum_element_count"))?,
            )?,
        };
        let (obj, left) = window(stream, &options, amount, entries)?;
        if amount != left && !budget.is_none() {
            budget.setattr(remaining, left)?
        }
        Ok(obj)
    }
}
