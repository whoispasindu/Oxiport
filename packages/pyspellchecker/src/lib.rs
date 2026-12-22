//! Rust core of `oxiport-pyspellchecker`.
//!
//! Functions return `NotImplemented` for input they cannot reproduce exactly, and the Python
//! shim then runs the original algorithm.

mod check;
pub mod edits;
mod home;
pub mod index;
mod resource;

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PySet, PyString};

use check::should_check;
use edits::{Alphabet, Editor};
use index::WordIndex;

type Object = Py<PyAny>;

const MAX_DIRECT_LOOKUPS: u32 = 64;

fn text<'a>(value: &'a Bound<'_, PyAny>) -> Option<Cow<'a, str>> {
    value.cast_exact::<PyString>().ok()?.to_cow().ok()
}

fn is_lowercase(c: char) -> bool {
    c.is_ascii_lowercase() || c.to_lowercase().eq([c])
}

fn read_word(word: &Bound<'_, PyAny>, case_sensitive: bool) -> Option<Vec<char>> {
    let word: Vec<char> = text(word)?.chars().collect();
    (case_sensitive || word.iter().copied().all(is_lowercase)).then_some(word)
}

fn read_alphabet(letters: &Bound<'_, PySet>, case_sensitive: bool) -> Option<Alphabet> {
    let mut chars = Vec::with_capacity(letters.len());
    for letter in letters {
        let letter = text(&letter)?;
        let mut letter = letter.chars();
        let c = letter.next()?;
        if letter.next().is_some() || !(case_sensitive || is_lowercase(c)) {
            return None;
        }
        chars.push(c);
    }
    Some(Alphabet::new(chars))
}

struct Snapshot {
    words: Option<Arc<WordIndex>>,
    len: usize,
    last_key: Option<Object>,
    /// All words, if a program may have kept the dictionary to change it.
    keys: Option<Py<PyList>>,
}

fn last_key(dictionary: &Bound<'_, PyDict>) -> PyResult<Option<Object>> {
    let py = dictionary.py();
    let mut keys = dictionary
        .call_method0(intern!(py, "__reversed__"))?
        .try_iter()?;
    Ok(keys.next().transpose()?.map(Bound::unbind))
}

impl Snapshot {
    fn build(dictionary: &Bound<'_, PyDict>, is_exposed: bool) -> PyResult<Self> {
        let len = dictionary.len();
        let keys = is_exposed.then(|| dictionary.keys().unbind());
        let words = read_keys(dictionary)?;
        let words = dictionary
            .py()
            .detach(|| words.and_then(WordIndex::build))
            .map(Arc::new);
        Ok(Self {
            words,
            len,
            last_key: last_key(dictionary)?,
            keys,
        })
    }

    fn is_current(&self, dictionary: &Bound<'_, PyDict>, is_exposed: bool) -> PyResult<bool> {
        if self.len != dictionary.len() {
            return Ok(false);
        }
        if is_exposed {
            return match &self.keys {
                Some(keys) => dictionary.keys().eq(keys),
                None => Ok(false),
            };
        }
        Ok(match (&self.last_key, last_key(dictionary)?) {
            (Some(known), Some(key)) => known.is(&key),
            (None, None) => true,
            _ => false,
        })
    }
}

/// Lazily built index over the words of a dictionary.
#[pyclass(frozen, module = "oxiport_pyspellchecker._core")]
#[derive(Default)]
struct Index {
    snapshot: Mutex<Option<Arc<Snapshot>>>,
    direct_lookups: AtomicU32,
    is_exposed: AtomicBool,
}

