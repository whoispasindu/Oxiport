//! Character classification, folding, and normalization learned from Python.

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

use crate::stop::{Step, Stop};

const WORD: u8 = 1;
const DIGIT: u8 = 2;
const SPACE: u8 = 4;
const ALPHA: u8 = 8;
const NUMBER: u8 = 16;
const MAX_LEARNED: usize = 100_000;

/// Text represented as Unicode scalar values.
pub type Text = Vec<char>;

#[derive(Clone, Debug)]
struct Info {
    kinds: u8,
    digit: i8,
    fold: char,
    normal: Box<[char]>,
}

/// Character facts matching the active Python runtime's Unicode tables.
pub struct Chars {
    ascii: [u8; 128],
    extra: HashMap<char, Option<Info>>,
}

static TABLE: LazyLock<RwLock<Chars>> = LazyLock::new(|| RwLock::new(Chars::ascii()));
static DESCRIBE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

impl Chars {
    /// Returns a table populated with Python's classification rules for ASCII.
    pub fn ascii() -> Self {
        let mut ascii = [0u8; 128];
        for (code, slot) in ascii.iter_mut().enumerate() {
            let Ok(b) = u8::try_from(code) else {
                continue;
            };
            let mut mask = 0;
            if b.is_ascii_alphabetic() {
                mask |= WORD | ALPHA;
            } else if b.is_ascii_digit() {
                mask |= WORD | DIGIT | NUMBER;
            } else if b == b'_' {
                mask |= WORD;
            }
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c | 0x1c..=0x1f) {
                mask |= SPACE;
            }
            *slot = mask;
        }
        Self {
            ascii,
            extra: HashMap::new(),
        }
    }

    /// Returns whether `c` matches regex `\w`.
    pub fn is_word(&self, c: char) -> bool {
        self.has_kind(c, WORD)
    }

    /// Returns whether `c` matches regex `\d`.
    pub fn is_digit(&self, c: char) -> bool {
        self.has_kind(c, DIGIT)
    }

    /// Returns whether `c` matches regex `\s`.
    pub fn is_space(&self, c: char) -> bool {
        self.has_kind(c, SPACE)
    }

    /// Returns whether `c.isalpha()` is true in Python.
    pub fn is_alpha(&self, c: char) -> bool {
        self.has_kind(c, ALPHA)
    }

    /// Returns whether `c.isdigit()` is true in Python.
    pub fn is_number(&self, c: char) -> bool {
        self.has_kind(c, NUMBER)
    }

    /// Returns the character used for equality under regex `IGNORECASE`.
    pub fn fold(&self, c: char) -> char {
        if c.is_ascii() {
            return c.to_ascii_lowercase();
        }
        self.extra
            .get(&c)
            .and_then(Option::as_ref)
            .map_or_else(|| fold_char(c), |info| info.fold)
    }

    /// Returns whether `text` starts with `word`, which must be folded, under regex `IGNORECASE`.
    pub fn starts_with(&self, text: &[char], word: &str) -> bool {
        let mut rest = text.iter();
        word.chars()
            .all(|expected| rest.next().is_some_and(|&c| self.fold(c) == expected))
    }

    /// Applies `utils.normalize_unicode` (NFKD without category `Mn`) per character.
    pub fn normalize(&self, text: &[char]) -> Text {
        let mut out = Vec::with_capacity(text.len());
        for &c in text {
            if c.is_ascii() {
                out.push(c);
            } else if let Some(Some(info)) = self.extra.get(&c) {
                out.extend_from_slice(&info.normal);
            } else {
                out.push(c);
            }
        }
        out
    }

    /// Translates every decimal digit in `text` to its ASCII digit.
    pub fn ascii_digits(&self, text: &[char]) -> Text {
        let mut out = Vec::with_capacity(text.len());
        for &c in text {
            if !c.is_ascii()
                && let Some(Some(info)) = self.extra.get(&c)
                && let Ok(digit) = u8::try_from(info.digit)
                && digit <= 9
            {
                out.push(char::from(b'0'.saturating_add(digit)));
            } else {
                out.push(c);
            }
        }
        out
    }

    fn unknown(&self, texts: &[&[char]]) -> Step<Vec<char>> {
        let mut unknown = Vec::new();
        for &c in texts.iter().copied().flatten().filter(|c| !c.is_ascii()) {
            match self.extra.get(&c) {
                Some(Some(_)) => {}
                Some(None) => return Err(Stop::Decline),
                None => unknown.push(c),
            }
        }
        Ok(unknown)
    }

    fn has_kind(&self, c: char, bit: u8) -> bool {
        let mask = if c.is_ascii() {
            self.ascii.get(c as usize).copied().unwrap_or(0)
        } else {
            self.extra
                .get(&c)
                .and_then(Option::as_ref)
                .map_or(0, |info| info.kinds)
        };
        mask & bit != 0
    }
}

/// Converts `text` to lowercase using whole-string Unicode mapping.
pub fn lower(text: &[char]) -> Text {
    if text.iter().all(char::is_ascii) {
        return text.iter().map(char::to_ascii_lowercase).collect();
    }
    string_of(text).to_lowercase().chars().collect()
}

/// Converts a UTF-8 string slice into a character vector.
pub fn text_of(s: &str) -> Text {
    s.chars().collect()
}

/// Converts a character slice into an owned UTF-8 string.
pub fn string_of(t: &[char]) -> String {
    t.iter().collect()
}

/// Learns every character of `texts` and their lowercase and normalized forms,
/// then runs `run` against the table. Declines if any character is unusable.
pub fn with_chars<T>(
    py: Python<'_>,
    texts: &[&[char]],
    run: impl FnOnce(&Chars) -> Step<T>,
) -> Step<T> {
    loop {
        let table = TABLE.read().map_err(|_| Stop::Decline)?;
        let unknown = table.unknown(texts)?;
        if unknown.is_empty() {
            return run(&table);
        }
        if table.extra.len() > MAX_LEARNED {
            return Err(Stop::Decline);
        }
        drop(table);
        let learned = learn(py, unknown)?;
        let mut table = TABLE.write().map_err(|_| Stop::Decline)?;
        table.extra.extend(learned);
    }
}

fn learn(py: Python<'_>, mut pending: Vec<char>) -> Step<HashMap<char, Option<Info>>> {
    let describe = DESCRIBE.import(py, "oxiport_dateparser._chars", "describe")?;
    let mut learned = HashMap::new();
    while let Some(c) = pending.pop() {
        if c.is_ascii() || learned.contains_key(&c) {
            continue;
        }
        let info = fetch(describe, c)?;
        if let Some(info) = &info {
            pending.extend(info.normal.iter().copied().chain(c.to_lowercase()));
            if c == 'Σ' {
                pending.push('ς');
            }
        }
        learned.insert(c, info);
    }
    Ok(learned)
}

fn fetch(describe: &Bound<'_, PyAny>, c: char) -> Step<Option<Info>> {
    let described: Option<(u8, i8, String)> = describe.call1((c,))?.extract()?;
    Ok(described.map(|(kinds, digit, normal)| Info {
        kinds,
        digit,
        fold: fold_char(c),
        normal: normal.chars().collect(),
    }))
}

/// The case folding used by `Chars::fold`, for text that is not in the table.
pub(crate) fn fold_char(c: char) -> char {
    let mut lowered = c.to_lowercase();
    let first = lowered.next().unwrap_or(c);
    let single = if lowered.next().is_none() { first } else { c };
    if single == 'ς' { 'σ' } else { single }
}
