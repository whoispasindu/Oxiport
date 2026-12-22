//! Table formats.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::cell::Text;
use crate::line::Line;
use crate::options::items;
use crate::original::Original;
use crate::row::RowStyle;
use crate::stop::{Outcome, Stop};

const MOST_PADDING: usize = 1000;

/// A `TableFormat`.
pub struct Layout {
    /// The line above the table.
    pub above: Option<Line>,
    /// The line below the header.
    pub below_header: Option<Line>,
    /// The line between two rows.
    pub between: Option<Line>,
    /// The line below the table.
    pub below: Option<Line>,
    /// The style of the header.
    pub header: Option<RowStyle>,
    /// The style of the other rows.
    pub data: Option<RowStyle>,
    /// The number of spaces around the texts.
    pub padding: usize,
    hidden: Vec<Text>,
}

/// The functions and settings of the library that formats use.
pub struct Parts<'a, 'py> {
    /// The names of the functions.
    pub functions: &'a Bound<'py, PyDict>,
    /// The characters to replace in LaTeX.
    pub escape_rules: &'a Bound<'py, PyDict>,
}

/// The format to use, and what its name changes.
pub struct Chosen<'py> {
    /// The name, unless the caller gave a `TableFormat`.
    pub name: Option<Text>,
    format: Bound<'py, PyAny>,
}

impl<'py> Chosen<'py> {
    /// Takes a name or a `TableFormat`.
    pub fn new(format: &Bound<'py, PyAny>, original: &Original<'py>) -> Outcome<Self> {
        let py = format.py();
        if format
            .get_type()
            .is(&original.setting(intern!(py, "TableFormat"))?)
        {
            return Ok(Self {
                name: None,
                format: format.clone(),
            });
        }
        Ok(Self {
            name: Some(Text::read(format)?),
            format: format.clone(),
        })
    }

    /// Whether it has this name.
    pub fn is(&self, name: &str) -> bool {
        self.name.as_deref() == Some(name)
    }

    /// Switches to the format for cells with several lines, if there is one.
    pub fn use_multiline(&mut self, original: &Original<'py>) -> Outcome<bool> {
        if self.name.is_none() {
            return Ok(false);
        }
        let formats = original.setting(intern!(self.format.py(), "multiline_formats"))?;
        let formats = formats
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::LeaveToPython)?;
        let Some(format) = formats.get_item(&self.format)? else {
            return Ok(false);
        };
        *self = Self::new(&format, original)?;
        Ok(true)
    }

    /// Reads the format.
    pub fn layout(&self, original: &Original<'py>, parts: &Parts<'_, 'py>) -> Outcome<Layout> {
        if self.name.is_none() {
            return Layout::read(&self.format, parts);
        }
        let py = self.format.py();
        let formats = original.setting(intern!(py, "_table_formats"))?;
        let formats = formats
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::LeaveToPython)?;
        let found = match formats.get_item(&self.format)? {
            Some(format) => Some(format),
            None => formats.get_item(intern!(py, "simple"))?,
        };
        let format = found.ok_or(Stop::LeaveToPython)?;
        if !format
            .get_type()
            .is(&original.setting(intern!(py, "TableFormat"))?)
        {
            return Err(Stop::LeaveToPython);
        }
        Layout::read(&format, parts)
    }
}

/// Reads a number of spaces. Python knows what to do with too many.
pub fn read_padding(value: &Bound<'_, PyAny>) -> Outcome<usize> {
    let padding = value.extract().ok();
    padding
        .filter(|count| *count <= MOST_PADDING)
        .ok_or(Stop::LeaveToPython)
}

impl Layout {
    fn read(format: &Bound<'_, PyAny>, parts: &Parts<'_, '_>) -> Outcome<Self> {
        let format = format.cast::<PyTuple>().map_err(|_| Stop::LeaveToPython)?;
        let line = |index| read_line(&format.get_item(index)?, parts);
        let row = |index| read_row(&format.get_item(index)?, parts);
        let hidden = format.get_item(7)?;
        let hidden = if hidden.is_none() {
            Vec::new()
        } else {
            items(&hidden)?
        };
        Ok(Self {
            above: line(0)?,
            below_header: line(1)?,
            between: line(2)?,
            below: line(3)?,
            header: row(4)?,
            data: row(5)?,
            padding: read_padding(&format.get_item(6)?)?,
            hidden: hidden.iter().map(Text::read).collect::<Outcome<_>>()?,
        })
    }

    /// Whether to leave out this part.
    pub fn hides(&self, part: &str, has_headers: bool) -> bool {
        has_headers && self.hidden.iter().any(|hidden| &**hidden == part)
    }

    /// The line in place of a separating row.
    pub fn separator(&self) -> Option<&Line> {
        [&self.between, &self.below_header, &self.below, &self.above]
            .into_iter()
            .find_map(Option::as_ref)
    }

    /// Whether the table is written in AsciiDoc.
    pub fn is_asciidoc(&self) -> bool {
        matches!(self.above, Some(Line::Asciidoc))
            || matches!(self.header, Some(RowStyle::Asciidoc(_)))
    }

    /// Whether the table is HTML for notebooks.
    pub fn is_html(&self) -> bool {
        matches!(self.above, Some(Line::Html))
    }
}

/// Whether Python takes the part for false. `None` and empty texts mean that there is nothing to draw.
fn is_nothing(part: &Bound<'_, PyAny>) -> Outcome<bool> {
    Ok(part.is_none() || (part.is_exact_instance_of::<PyString>() && part.is_empty()?))
}

fn function_name(part: &Bound<'_, PyAny>, parts: &Parts<'_, '_>) -> Outcome<Text> {
    if part.is_instance_of::<PyString>() || !part.is_callable() {
        return Err(Stop::LeaveToPython);
    }
    let name = parts
        .functions
        .get_item(part)
        .map_err(|_| Stop::LeaveToPython)?;
    Text::read(&name.ok_or(Stop::LeaveToPython)?)
}

fn read_line(part: &Bound<'_, PyAny>, parts: &Parts<'_, '_>) -> Outcome<Option<Line>> {
    if is_nothing(part)? {
        return Ok(None);
    }
    match part.cast::<PyTuple>() {
        Ok(tuple) if !part.is_callable() => Line::read(tuple).map(Some),
        _ => Line::named(&function_name(part, parts)?).map(Some),
    }
}

fn read_row(part: &Bound<'_, PyAny>, parts: &Parts<'_, '_>) -> Outcome<Option<RowStyle>> {
    if is_nothing(part)? {
        return Ok(None);
    }
    match part.cast::<PyTuple>() {
        Ok(tuple) if !part.is_callable() => RowStyle::read(tuple).map(Some),
        _ => RowStyle::named(&function_name(part, parts)?, parts.escape_rules).map(Some),
    }
}
