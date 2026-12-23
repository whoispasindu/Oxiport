//! The language that the calling thread has chosen.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::input::{plain_text, text_of};
use crate::line::Line;
use crate::phrase::Phrase;
use crate::stop::{Outcome, Stop};

const BOOK_SIZE: usize = 5;
const CONTEXT_END: &str = "\u{4}";

/// Python's translations of the messages.
pub enum Tongue<'py> {
    /// Messages stay as they are.
    English,
    /// A translation file.
    Other(Book<'py>),
}

/// The contents of a plain `GNUTranslations`. Other translation objects can run any code, so Python handles them.
pub struct Book<'py> {
    catalog: Bound<'py, PyDict>,
    plural: Bound<'py, PyAny>,
}

impl<'py> Book<'py> {
    fn open(object: &Bound<'py, PyAny>, plain_type: &Bound<'py, PyAny>) -> Outcome<Self> {
        let py = object.py();
        if !object.get_type().is(plain_type) {
            return Err(Stop::LeaveToPython);
        }
        let fields = object.getattr(intern!(py, "__dict__"))?;
        let fields = fields
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::LeaveToPython)?;
        let field = |name| fields.get_item(name)?.ok_or(Stop::LeaveToPython);
        if fields.len() != BOOK_SIZE || !field(intern!(py, "_fallback"))?.is_none() {
            return Err(Stop::LeaveToPython);
        }
        let catalog = field(intern!(py, "_catalog"))?;
        Ok(Self {
            catalog: catalog.cast_into_exact().map_err(|_| Stop::LeaveToPython)?,
            plural: field(intern!(py, "plural"))?,
        })
    }

    fn find(&self, key: &Bound<'py, PyString>) -> Outcome<Option<Bound<'py, PyString>>> {
        if let Some(found) = self.catalog.get_item(key)? {
            return found
                .cast_into_exact()
                .map(Some)
                .map_err(|_| Stop::LeaveToPython);
        }
        let is_plural = self.catalog.contains((key, self.plural.call1((1,))?))?;
        if is_plural {
            Err(Stop::LeaveToPython)
        } else {
            Ok(None)
        }
    }

    fn find_plural(&self, one: &str, count: i64) -> Outcome<Option<Bound<'py, PyString>>> {
        let found = self.catalog.get_item((one, self.plural.call1((count,))?))?;
        found
            .map(|found| found.cast_into_exact().map_err(|_| Stop::LeaveToPython))
            .transpose()
    }
}

impl<'py> Tongue<'py> {
    /// Translates a message.
    pub fn text<'a>(&self, py: Python<'py>, message: &'a str) -> Outcome<Phrase<'a, 'py>> {
        let found = match self {
            Self::English => None,
            Self::Other(book) => book.find(&PyString::new(py, message))?,
        };
        Ok(found.map_or(Phrase::Same(message), Phrase::Translated))
    }

    /// Translates a message that is already a Python string.
    pub fn string(&self, message: &Bound<'py, PyString>) -> Outcome<Bound<'py, PyString>> {
        let found = match self {
            Self::English => None,
            Self::Other(book) => book.find(message)?,
        };
        Ok(found.unwrap_or_else(|| message.clone()))
    }

    /// Translates a message that has a meaning, such as a gender.
    pub fn string_in_context(
        &self,
        context: &Bound<'py, PyString>,
        message: &Bound<'py, PyString>,
    ) -> Outcome<Bound<'py, PyString>> {
        let found = match self {
            Self::English => None,
            Self::Other(book) => {
                let mut key = Line::new();
                for part in [&*text_of(context)?, CONTEXT_END, &*text_of(message)?] {
                    key.push(part);
                }
                book.find(&key.finish(message.py())?)?
            }
        };
        Ok(found.unwrap_or_else(|| message.clone()))
    }

    /// Translates a message that depends on a count.
    pub fn plural<'a>(&self, one: &'a str, many: &'a str, count: i64) -> Outcome<Phrase<'a, 'py>> {
        let found = match self {
            Self::English => None,
            Self::Other(book) => book.find_plural(one, count)?,
        };
        let same = Phrase::Same(if count == 1 { one } else { many });
        Ok(found.map_or(same, Phrase::Translated))
    }
}

