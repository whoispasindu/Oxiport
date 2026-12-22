//! Applies all the fixes in the original's order.

use std::borrow::Cow;

use pyo3::prelude::*;

use crate::chars::{Summary, traits};
use crate::config::{Config, Unescape};
use crate::fixes::{
    fix_c1_controls, fix_character_width, fix_latin_ligatures, fix_line_breaks,
    remove_control_chars, remove_terminal_escapes, uncurl_quotes, unescape_html,
};
use crate::pause::Pauses;
use crate::python::{check_tables, normalize};
use crate::repair::{Step, fix_encoding};
use crate::stop::Outcome;

/// These traits need the tables that a program can change.
const IN_TABLES: u32 = traits::LIGATURE | traits::WIDTH | traits::CONTROL;

/// One call from Python.
pub struct Session<'py> {
    py: Python<'py>,
    /// What was done to the text so far.
    pub steps: Vec<Step>,
    are_tables_checked: bool,
    pauses: Pauses,
}

/// A text on its way through the fixes.
struct Work<'a, 'py> {
    session: &'a mut Session<'py>,
    text: Cow<'a, str>,
    summary: Summary,
}

impl Work<'_, '_> {
    fn replace(&mut self, fixed: String) {
        self.summary = Summary::of(&fixed);
        self.text = Cow::Owned(fixed);
    }

    /// Applies a fix if it is switched on and some character has the trait that it is for.
    fn apply(
        &mut self,
        name: &'static str,
        is_on: bool,
        bit: u32,
        fix: impl FnOnce(Python<'_>, &str) -> Outcome<String>,
    ) -> Outcome<()> {
        if !is_on || !self.summary.has(bit) {
            return Ok(());
        }
        if bit & IN_TABLES != 0 && !self.session.are_tables_checked {
            check_tables(self.session.py)?;
            self.session.are_tables_checked = true;
        }
        let fixed = fix(self.session.py, &self.text)?;
        if fixed != *self.text {
            self.session.steps.push(("apply", name));
            self.replace(fixed);
            self.session.pause(self.text.len())?;
        }
        Ok(())
    }

    fn apply_all(&mut self, config: &Config) -> Outcome<()> {
        let unescape = config.unescape_html != Unescape::No;
        self.apply("unescape_html", unescape, traits::AMPERSAND, unescape_html)?;
        if config.fix_encoding && self.summary.has(traits::NOT_ASCII) {
            let options = if config.explain {
                config
            } else {
                &Config::DEFAULT
            };
            if let Some(fixed) = fix_encoding(
                self.session.py,
                &self.text,
                options,
                &mut self.session.steps,
            )? {
                self.replace(fixed);
            }
        }
        self.apply(
            "fix_c1_controls",
            config.fix_c1_controls,
            traits::C1,
            |_, text| Ok(fix_c1_controls(text)),
        )?;
        self.apply(
            "fix_latin_ligatures",
            config.fix_latin_ligatures,
            traits::LIGATURE,
            |_, text| Ok(fix_latin_ligatures(text)),
        )?;
        self.apply(
            "fix_character_width",
            config.fix_character_width,
            traits::WIDTH,
            |_, text| Ok(fix_character_width(text)),
        )?;
        self.apply(
            "uncurl_quotes",
            config.uncurl_quotes,
            traits::QUOTE,
            |_, text| Ok(uncurl_quotes(text)),
        )?;
        self.apply(
            "fix_line_breaks",
            config.fix_line_breaks,
            traits::LINE_BREAK,
            |_, text| Ok(fix_line_breaks(text)),
        )?;
        self.apply(
            "remove_terminal_escapes",
            config.remove_terminal_escapes,
            traits::ESCAPE,
            |py, text| Ok(remove_terminal_escapes(py, text)?),
        )?;
        self.apply(
            "remove_control_chars",
            config.remove_control_chars,
            traits::CONTROL,
            |_, text| Ok(remove_control_chars(text)),
        )?;
        self.normalize(config.normalization)
    }

    fn normalize(&mut self, form: Option<&'static str>) -> Outcome<()> {
        let Some(form) = form else {
            return Ok(());
        };
        let bit = if form == "NFC" {
            traits::UNSTABLE
        } else {
            traits::NOT_ASCII
        };
        if self.summary.has(bit) {
            let fixed = normalize(self.session.py, form, &self.text)?;
            if fixed != *self.text {
                self.session.steps.push(("normalize", form));
                self.replace(fixed);
            }
        }
        Ok(())
    }
}

impl<'py> Session<'py> {
    /// Starts with nothing done.
    pub fn new(py: Python<'py>) -> Self {
        Self {
            py,
            steps: Vec::new(),
            are_tables_checked: false,
            pauses: Pauses::default(),
        }
    }

    /// Fixes a text as a whole, until nothing changes any more.
    pub fn fix_segment(&mut self, text: &str, mut config: Config) -> Outcome<Option<String>> {
        config.look_for_html(text);
        let mut fixed = None;
        loop {
            let before = fixed.as_deref().unwrap_or(text);
            let mut work = Work {
                session: self,
                text: Cow::Borrowed(before),
                summary: Summary::of(before),
            };
            work.apply_all(&config)?;
            let Cow::Owned(after) = work.text else {
                return Ok(fixed);
            };
            if after == before {
                return Ok(fixed);
            }
            self.pause(after.len())?;
            fixed = Some(after);
        }
    }

    /// Fixes a text line by line.
    pub fn fix_lines(&mut self, text: &str, mut config: Config) -> Outcome<Option<String>> {
        if is_plain(text) {
            return Ok(None);
        }
        let mut fixed = String::with_capacity(text.len());
        let longest = config.max_decode_length;
        for segment in text
            .split_inclusive('\n')
            .flat_map(|line| split(line, longest))
        {
            config.look_for_html(segment);
            let repaired = if is_plain(segment) {
                None
            } else {
                self.fix_segment(segment, config)?
            };
            fixed.push_str(repaired.as_deref().unwrap_or(segment));
            self.steps.clear();
            self.pause(segment.len())?;
        }
        Ok(Some(fixed))
    }

    /// Counts bytes for the next pause, in which another thread may change the tables.
    fn pause(&mut self, bytes: usize) -> PyResult<()> {
        if self.pauses.after(self.py, bytes)? {
            self.are_tables_checked = false;
        }
        Ok(())
    }
}

/// Splits a line into pieces of at most `longest` characters.
fn split(line: &str, longest: usize) -> impl Iterator<Item = &str> {
    let mut rest = line;
    std::iter::from_fn(move || {
        let end = if rest.len() <= longest {
            rest.len()
        } else {
            rest.char_indices()
                .nth(longest)
                .map_or(rest.len(), |(end, _)| end)
        };
        let (piece, after) = rest.split_at(end);
        rest = after;
        (!piece.is_empty()).then_some(piece)
    })
}

/// Whether a text has only ASCII characters that no fix is for.
fn is_plain(text: &str) -> bool {
    let is_special =
        |byte: u8| (byte < b' ' && byte != b'\n' && byte != b'\t') || byte == b'&' || byte > b'~';
    let mut chunks = text.as_bytes().chunks(64);
    chunks.all(|chunk| {
        !chunk
            .iter()
            .fold(false, |found, byte| found | is_special(*byte))
    })
}
