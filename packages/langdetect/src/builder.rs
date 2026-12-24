//! Collects profiles into a model. A profile that it cannot take is left to the original code, which then starts over.

use pyo3::prelude::*;

use crate::model::{Entry, Model};
use crate::profile::{Profile, parse};

/// What a factory is loading.
#[pyclass(module = "oxiport_langdetect._core")]
pub struct Builder {
    model: Model,
    names: Vec<String>,
    /// The probabilities as they were read, with the number of their word.
    read: Vec<(u32, Entry)>,
    /// The position in `read` of the latest probability of each word.
    latest: Vec<usize>,
}

impl Builder {
    fn add(&mut self, profile: Profile<'_>) -> Option<()> {
        let language = self.names.len();
        if language >= self.model.size() || self.names.iter().any(|name| *name == profile.name) {
            return None;
        }
        self.names.push(profile.name.into_owned());
        for (word, count) in &profile.freq {
            let id = self.model.word(word);
            let length = word.chars().take(4).count();
            if (1..=3).contains(&length) {
                let total = *profile.n_words.get(length - 1).filter(|n| **n != 0)?;
                let value = *count as f64 / total as f64;
                let language = language as u32;
                self.set(id, Entry { value, language });
            }
        }
        Some(())
    }

    /// A word that is in a profile twice keeps the last probability.
    fn set(&mut self, word: u32, entry: Entry) {
        self.latest.resize(self.model.len(), usize::MAX);
        let Some(latest) = self.latest.get_mut(word as usize) else {
            return;
        };
        match self.read.get_mut(*latest) {
            Some((_, old)) if old.language == entry.language => *old = entry,
            _ => {
                *latest = self.read.len();
                self.read.push((word, entry));
            }
        }
    }
}

#[pymethods]
impl Builder {
    #[new]
    fn new(size: usize) -> Self {
        Self {
            model: Model::of_size(size),
            names: Vec::new(),
            read: Vec::new(),
            latest: Vec::new(),
        }
    }

    fn add_text(&mut self, text: &Bound<'_, PyAny>) -> bool {
        let Ok(text) = text.extract::<String>() else {
            return false;
        };
        parse(&text).and_then(|profile| self.add(profile)).is_some()
    }

    fn add_bytes(&mut self, data: &[u8]) -> bool {
        let text = std::str::from_utf8(data).ok();
        text.and_then(parse)
            .and_then(|profile| self.add(profile))
            .is_some()
    }

    fn names(&self) -> Vec<String> {
        self.names.clone()
    }

    fn finish(&mut self) -> Model {
        self.model.pack(std::mem::take(&mut self.read));
        std::mem::take(&mut self.model)
    }
}
