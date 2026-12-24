//! The words of all loaded languages and their probabilities.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

/// The probability of a word in one language.
#[derive(Clone, Copy)]
pub struct Entry {
    pub value: f64,
    pub language: u32,
}

/// What a factory has loaded.
#[pyclass(frozen, module = "oxiport_langdetect._core")]
#[derive(Default)]
pub struct Model {
    /// The number of files or texts it was loaded from, which is the length of each list of probabilities.
    size: usize,
    words: Vec<Box<str>>,
    /// Where the entries of each word start, and where the last ones end.
    starts: Vec<usize>,
    entries: Vec<Entry>,
    /// Words of one to three characters, the only ones that text is ever split into.
    short: HashMap<u64, u32>,
    other: HashMap<Box<str>, u32>,
}

/// The number that stands for up to three code points.
pub fn key(points: impl Iterator<Item = u32>) -> u64 {
    points.fold(0, |key, point| (key << 21) | u64::from(point + 1))
}

impl Model {
    pub fn find(&self, key: u64) -> Option<u32> {
        self.short.get(&key).copied()
    }

    /// Writes `weight` plus the probability of the word in each language into `row`.
    pub fn fill(&self, word: u32, weight: f64, row: &mut [f64]) {
        row.fill(weight + 0.0);
        for entry in self.entries_of(word as usize) {
            if let Some(slot) = row.get_mut(entry.language as usize) {
                *slot = weight + entry.value;
            }
        }
    }

    fn entries_of(&self, word: usize) -> &[Entry] {
        let range = self.starts.get(word).zip(self.starts.get(word + 1));
        range
            .and_then(|(&start, &end)| self.entries.get(start..end))
            .unwrap_or_default()
    }

    /// An empty model for this many files or texts.
    pub fn of_size(size: usize) -> Self {
        Self {
            size,
            ..Self::default()
        }
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Puts the probabilities of each word side by side, so that reading them is fast.
    pub fn pack(&mut self, read: Vec<(u32, Entry)>) {
        let mut ends = vec![0; self.words.len() + 1];
        for (word, _) in &read {
            if let Some(end) = ends.get_mut(*word as usize) {
                *end += 1;
            }
        }
        let mut total = 0;
        for end in &mut ends {
            total += *end;
            *end = total;
        }
        let blank = Entry {
            value: 0.0,
            language: 0,
        };
        self.entries = vec![blank; read.len()];
        for (word, entry) in read.into_iter().rev() {
            let Some(end) = ends.get_mut(word as usize) else {
                continue;
            };
            *end -= 1;
            if let Some(slot) = self.entries.get_mut(*end) {
                *slot = entry;
            }
        }
        self.starts = ends;
    }

    /// The number of a word, which is added if it is new.
    pub fn word(&mut self, word: &str) -> u32 {
        let new = self.words.len() as u32;
        let length = word.chars().take(4).count();
        let found = if (1..=3).contains(&length) {
            *self
                .short
                .entry(key(word.chars().map(u32::from)))
                .or_insert(new)
        } else if let Some(&found) = self.other.get(word) {
            found
        } else {
            self.other.insert(word.into(), new);
            new
        };
        if found == new {
            self.words.push(word.into());
        }
        found
    }
}

#[pymethods]
impl Model {
    #[getter]
    pub fn size(&self) -> usize {
        self.size
    }

    /// The dictionary `word_lang_prob_map` of the original.
    fn table<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let table = PyDict::new(py);
        let mut row = vec![0.0; self.size];
        for (word, text) in self.words.iter().enumerate() {
            row.fill(0.0);
            for entry in self.entries_of(word) {
                if let Some(slot) = row.get_mut(entry.language as usize) {
                    *slot = entry.value;
                }
            }
            table.set_item(&**text, PyList::new(py, &row)?)?;
            py.check_signals()?;
        }
        Ok(table)
    }
}
