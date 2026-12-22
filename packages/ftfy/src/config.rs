//! The options, read from the original's `TextFixerConfig`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyString, PyTuple};

use crate::stop::{Outcome, Stop};

const NORMAL_FORMS: [&str; 4] = ["NFC", "NFD", "NFKC", "NFKD"];

/// When to decode HTML entities.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Unescape {
    /// Always.
    Yes,
    /// Never.
    No,
    /// Unless there is a `<`.
    Auto,
}

/// The options of the original, under the same names.
#[derive(Clone, Copy)]
pub struct Config {
    pub unescape_html: Unescape,
    pub remove_terminal_escapes: bool,
    pub fix_encoding: bool,
    pub restore_byte_a0: bool,
    pub replace_lossy_sequences: bool,
    pub decode_inconsistent_utf8: bool,
    pub fix_c1_controls: bool,
    pub fix_latin_ligatures: bool,
    pub fix_character_width: bool,
    pub uncurl_quotes: bool,
    pub fix_line_breaks: bool,
    pub remove_control_chars: bool,
    pub normalization: Option<&'static str>,
    pub max_decode_length: usize,
    pub explain: bool,
}

impl Config {
    /// The original's defaults.
    pub const DEFAULT: Self = Self {
        unescape_html: Unescape::Auto,
        remove_terminal_escapes: true,
        fix_encoding: true,
        restore_byte_a0: true,
        replace_lossy_sequences: true,
        decode_inconsistent_utf8: true,
        fix_c1_controls: true,
        fix_latin_ligatures: true,
        fix_character_width: true,
        uncurl_quotes: true,
        fix_line_breaks: true,
        remove_control_chars: true,
        normalization: Some("NFC"),
        max_decode_length: 1_000_000,
        explain: true,
    };

    /// Reads the options. Unusual values are left to Python.
    pub fn read(options: &Bound<'_, PyTuple>) -> Outcome<Self> {
        let switch = |index| -> Outcome<bool> {
            let value = options.get_item(index)?;
            Ok(value
                .cast::<PyBool>()
                .map_err(|_| Stop::LeaveToPython)?
                .is_true())
        };
        Ok(Self {
            unescape_html: read_unescape(&options.get_item(0)?)?,
            remove_terminal_escapes: switch(1)?,
            fix_encoding: switch(2)?,
            restore_byte_a0: switch(3)?,
            replace_lossy_sequences: switch(4)?,
            decode_inconsistent_utf8: switch(5)?,
            fix_c1_controls: switch(6)?,
            fix_latin_ligatures: switch(7)?,
            fix_character_width: switch(8)?,
            uncurl_quotes: switch(9)?,
            fix_line_breaks: switch(10)?,
            remove_control_chars: switch(12)?,
            normalization: read_normalization(&options.get_item(13)?)?,
            max_decode_length: read_length(&options.get_item(14)?)?,
            explain: switch(15)?,
        })
    }

    /// Turns "auto" into no if the text has a `<`.
    pub fn look_for_html(&mut self, text: &str) {
        if self.unescape_html == Unescape::Auto && text.contains('<') {
            self.unescape_html = Unescape::No;
        }
    }
}

fn is_text(value: &Bound<'_, PyAny>, text: &str) -> bool {
    value
        .cast_exact::<PyString>()
        .is_ok_and(|value| value == text)
}

fn read_unescape(value: &Bound<'_, PyAny>) -> Outcome<Unescape> {
    match value.cast::<PyBool>() {
        Ok(switch) if switch.is_true() => Ok(Unescape::Yes),
        Ok(_) => Ok(Unescape::No),
        Err(_) if is_text(value, "auto") => Ok(Unescape::Auto),
        Err(_) => Err(Stop::LeaveToPython),
    }
}

fn read_normalization(value: &Bound<'_, PyAny>) -> Outcome<Option<&'static str>> {
    if value.is_none() {
        return Ok(None);
    }
    let form = NORMAL_FORMS.into_iter().find(|form| is_text(value, form));
    form.map(Some).ok_or(Stop::LeaveToPython)
}

fn read_length(value: &Bound<'_, PyAny>) -> Outcome<usize> {
    let length = value
        .cast_exact::<PyInt>()
        .map_err(|_| Stop::LeaveToPython)?
        .extract();
    length
        .ok()
        .filter(|length| *length > 0)
        .ok_or(Stop::LeaveToPython)
}