/// The language of the calling thread, and how it writes numbers.
pub struct Place<'py> {
    pub tongue: Tongue<'py>,
    pub py: Python<'py>,
    locale: Bound<'py, PyAny>,
    names: Bound<'py, PyDict>,
}

/// The characters between groups of digits, and before the decimals.
#[derive(Clone, Copy)]
pub struct Marks {
    pub thousands: char,
    pub decimal: char,
}

/// The object without translations as it was at first, to notice when a program adds translations to it.
pub struct Untranslated {
    book: Py<PyAny>,
    fields: Py<PyDict>,
    size: usize,
    plain_type: Py<PyAny>,
}

impl Untranslated {
    /// Remembers the object as it is now, and the class of ordinary translation objects.
    pub fn new(book: &Bound<'_, PyAny>, plain_type: Py<PyAny>) -> PyResult<Self> {
        let fields = book.getattr("__dict__")?.cast_into::<PyDict>()?;
        Ok(Self {
            book: book.clone().unbind(),
            size: fields.len(),
            fields: fields.unbind(),
            plain_type,
        })
    }

    fn is(&self, book: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = book.py();
        let fields = self.fields.bind(py);
        if !self.book.is(book) || fields.len() != self.size {
            return Ok(false);
        }
        Ok(fields
            .get_item(intern!(py, "_fallback"))?
            .is_some_and(|fallback| fallback.is_none()))
    }
}

fn table<'py>(
    names: &Bound<'py, PyDict>,
    name: &Bound<'py, PyString>,
) -> Outcome<Bound<'py, PyDict>> {
    let found = names.get_item(name)?.ok_or(Stop::LeaveToPython)?;
    found.cast_into_exact().map_err(|_| Stop::LeaveToPython)
}

impl<'py> Place<'py> {
    /// Finds the language of the calling thread. `names` are the contents of the module `i18n`.
    pub fn find(names: &Bound<'py, PyDict>, untranslated: &Untranslated) -> Outcome<Self> {
        let py = names.py();
        let current = names
            .get_item(intern!(py, "_CURRENT"))?
            .ok_or(Stop::LeaveToPython)?;
        let settings = current.getattr(intern!(py, "__dict__"))?;
        let settings = settings
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::LeaveToPython)?;
        let nothing = py.None().into_bound(py);
        let locale = settings
            .get_item(intern!(py, "locale"))?
            .unwrap_or_else(|| nothing.clone());
        let books = table(names, intern!(py, "_TRANSLATIONS"))?;
        let book = match books.get_item(&locale)? {
            Some(book) => book,
            None => books.get_item(&nothing)?.ok_or(Stop::LeaveToPython)?,
        };
        let tongue = if untranslated.is(&book)? {
            Tongue::English
        } else {
            Tongue::Other(Book::open(&book, untranslated.plain_type.bind(py))?)
        };
        Ok(Self {
            tongue,
            py,
            locale,
            names: names.clone(),
        })
    }

    fn mark(&self, name: &Bound<'py, PyString>, usual: char) -> Outcome<char> {
        let Some(found) = table(&self.names, name)?.get_item(&self.locale)? else {
            return Ok(usual);
        };
        let text = text_of(plain_text(&found)?)?;
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(mark), None) => Ok(mark),
            _ => Err(Stop::LeaveToPython),
        }
    }

    /// How this language writes numbers.
    pub fn marks(&self) -> Outcome<Marks> {
        Ok(Marks {
            thousands: self.mark(intern!(self.py, "_THOUSANDS_SEPARATOR"), ',')?,
            decimal: self.decimal_mark()?,
        })
    }

    /// The character before the decimals.
    pub fn decimal_mark(&self) -> Outcome<char> {
        self.mark(intern!(self.py, "_DECIMAL_SEPARATOR"), '.')
    }
}