impl Index {
    fn swap(&self, snapshot: Option<Arc<Snapshot>>) -> Option<Arc<Snapshot>> {
        let mut current = self.snapshot.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *current, snapshot)
    }

    fn current(&self) -> Option<Arc<Snapshot>> {
        self.snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn fresh(&self, dictionary: &Bound<'_, PyDict>) -> PyResult<Option<Arc<Snapshot>>> {
        let is_exposed = self.is_exposed.load(Ordering::Relaxed);
        match self.current() {
            Some(snapshot) if snapshot.is_current(dictionary, is_exposed)? => Ok(Some(snapshot)),
            _ => Ok(None),
        }
    }

    fn should_probe_directly(&self, dictionary: &Bound<'_, PyDict>) -> PyResult<bool> {
        Ok(self.is_exposed.load(Ordering::Relaxed)
            || self.fresh(dictionary)?.is_none()
                && self.direct_lookups.fetch_add(1, Ordering::Relaxed) < MAX_DIRECT_LOOKUPS)
    }

    fn words(&self, dictionary: &Bound<'_, PyDict>) -> PyResult<Option<Arc<WordIndex>>> {
        if let Some(snapshot) = self.fresh(dictionary)? {
            return Ok(snapshot.words.clone());
        }
        self.direct_lookups.store(0, Ordering::Relaxed);
        let snapshot = Arc::new(Snapshot::build(
            dictionary,
            self.is_exposed.load(Ordering::Relaxed),
        )?);
        self.swap(Some(Arc::clone(&snapshot)));
        Ok(snapshot.words.clone())
    }
}

#[pymethods]
impl Index {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> (Bound<'py, PyAny>, ()) {
        (slf.get_type().into_any(), ())
    }

    /// Discards the index so the next lookup rebuilds it.
    fn invalidate(&self) {
        self.swap(None);
        self.direct_lookups.store(0, Ordering::Relaxed);
    }

    /// Compares every word from now on, because a program got the dictionary and may change it.
    fn expose(&self) {
        self.is_exposed.store(true, Ordering::Relaxed);
    }

    /// Returns the corrections of an unknown word, `None` when there are none.
    ///
    /// `word` must already be lowercased unless `case_sensitive` is set.
    #[allow(clippy::too_many_arguments)]
    fn candidates(
        &self,
        py: Python<'_>,
        word: &Bound<'_, PyAny>,
        dictionary: &Bound<'_, PyDict>,
        letters: &Bound<'_, PySet>,
        case_sensitive: bool,
        longest_word: usize,
        distance: u8,
    ) -> PyResult<Object> {
        let (Some(word), Some(alphabet)) = (
            read_word(word, case_sensitive),
            read_alphabet(letters, case_sensitive),
        ) else {
            return Ok(py.NotImplemented());
        };
        let mut editor = Editor::default();
        let is_checked = should_check(py, &word, longest_word)?;
        let probed_directly = is_checked && self.should_probe_directly(dictionary)?;
        if probed_directly {
            let edits = editor.edits(&word, &alphabet);
            let found = keep_known(dictionary, edits.iter().map(Vec::as_slice), longest_word)?;
            if !found.is_empty() {
                return Ok(found.into_any().unbind());
            }
            if distance != 2 {
                return Ok(py.None());
            }
        }

        let Some(index) = self.words(dictionary)? else {
            return Ok(py.NotImplemented());
        };
        if is_checked && !probed_directly {
            let mut ids = Vec::new();
            index.collect_neighbours(&mut editor, &word, &alphabet, &mut ids);
            let found = keep_known(
                dictionary,
                ids.iter().map(|&id| index.word(id)),
                longest_word,
            )?;
            if !found.is_empty() {
                return Ok(found.into_any().unbind());
            }
        }
        if distance != 2 {
            return Ok(py.None());
        }

        let mut edits = Vec::new();
        for edit in neighbours(py, &mut editor, word, &alphabet, longest_word)? {
            if should_check(py, &edit, longest_word)? {
                edits.push(edit);
            }
        }
        let ids = py.detach(|| {
            let mut ids = Vec::new();
            for edit in &edits {
                index.collect_neighbours(&mut editor, edit, &alphabet, &mut ids);
            }
            ids.sort_unstable();
            ids.dedup();
            ids
        });
        let found = keep_known(
            dictionary,
            ids.iter().map(|&id| index.word(id)),
            longest_word,
        )?;
        if found.is_empty() {
            Ok(py.None())
        } else {
            Ok(found.into_any().unbind())
        }
    }
}

