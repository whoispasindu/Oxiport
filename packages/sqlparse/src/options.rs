//! The options of `format`, already checked by `formatter.validate_options`.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::filters::{Case, Language, Layout, Preprocess};

/// Larger numbers go to the original code.
const LARGEST: i64 = 1_000_000;

/// What `format` has to do.
pub struct Options {
    pub preprocess: Preprocess,
    pub space_operators: bool,
    pub strip_comments: bool,
    pub strip_spaces: bool,
    pub reindent: Option<Layout>,
    pub aligned: Option<&'static str>,
    pub output: Option<Language>,
}

impl Options {
    /// Read the options, or return None for unusual ones.
    pub fn read(options: &Bound<'_, PyDict>) -> PyResult<Option<Self>> {
        let reader = Reader(options);
        if reader.flag("right_margin")? {
            return Ok(None);
        }
        let longest_string = reader.truncation()?;
        if reader.flag("truncate_strings")? && longest_string.is_none() {
            return Ok(None);
        }
        let Some(layout) = reader.layout()? else {
            return Ok(None);
        };
        let unit = layout.unit;
        let reindent = reader.flag("reindent")?;
        Ok(Some(Self {
            preprocess: Preprocess {
                keywords: reader.case("keyword_case")?,
                names: reader.case("identifier_case")?,
                longest_string,
            },
            space_operators: reader.flag("use_space_around_operators")?,
            strip_comments: reader.flag("strip_comments")?,
            strip_spaces: reindent || reader.flag("strip_whitespace")?,
            reindent: reindent.then_some(layout),
            aligned: reader.flag("reindent_aligned")?.then_some(unit),
            output: match reader.text("output_format")?.as_deref() {
                Some("python") => Some(Language::Python),
                Some("php") => Some(Language::Php),
                _ => None,
            },
        }))
    }

    /// Whether statements have to be grouped.
    pub fn needs_groups(&self) -> bool {
        self.space_operators
            || self.strip_comments
            || self.strip_spaces
            || self.reindent.is_some()
            || self.aligned.is_some()
    }
}

struct Reader<'a, 'py>(&'a Bound<'py, PyDict>);

impl<'py> Reader<'_, 'py> {
    fn get(&self, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        Ok(self.0.get_item(name)?.filter(|value| !value.is_none()))
    }

    fn flag(&self, name: &str) -> PyResult<bool> {
        self.get(name)?.map_or(Ok(false), |value| value.is_truthy())
    }

    fn text(&self, name: &str) -> PyResult<Option<String>> {
        Ok(self.get(name)?.and_then(|value| value.extract().ok()))
    }

    fn number(&self, name: &str) -> PyResult<Option<i64>> {
        let number = self.get(name)?.and_then(|value| value.extract().ok());
        Ok(number.filter(|number| (0..=LARGEST).contains(number)))
    }

    fn truncation(&self) -> PyResult<Option<(usize, String)>> {
        let width = self.number("truncate_strings")?;
        let width = width.and_then(|width| usize::try_from(width).ok());
        Ok(width.zip(self.text("truncate_char")?))
    }

    fn layout(&self) -> PyResult<Option<Layout>> {
        let unit = match self.text("indent_char")?.as_deref() {
            Some(" ") => " ",
            Some("\t") => "\t",
            _ => return Ok(None),
        };
        let numbers = (self.number("indent_width")?, self.number("wrap_after")?);
        let (Some(width), Some(wrap_after)) = numbers else {
            return Ok(None);
        };
        Ok(Some(Layout {
            unit,
            width,
            wrap_after,
            comma_first: self.flag("comma_first")?,
            indent_after_first: self.flag("indent_after_first")?,
            indent_columns: self.flag("indent_columns")?,
            compact: self.flag("compact")?,
        }))
    }

    fn case(&self, name: &str) -> PyResult<Option<Case>> {
        Ok(match self.text(name)?.as_deref() {
            Some("upper") => Some(Case::Upper),
            Some("lower") => Some(Case::Lower),
            Some("capitalize") => Some(Case::Capitalize),
            _ => None,
        })
    }
}
