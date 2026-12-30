//! Display width measurement, text justification, and line wrapping via `wcwidth`.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::stop::{Found, Stop};
use crate::text;
use crate::types::{Align, Classes};

/// Measures text width and justifies/wraps lines, delegating non-ASCII text to `wcwidth`.
pub struct Ruler<'a, 'py> {
    py: Python<'py>,
    classes: &'a Classes,
    cache: HashMap<String, usize>,
}

impl<'a, 'py> Ruler<'a, 'py> {
    /// Creates a new ruler with an empty per-call width cache.
    pub fn new(py: Python<'py>, classes: &'a Classes) -> Self {
        Self {
            py,
            classes,
            cache: HashMap::new(),
        }
    }

    /// Display width of a single line (no `\n`).
    pub fn line_width(&mut self, line: &str) -> Found<usize> {
        if text::is_plain_ascii(line) {
            return Ok(line.len());
        }
        if let Some(&width) = self.cache.get(line) {
            return Ok(width);
        }
        let width_obj = self
            .classes
            .block_width
            .bind(self.py)
            .call1((line,))
            .map_err(|_| Stop::NotMine)?;
        let width = width_obj.extract::<usize>().map_err(|_| Stop::NotMine)?;
        self.cache.insert(line.to_owned(), width);
        Ok(width)
    }

    /// Maximum display width across all `\n`-separated lines of `block`.
    pub fn block_width(&mut self, block: &str) -> Found<usize> {
        let mut widest = 0;
        for line in block.split('\n') {
            widest = widest.max(self.line_width(line)?);
        }
        Ok(widest)
    }

    /// Appends `line` justified to `width` into `out`.
    pub fn justify_into(
        &self,
        out: &mut String,
        line: &str,
        width: usize,
        align: Align,
    ) -> Found<()> {
        if text::is_plain_ascii(line) {
            justify_ascii(out, line, width, align);
            return Ok(());
        }
        let func = match align {
            Align::Left => self.classes.wcwidth_ljust.bind(self.py),
            Align::Right => self.classes.wcwidth_rjust.bind(self.py),
            Align::Center => self.classes.wcwidth_center.bind(self.py),
        };
        let result = func.call1((line, width)).map_err(|_| Stop::NotMine)?;
        let s = result.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        out.push_str(&text::read(s)?);
        Ok(())
    }

    /// Wraps a single line using `wcwidth.wrap`, joining resulting lines with `\n`.
    pub fn wrap_line(&self, line: &str, width: usize, break_on_hyphens: bool) -> Found<String> {
        if width == 0 {
            return Err(Stop::NotMine);
        }
        let kwargs = PyDict::new(self.py);
        kwargs.set_item(pyo3::intern!(self.py, "break_on_hyphens"), break_on_hyphens)?;
        let wrapped = self
            .classes
            .wcwidth_wrap
            .bind(self.py)
            .call((line, width), Some(&kwargs))
            .map_err(|_| Stop::NotMine)?;
        let list = wrapped
            .cast_into_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?;
        let mut out = String::new();
        for (idx, item) in list.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            let s = item.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
            out.push_str(&text::read(s)?);
        }
        Ok(out)
    }
}

/// Justifies a printable-ASCII string into `out` using Python's exact `str.center` tie-breaking.
pub fn justify_ascii(out: &mut String, line: &str, width: usize, align: Align) {
    if line.len() >= width {
        out.push_str(line);
        return;
    }
    let pad = width - line.len();
    match align {
        Align::Left => {
            out.push_str(line);
            text::push_spaces(out, pad);
        }
        Align::Right => {
            text::push_spaces(out, pad);
            out.push_str(line);
        }
        Align::Center => {
            let left = (pad / 2) + (pad & width & 1);
            let right = pad - left;
            text::push_spaces(out, left);
            out.push_str(line);
            text::push_spaces(out, right);
        }
    }
}
