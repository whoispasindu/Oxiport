//! Messages, and how Python's `%` operator puts values into them.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::fixed::whole;
use crate::input::text_of;
use crate::line::Line;
use crate::stop::{Outcome, Stop};

/// A message in the chosen language.
pub enum Phrase<'a, 'py> {
    Same(&'a str),
    Translated(Bound<'py, PyString>),
}

impl Phrase<'_, '_> {
    /// The text of the message.
    pub fn read(&self) -> Outcome<Cow<'_, str>> {
        match self {
            Self::Same(text) => Ok(Cow::Borrowed(text)),
            Self::Translated(text) => text_of(text),
        }
    }

    /// Appends the message as it is.
    pub fn write(&self, out: &mut Line) -> Outcome<()> {
        out.push(&self.read()?);
        Ok(())
    }

    /// Appends the message with a value in place of its only `%d` or `%s`; `kind` is the letter.
    pub fn fill(&self, kind: char, value: &str, out: &mut Line) -> Outcome<()> {
        let message = self.read()?;
        let (before, after) = message.split_once('%').ok_or(Stop::LeaveToPython)?;
        let after = after.strip_prefix(kind).ok_or(Stop::LeaveToPython)?;
        if after.contains('%') {
            return Err(Stop::LeaveToPython);
        }
        out.push(before);
        out.push(value);
        out.push(after);
        Ok(())
    }

    /// Appends the message with a value in place of its only `%d`.
    pub fn count(&self, value: i64, out: &mut Line) -> Outcome<()> {
        self.fill('d', whole(value).read()?, out)
    }
}
