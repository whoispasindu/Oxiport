//! The object the Python modules hand their work to. Each method returns `NOT_MINE` for what Python must do.

use std::path::PathBuf;

use pyo3::IntoPyObjectExt;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::known::{Known, Name};
use crate::rng::{Draw, Originals, Rng};
use crate::shapes::Shapes;
use crate::{checksum, folders, lorem, marks, slug, tokens};

/// The Rust half of the library.
#[pyclass(frozen, module = "oxiport_faker._core")]
pub struct Engine {
    pub known: Known,
    pub random: Originals,
    pub shapes: Shapes,
    not_mine: Py<PyAny>,
}

/// What a method gives back: a value, or nothing for a call Python must handle.
pub type Answer<'py> = PyResult<Option<Bound<'py, PyAny>>>;

impl Engine {
    fn reply(&self, py: Python<'_>, answer: Answer<'_>) -> PyResult<Py<PyAny>> {
        Ok(match answer? {
            Some(value) => value.unbind(),
            None => self.not_mine.clone_ref(py),
        })
    }

    /// The generator of numbers behind a provider whose methods of these names are unchanged.
    pub fn rng<'py>(
        &self,
        provider: &Bound<'py, PyAny>,
        names: &[Name],
        draws: &[Draw],
    ) -> PyResult<Option<Rng<'py>>> {
        if !self.known.methods(provider, names)? {
            return Ok(None);
        }
        let generator = provider.getattr(intern!(provider.py(), "generator"))?;
        self.source(&generator, &[Name::Random], draws)
    }

    /// The generator of numbers of a `Generator` whose methods of these names are unchanged.
    pub fn source<'py>(
        &self,
        generator: &Bound<'py, PyAny>,
        names: &[Name],
        draws: &[Draw],
    ) -> PyResult<Option<Rng<'py>>> {
        if !self.known.methods(generator, names)? {
            return Ok(None);
        }
        self.random.accept(
            &generator.getattr(intern!(generator.py(), "random"))?,
            draws,
        )
    }
}

#[pymethods]
impl Engine {
    #[new]
    fn new(not_mine: Py<PyAny>, breathe: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            known: Known::new(),
            random: Originals::new(breathe)?,
            shapes: Shapes::new(),
            not_mine,
        })
    }

    /// Remember methods of a class as they are now.
    fn learn_methods(&self, class: &Bound<'_, PyAny>, names: Vec<String>) -> PyResult<()> {
        names
            .iter()
            .try_for_each(|name| self.known.learn_method(class, name))
    }

    /// Remember globals of a module as they are now.
    fn learn_globals(&self, globals: &Bound<'_, PyDict>, names: Vec<String>) -> PyResult<()> {
        names
            .iter()
            .try_for_each(|name| self.known.learn_global(globals, name))
    }

    /// Learn the shapes of ordinary provider methods.
    fn learn_shapes(&self, models: &Bound<'_, PyTuple>, method: &Bound<'_, PyAny>) -> PyResult<()> {
        self.shapes.learn(models, method)
    }

    fn parse(&self, generator: &Bound<'_, PyAny>, text: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.reply(generator.py(), tokens::parse(self, generator, text))
    }

    fn numerify(
        &self,
        provider: &Bound<'_, PyAny>,
        text: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        self.reply(provider.py(), marks::numerify(self, provider, text))
    }

    /// `lexify` with the mark `?`, and `hexify` with `^`.
    fn lexify(
        &self,
        provider: &Bound<'_, PyAny>,
        text: &Bound<'_, PyAny>,
        letters: &Bound<'_, PyAny>,
        mark: char,
    ) -> PyResult<Py<PyAny>> {
        self.reply(
            provider.py(),
            marks::lexify(self, provider, text, letters, mark),
        )
    }

    fn words(
        &self,
        provider: &Bound<'_, PyAny>,
        nb: &Bound<'_, PyAny>,
        ext_word_list: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        self.reply(
            provider.py(),
            lorem::words(self, provider, nb, ext_word_list),
        )
    }

    fn word(
        &self,
        provider: &Bound<'_, PyAny>,
        ext_word_list: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        self.reply(provider.py(), lorem::word(self, provider, ext_word_list))
    }

    fn sentence(
        &self,
        provider: &Bound<'_, PyAny>,
        nb_words: &Bound<'_, PyAny>,
        variable_nb_words: &Bound<'_, PyAny>,
        ext_word_list: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let answer = lorem::sentence(self, provider, nb_words, variable_nb_words, ext_word_list);
        self.reply(provider.py(), answer)
    }

    fn sentences(
        &self,
        provider: &Bound<'_, PyAny>,
        nb: &Bound<'_, PyAny>,
        ext_word_list: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        self.reply(
            provider.py(),
            lorem::sentences(self, provider, nb, ext_word_list),
        )
    }

    fn paragraph(
        &self,
        provider: &Bound<'_, PyAny>,
        nb_sentences: &Bound<'_, PyAny>,
        variable_nb_sentences: &Bound<'_, PyAny>,
        ext_word_list: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let answer = lorem::paragraph(
            self,
            provider,
            nb_sentences,
            variable_nb_sentences,
            ext_word_list,
        );
        self.reply(provider.py(), answer)
    }

    fn text(
        &self,
        provider: &Bound<'_, PyAny>,
        max_nb_chars: &Bound<'_, PyAny>,
        ext_word_list: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        self.reply(
            provider.py(),
            lorem::text(self, provider, max_nb_chars, ext_word_list),
        )
    }

    fn slugify(
        &self,
        value: &Bound<'_, PyAny>,
        allow_dots: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        self.reply(value.py(), slug::slugify(value, allow_dots))
    }

    fn luhn_checksum(&self, number: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.reply(number.py(), checksum::luhn_checksum(number))
    }

    fn calculate_luhn(&self, partial_number: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = partial_number.py();
        let answer = match self.known.globals(py, &[Name::LuhnChecksum])? {
            true => checksum::calculate_luhn(partial_number),
            false => Ok(None),
        };
        self.reply(py, answer)
    }

    fn calculate_verhoeff(&self, partial_number: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.reply(
            partial_number.py(),
            checksum::calculate_verhoeff(partial_number),
        )
    }

    /// The packages in a folder.
    fn list_packages(&self, py: Python<'_>, folder: PathBuf) -> PyResult<Py<PyAny>> {
        let found = py.detach(|| folders::packages(&folder));
        self.reply(
            py,
            found.map(|names| names.into_bound_py_any(py)).transpose(),
        )
    }
}
