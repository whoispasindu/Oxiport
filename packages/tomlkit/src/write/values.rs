//! The text of values, white space and comments.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyString;

use super::MOST_DEEP;
use super::containers::Writer;
use crate::live::{Class, exact, flag, get, list, pair, text};
use crate::stop::Stop;

/// What was in an inline table before a place.
#[derive(Default)]
struct Before {
    has_key: bool,
    has_comma: bool,
}

impl<'py> Writer<'_, 'py> {
    /// `Item.as_string`.
    pub(super) fn value(&mut self, item: &Bound<'py, PyAny>, class: Class) -> Result<(), Stop> {
        let py = self.py;
        match class {
            Class::String => return self.string(item),
            Class::Raw => self.parts.push(&text(item, intern!(py, "_raw"))?),
            Class::Whitespace => self.parts.push(&text(item, intern!(py, "_s"))?),
            Class::Bool if flag(item, intern!(py, "_value"))? => {
                self.parts.push(intern!(py, "true"));
            }
            Class::Bool => self.parts.push(intern!(py, "false")),
            Class::Null => {}
            Class::Comment => {
                let trivia = self.trivia(item)?;
                for piece in [&trivia.indent, &trivia.comment, &trivia.trail] {
                    self.parts.push(piece);
                }
            }
            Class::Array | Class::InlineTable => return self.nested(item, class),
            Class::Table | Class::Aot => return Err(Stop::NotMine),
        }
        Ok(())
    }

    fn string(&mut self, item: &Bound<'py, PyAny>) -> Result<(), Stop> {
        let (py, library) = (self.py, self.library);
        let kind = get(item, intern!(py, "_t"))?;
        let kinds = [
            (&library.basic, intern!(py, "\"")),
            (&library.literal, intern!(py, "'")),
            (&library.long_basic, intern!(py, "\"\"\"")),
            (&library.long_literal, intern!(py, "'''")),
        ];
        let known = kinds.iter().find(|(known, _)| kind.is(*known));
        let (_, quotes) = known.ok_or(Stop::NotMine)?;
        self.parts.push(quotes);
        self.parts.push(&text(item, intern!(py, "_original"))?);
        self.parts.push(quotes);
        Ok(())
    }

    /// An array or an inline table. The original code writes those in which commas are not where they usually are.
    fn nested(&mut self, item: &Bound<'py, PyAny>, class: Class) -> Result<(), Stop> {
        self.depth += 1;
        if self.depth > MOST_DEEP {
            return Err(Stop::NotMine);
        }
        let start = self.parts.len();
        let is_usual = match class {
            Class::Array => self.array(item)?,
            _ => self.inline_table(item)?,
        };
        if !is_usual {
            self.parts.forget(start);
            let made = item.call_method0(intern!(self.py, "as_string"))?;
            self.parts.push(&exact(made)?);
        }
        self.depth -= 1;
        Ok(())
    }

    /// `Array.as_string`. Says whether it could do it.
    fn array(&mut self, item: &Bound<'py, PyAny>) -> Result<bool, Stop> {
        let py = self.py;
        let groups = list(item, intern!(py, "_value"))?;
        if get(item, intern!(py, "_multiline"))?.is_truthy()? && !groups.is_empty() {
            return Ok(false);
        }
        let names = [
            intern!(py, "indent"),
            intern!(py, "value"),
            intern!(py, "comma"),
            intern!(py, "comment"),
        ];
        let mut last = Class::Null;
        self.parts.push(intern!(py, "["));
        for group in groups.iter() {
            self.watch.step(py)?;
            if !group.get_type().is(&self.library.group) {
                return Err(Stop::NotMine);
            }
            for name in names {
                let part = get(&group, name)?;
                if !part.is_none() {
                    last = self.library.class(&part)?;
                    self.value(&part, last)?;
                }
            }
        }
        self.parts.push(intern!(py, "]"));
        Ok(last != Class::Comment)
    }

    /// `InlineTable.as_string`. Says whether it could do it.
    fn inline_table(&mut self, item: &Bound<'py, PyAny>) -> Result<bool, Stop> {
        let py = self.py;
        let container = self.library.inner(item)?;
        let body = list(&container, intern!(py, "_body"))?;
        let is_new = get(item, intern!(py, "_new"))?.is_truthy()?;
        let mut before = Before::default();
        let (mut has_space, mut is_joined) = (false, false);
        self.parts.push(intern!(py, "{"));
        for entry in body.iter() {
            self.watch.step(py)?;
            let (key, item) = pair(entry)?;
            let class = self.library.class(&item)?;
            let is_fit = if key.is_none() {
                has_space = true;
                !is_new && !is_joined && self.space(&item, class, &mut before)?
            } else {
                if before.has_key && !before.has_comma {
                    if has_space {
                        return Ok(false);
                    }
                    let comma = if is_new {
                        intern!(py, ", ")
                    } else {
                        intern!(py, ",")
                    };
                    self.parts.push(comma);
                    is_joined = true;
                }
                before = Before {
                    has_key: true,
                    has_comma: false,
                };
                self.inline_pair(&key, &item, class)?
            };
            if !is_fit {
                return Ok(false);
            }
        }
        self.parts.push(intern!(py, "}"));
        Ok(true)
    }

    /// White space or a comment in an inline table.
    fn space(
        &mut self,
        item: &Bound<'py, PyAny>,
        class: Class,
        before: &mut Before,
    ) -> Result<bool, Stop> {
        match class {
            Class::Comment if self.has_comma(&self.trivia(item)?.comment)? => return Ok(false),
            Class::Comment => {}
            Class::Whitespace => {
                let space = text(item, intern!(self.py, "_s"))?;
                let space = space.to_cow().map_err(|_| Stop::NotMine)?;
                if space.contains(',') {
                    if space != "," || !before.has_key || before.has_comma {
                        return Ok(false);
                    }
                    before.has_comma = true;
                }
            }
            _ => return Ok(false),
        }
        self.value(item, class)?;
        Ok(true)
    }

    /// Whether a comment has a comma, which the original can take for the one between two values.
    fn has_comma(&self, comment: &Bound<'py, PyString>) -> Result<bool, Stop> {
        Ok(comment.len()? > 0 && comment.to_cow().map_err(|_| Stop::NotMine)?.contains(','))
    }

    fn inline_pair(
        &mut self,
        key: &Bound<'py, PyAny>,
        item: &Bound<'py, PyAny>,
        class: Class,
    ) -> Result<bool, Stop> {
        let py = self.py;
        if !key.get_type().is(&self.library.key) {
            return Err(Stop::NotMine);
        }
        if flag(key, intern!(py, "_dotted"))?
            || matches!(class, Class::Table | Class::Aot | Class::Whitespace)
        {
            return Ok(false);
        }
        let trivia = self.trivia(item)?;
        if self.has_comma(&trivia.comment)? {
            return Ok(false);
        }
        self.parts.push(&trivia.indent);
        self.parts.push(&text(key, intern!(py, "_original"))?);
        self.parts.push(&text(key, intern!(py, "sep"))?);
        self.value(item, class)?;
        self.parts.push(&trivia.comment);
        self.push_trail(&trivia.trail)
    }

    fn push_trail(&mut self, trail: &Bound<'py, PyString>) -> Result<bool, Stop> {
        if trail.len()? > 0 {
            let known = trail.to_cow().map_err(|_| Stop::NotMine)?;
            if known != "\n" {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
