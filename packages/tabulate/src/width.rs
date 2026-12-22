//! How wide texts are on the screen.

use pyo3::prelude::*;

use crate::ansi::strip_codes;
use crate::stop::{Outcome, Stop};
use crate::text::char_count;

/// Measures texts.
pub struct Ruler<'py> {
    ignores_codes: bool,
    wide: Option<Wide<'py>>,
}

struct Wide<'py> {
    measure: Bound<'py, PyAny>,
    is_wcwidth: bool,
}

impl<'py> Ruler<'py> {
    /// Measures with `wcwidth.wcswidth`, or counts characters without it.
    pub fn new(measure: Option<Bound<'py, PyAny>>, ignores_codes: bool) -> Self {
        let wide = measure.map(|measure| {
            let module = measure
                .getattr("__module__")
                .and_then(|name| name.extract::<String>());
            Wide {
                is_wcwidth: module.is_ok_and(|name| name.starts_with("wcwidth")),
                measure,
            }
        });
        Self {
            ignores_codes,
            wide,
        }
    }

    /// Whether the width of a text is the number of its characters.
    pub fn counts_characters(&self) -> bool {
        !self.ignores_codes && self.wide.is_none()
    }

    /// The width of a text, if it is the sum of the widths of its characters.
    pub fn sum(&self, text: &str) -> Outcome<Option<usize>> {
        Ok(if self.ignores_codes {
            self.usual_width(&strip_codes(text)?)
        } else {
            self.usual_width(text)
        })
    }

    /// The width of a text in a single line. For `wcwidth`, it is -1 if the text has control characters.
    pub fn width(&self, text: &str) -> Outcome<isize> {
        if self.ignores_codes {
            self.shown_width(&strip_codes(text)?)
        } else {
            self.shown_width(text)
        }
    }

    fn shown_width(&self, text: &str) -> Outcome<isize> {
        let Some(wide) = &self.wide else {
            return Ok(signed(char_count(text)));
        };
        if let Some(width) = self.usual_width(text) {
            return Ok(signed(width));
        }
        wide.measure
            .call1((text,))?
            .extract()
            .map_err(|_| Stop::LeaveToPython)
    }

    /// The width of a text in which it is the sum of the widths of its characters.
    pub fn usual_width(&self, text: &str) -> Option<usize> {
        match &self.wide {
            Some(wide) if !wide.is_wcwidth => None,
            Some(_) if text.bytes().all(|byte| matches!(byte, b' '..=b'~')) => Some(text.len()),
            Some(_) => text.chars().map(usual_char_width).sum(),
            None => Some(char_count(text)),
        }
    }

    /// The width of a character for which `usual_width` is known.
    pub fn char_width(&self, c: char) -> usize {
        if self.wide.is_some() {
            usual_char_width(c).unwrap_or(1)
        } else {
            1
        }
    }
}

/// A width that can be compared with those from Python.
pub fn signed(width: usize) -> isize {
    isize::try_from(width).unwrap_or(isize::MAX)
}

/// The space that is left next to a text with this width.
pub fn room(full: usize, width: isize) -> usize {
    full.saturating_add_signed(width.saturating_neg())
}

/// The width of a column from those of its header and its widest text.
pub fn column_width(header: usize, widest: Option<isize>) -> Outcome<usize> {
    match widest {
        Some(widest) if widest < 0 && header == 0 => Err(Stop::LeaveToPython),
        Some(widest) => Ok(header.max(usize::try_from(widest).unwrap_or(0))),
        None => Ok(header),
    }
}

/// The width of characters that has been the same in all versions of `wcwidth`.
fn usual_char_width(c: char) -> Option<usize> {
    match c {
        ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{24f}' => Some(1),
        '\u{391}'..='\u{3a1}'
        | '\u{3a3}'..='\u{3ff}'
        | '\u{400}'..='\u{482}'
        | '\u{48a}'..='\u{52f}' => Some(1),
        '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205e}' | '\u{20a0}'..='\u{20bf}' => Some(1),
        '\u{2500}'..='\u{259f}' => Some(1),
        '\u{3041}'..='\u{3096}'
        | '\u{30a1}'..='\u{30fa}'
        | '\u{4e00}'..='\u{9fef}'
        | '\u{ac00}'..='\u{d7a3}' => Some(2),
        _ => None,
    }
}
