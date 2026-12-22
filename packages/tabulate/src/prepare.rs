//! Changes to the values before they are written.

use crate::ansi::{has_codes, may_have_codes};
use crate::cell::{Cell, Text};
use crate::input::Input;
use crate::options::Options;
use crate::original::Original;
use crate::stop::{Outcome, Stop};
use crate::text::strip;
use crate::width::Ruler;
use crate::wrap::Wrapper;

/// What the texts of the table contain.
pub struct Contents {
    /// Whether there are escape sequences.
    pub has_codes: bool,
    /// Whether there are cells with several lines.
    pub has_breaks: bool,
}

impl Contents {
    /// Reads all texts.
    pub fn scan<'py>(original: &Original<'py>, input: &Input<'py>) -> Outcome<Self> {
        let mut found = Self {
            has_codes: false,
            has_breaks: false,
        };
        let mut others = Vec::new();
        for header in &input.headers {
            found.add(header);
        }
        for cell in input.rows.iter().flatten() {
            match cell {
                Cell::Text(text) => found.add(text),
                Cell::Other(value) => {
                    let text = original.text(value)?;
                    found.add(&text);
                    others.push(text);
                }
                _ => {}
            }
        }
        if found.has_codes {
            let mut others = others.iter();
            let mut all: Vec<&str> = input.headers.iter().map(|header| &**header).collect();
            all.extend(input.rows.iter().flatten().map(|cell| match cell {
                Cell::Text(text) => &**text,
                Cell::Other(_) => others.next().map_or("", |text| &**text),
                _ => "-",
            }));
            found.has_codes = has_codes(&all.join("\t"))?;
        }
        Ok(found)
    }

    fn add(&mut self, text: &str) {
        self.has_codes = self.has_codes || may_have_codes(text);
        self.has_breaks = self.has_breaks || text.bytes().any(|byte| matches!(byte, b'\r' | b'\n'));
    }
}

/// Wraps the cells and the headers.
pub fn wrap<'py>(
    original: &Original<'py>,
    options: &Options<'py>,
    input: &mut Input<'py>,
) -> Outcome<()> {
    let wrapping = &options.wrapping;
    if wrapping.columns.is_none() && wrapping.headers.is_none() {
        return Ok(());
    }
    let wrapper = Wrapper {
        original,
        ruler: Ruler::new(original.wide_measure()?, false),
        breaks: wrapping.breaks,
        missing: &options.missing,
        missing_argument: &wrapping.missing,
    };
    if wrapping.columns.is_some() {
        let columns = input.rows.first().map_or(0, Vec::len);
        let numbers = options.parsed.expand(columns)?;
        for row in &mut input.rows {
            *row = wrapper.wrap_row(std::mem::take(row), &wrapping.columns, columns, &numbers)?;
        }
    }
    if wrapping.headers.is_some() {
        let columns = input.rows.first().map_or(input.headers.len(), Vec::len);
        let mut numbers = options.parsed.expand(columns)?;
        numbers.resize(columns.max(input.headers.len()), true);
        let headers = std::mem::take(&mut input.headers)
            .into_iter()
            .map(Cell::Text)
            .collect();
        for cell in wrapper.wrap_row(headers, &wrapping.headers, columns, &numbers)? {
            let Cell::Text(text) = cell else {
                return Err(Stop::LeaveToPython);
            };
            input.headers.push(text);
        }
    }
    Ok(())
}

/// Does what `_rst_escape_first_column` does.
pub fn fill_first_column(input: &mut Input<'_>) -> Outcome<()> {
    let filled = || Text::Owned("..".to_owned());
    if let Some(header) = input
        .headers
        .first_mut()
        .filter(|header| strip(header).is_empty())
    {
        *header = filled();
    }
    for cell in input.rows.iter_mut().filter_map(|row| row.first_mut()) {
        match cell {
            Cell::Text(text) if strip(text).is_empty() => *text = filled(),
            Cell::Other(_) => return Err(Stop::LeaveToPython),
            _ => {}
        }
    }
    Ok(())
}