fn keep_known<'py, 'a>(
    dictionary: &Bound<'py, PyDict>,
    words: impl Iterator<Item = &'a [char]>,
    longest_word: usize,
) -> PyResult<Bound<'py, PySet>> {
    let py = dictionary.py();
    let found = PySet::empty(py)?;
    let mut buffer = String::new();
    for word in words {
        buffer.clear();
        buffer.extend(word);
        let text = PyString::new(py, &buffer);
        if dictionary.contains(&text)? && should_check(py, word, longest_word)? {
            found.add(text)?;
        }
    }
    Ok(found)
}

fn neighbours(
    py: Python<'_>,
    editor: &mut Editor,
    word: Vec<char>,
    alphabet: &Alphabet,
    longest_word: usize,
) -> PyResult<Vec<Vec<char>>> {
    if should_check(py, &word, longest_word)? {
        Ok(editor.edits(&word, alphabet))
    } else {
        Ok(vec![word])
    }
}

fn separator(mut is_used: impl FnMut(char) -> bool) -> Option<char> {
    ('\0'..' ').find(|&c| !is_used(c))
}

fn split<'py>(
    py: Python<'py>,
    joined: &str,
    separator: char,
    count: usize,
) -> PyResult<Bound<'py, PyAny>> {
    if count == 0 {
        return Ok(PyList::empty(py).into_any());
    }
    let separator = separator.encode_utf8(&mut [0; 4]).to_owned();
    PyString::new(py, joined).call_method1(intern!(py, "split"), (separator,))
}

fn read_keys(dictionary: &Bound<'_, PyDict>) -> PyResult<Option<Vec<String>>> {
    let py = dictionary.py();
    let keys = dictionary.keys();
    let Ok(joined) = PyString::new(py, "\n").call_method1(intern!(py, "join"), (&keys,)) else {
        return Ok(None);
    };
    let Some(joined) = text(&joined) else {
        return Ok(None);
    };
    if keys.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let words: Vec<String> = joined.split('\n').map(str::to_owned).collect();
    if words.len() == keys.len() {
        return Ok(Some(words));
    }
    Ok(keys
        .iter()
        .map(|key| text(&key).map(Cow::into_owned))
        .collect())
}

fn join(words: &[Vec<char>], separator: char) -> String {
    let mut joined = String::with_capacity(words.iter().map(|word| word.len() + 1).sum());
    for (i, word) in words.iter().enumerate() {
        if i > 0 {
            joined.push(separator);
        }
        joined.extend(word);
    }
    joined
}

/// Returns the set of all strings one edit away from `word`.
#[pyfunction]
fn edit_distance_1(
    py: Python<'_>,
    word: &Bound<'_, PyAny>,
    letters: &Bound<'_, PySet>,
    case_sensitive: bool,
    longest_word: usize,
) -> PyResult<Object> {
    let (Some(word), Some(alphabet)) = (
        read_word(word, case_sensitive),
        read_alphabet(letters, case_sensitive),
    ) else {
        return Ok(py.NotImplemented());
    };
    let Some(separator) = separator(|c| word.contains(&c) || alphabet.contains(c)) else {
        return Ok(py.NotImplemented());
    };
    let edits = neighbours(py, &mut Editor::default(), word, &alphabet, longest_word)?;
    let joined = join(&edits, separator);
    let edits = split(py, &joined, separator, edits.len())?;
    Ok(py.get_type::<PySet>().call1((edits,))?.unbind())
}

