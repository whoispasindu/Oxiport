//! Alignments of columns, headers and rows.

use pyo3::prelude::*;

use crate::cell::Text;
use crate::stop::Outcome;

/// Where a text goes inside its column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    /// `"left"`
    Left,
    /// `"right"`
    Right,
    /// `"center"`
    Center,
    /// `"decimal"`
    Decimal,
    /// `None` or an empty text: the text stays as it is.
    Off,
    /// `"global"`: the same as without this setting.
    Global,
    /// `"same"`: the header is aligned like its column.
    Same,
    /// Any other text.
    Other,
}

impl Align {
    /// Reads `None` or a text.
    pub fn read(value: &Bound<'_, PyAny>) -> Outcome<Self> {
        if value.is_none() {
            return Ok(Self::Off);
        }
        Ok(match &*Text::read(value)? {
            "left" => Self::Left,
            "right" => Self::Right,
            "center" => Self::Center,
            "decimal" => Self::Decimal,
            "" => Self::Off,
            "global" => Self::Global,
            "same" => Self::Same,
            _ => Self::Other,
        })
    }

    /// Picks the markup for the side on which the text is.
    pub fn pick<T>(self, left: T, right: T, center: T, other: T) -> T {
        match self {
            Self::Left => left,
            Self::Right | Self::Decimal => right,
            Self::Center => center,
            _ => other,
        }
    }
}

/// Where the lines of a cell go in a taller row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RowAlign {
    /// `"bottom"`
    Bottom,
    /// `"center"`
    Center,
    /// Anything else.
    Top,
}

impl RowAlign {
    /// Reads `None` or a text.
    pub fn read(value: &Bound<'_, PyAny>) -> Outcome<Self> {
        Ok(match Align::read(value)? {
            Align::Center => Self::Center,
            Align::Other if &*Text::read(value)? == "bottom" => Self::Bottom,
            _ => Self::Top,
        })
    }
}
