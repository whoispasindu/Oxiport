//! The keywords that the lexer knows.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::kind::Kind;

/// A fixed copy of the keyword dictionaries of a `Lexer`.
#[pyclass(frozen, module = "oxiport_sqlparse._core")]
pub struct Lexicon {
    kinds: HashMap<String, Kind>,
    longest: usize,
}

#[pymethods]
impl Lexicon {
    /// Copy the dictionaries, in the order in which words are looked up. Returns None for unusual ones.
    #[staticmethod]
    fn build(dictionaries: Vec<Bound<'_, PyDict>>) -> PyResult<Option<Self>> {
        let mut kinds = HashMap::new();
        for (word, kind) in dictionaries.iter().flatten() {
            let (Ok(word), Some(kind)) = (word.extract::<String>(), Kind::from_py(&kind)?) else {
                return Ok(None);
            };
            kinds.entry(word).or_insert(kind);
        }
        let longest = kinds.keys().map(String::len).max().unwrap_or_default();
        Ok(Some(Self { kinds, longest }))
    }
}

impl Lexicon {
    /// The kind of a word, whatever its case. Unknown words are names.
    pub fn find(&self, word: &str) -> Kind {
        let found = if word.is_ascii() {
            (word.len() <= self.longest)
                .then(|| self.kinds.get(&word.to_ascii_uppercase()))
                .flatten()
        } else {
            self.kinds.get(&word.to_uppercase())
        };
        found.copied().unwrap_or(Kind::Name)
    }
}