/// Whether at least one of `others` is at most one edit away from `word`.
#[pyfunction]
fn is_near(word: &str, others: &Bound<'_, PySet>) -> PyResult<bool> {
    let word: Vec<char> = word.chars().collect();
    for other in others {
        let other: Vec<char> = other.extract::<Cow<'_, str>>()?.chars().collect();
        if edits::are_near(&word, &other) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Returns the list of all strings reached by two successive edits of `word`.
#[pyfunction]
fn edit_distance_2(
    py: Python<'_>,
    word: &Bound<'_, PyAny>,
    letters: &Bound<'_, PySet>,
    case_sensitive: bool,
    longest_word: usize,
) -> PyResult<Object> {
    let (Some(word), Some(alphabet)) = (
        read_word(word, case_sensitive),
        read_alphabet(letters, case_sensitive),
    ) else {
        return Ok(py.NotImplemented());
    };
    let Some(separator) = separator(|c| word.contains(&c) || alphabet.contains(c)) else {
        return Ok(py.NotImplemented());
    };
    let mut editor = Editor::default();
    let mut joined = String::new();
    let mut count = 0;
    for first in neighbours(py, &mut editor, word, &alphabet, longest_word)? {
        let edits = neighbours(py, &mut editor, first, &alphabet, longest_word)?;
        if edits.is_empty() {
            continue;
        }
        if count > 0 {
            joined.push(separator);
        }
        joined.push_str(&join(&edits, separator));
        count += edits.len();
    }
    Ok(split(py, &joined, separator, count)?.unbind())
}

fn filter_words(
    words: &Bound<'_, PyList>,
    dictionary: &Bound<'_, PyDict>,
    case_sensitive: bool,
    longest_word: usize,
    want_known: bool,
) -> PyResult<Object> {
    let py = words.py();
    let found = PySet::empty(py)?;
    for word in words {
        if !word.is_exact_instance_of::<PyString>() {
            return Ok(py.NotImplemented());
        }
        let key = if case_sensitive {
            word.clone()
        } else {
            word.call_method0(intern!(py, "lower"))?
        };
        if dictionary.contains(&key)? != want_known {
            continue;
        }
        let checked = if want_known { &key } else { &word };
        let Some(checked) = text(checked) else {
            return Ok(py.NotImplemented());
        };
        let checked: Vec<char> = checked.chars().collect();
        if should_check(py, &checked, longest_word)? {
            found.add(key)?;
        }
    }
    Ok(found.into_any().unbind())
}

/// Returns the subset of `words` in the dictionary.
#[pyfunction]
fn known(
    words: &Bound<'_, PyList>,
    dictionary: &Bound<'_, PyDict>,
    case_sensitive: bool,
    longest_word: usize,
) -> PyResult<Object> {
    filter_words(words, dictionary, case_sensitive, longest_word, true)
}

/// Returns the subset of `words` missing from the dictionary.
#[pyfunction]
fn unknown(
    words: &Bound<'_, PyList>,
    dictionary: &Bound<'_, PyDict>,
    case_sensitive: bool,
    longest_word: usize,
) -> PyResult<Object> {
    filter_words(words, dictionary, case_sensitive, longest_word, false)
}

/// Parses a gzipped JSON word frequency list whose words are all lowercase.
///
/// Returns the words and their counts as two lists.
#[pyfunction]
fn parse_resource(py: Python<'_>, compressed: &Bound<'_, PyBytes>) -> PyResult<Object> {
    let compressed = compressed.as_bytes();
    let Some(parsed) = py.detach(|| resource::parse(compressed)) else {
        return Ok(py.NotImplemented());
    };
    let words = split(py, &parsed.words, resource::SEPARATOR, parsed.counts.len())?;
    Ok((words, PyList::new(py, parsed.counts)?)
        .into_pyobject(py)?
        .into_any()
        .unbind())
}

/// Returns a string of the distinct characters of `joined`.
#[pyfunction]
fn distinct_chars(py: Python<'_>, joined: &Bound<'_, PyAny>) -> Object {
    let Some(joined) = text(joined) else {
        return py.NotImplemented();
    };
    let mut seen_ascii = [false; 128];
    let mut others = HashSet::new();
    let mut distinct = String::new();
    for c in joined.chars() {
        let is_new = match seen_ascii.get_mut(c as usize) {
            Some(seen) => !std::mem::replace(seen, true),
            None => others.insert(c),
        };
        if is_new {
            distinct.push(c);
        }
    }
    PyString::new(py, &distinct).into_any().unbind()
}

#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::home::is_home;
    #[pymodule_export]
    use super::{
        Index, distinct_chars, edit_distance_1, edit_distance_2, is_near, known, parse_resource,
        unknown,
    };

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
