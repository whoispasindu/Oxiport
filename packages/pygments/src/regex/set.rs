//! Sets of characters.
//!
//! The answers for characters outside ASCII come from Python's `re`, which knows the Unicode version of the running
//! Python. They are kept for the next time.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use pyo3::prelude::*;

use super::bytes::FirstBytes;

/// `re.IGNORECASE`.
pub const IGNORE_CASE: i32 = 2;

const PAGE: u32 = 256;

type Page = [u64; 4];

/// The oracles that are in use, by their source and flags.
#[derive(Default)]
struct Known {
    oracles: HashMap<(String, i32), Weak<Oracle>>,
    /// The number of oracles after which to look for unused ones.
    most: usize,
}

/// A set of characters.
#[derive(Clone)]
pub struct Set {
    pub ascii: u128,
    pub wide: Wide,
}

/// The characters of a set outside ASCII.
#[derive(Clone)]
pub enum Wide {
    None,
    All,
    Ask(Arc<Oracle>),
}

impl Set {
    /// Only one ASCII character.
    pub fn one(ch: char) -> Self {
        Self {
            ascii: ascii_range(ch, ch),
            wide: Wide::None,
        }
    }

    pub fn has(&self, ch: char) -> PyResult<bool> {
        Ok(match u32::from(ch) {
            code if code < 128 => self.ascii >> code & 1 == 1,
            code => match &self.wide {
                Wide::None => false,
                Wide::All => true,
                Wide::Ask(oracle) => oracle.has(code)?,
            },
        })
    }

    pub fn has_ascii(&self, byte: u8) -> bool {
        self.ascii >> (byte & 127) & 1 == 1
    }

    pub fn first_bytes(&self) -> FirstBytes {
        FirstBytes::of_set(self.ascii, !matches!(self.wide, Wide::None))
    }

    /// The characters of `\w`.
    pub fn word() -> &'static Self {
        static WORD: OnceLock<Set> = OnceLock::new();
        WORD.get_or_init(|| Self {
            ascii: ascii_where(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
            wide: Wide::Ask(Oracle::new("\\w", 0)),
        })
    }
}

impl Set {
    /// The characters that are in any of some sets.
    pub fn any(sets: &[Self]) -> Self {
        let mut sources = Vec::new();
        let mut has_all = false;
        for set in sets {
            match &set.wide {
                Wide::None => {}
                Wide::All => has_all = true,
                Wide::Ask(oracle) if oracle.flags == 0 => sources.push(oracle.source.clone()),
                Wide::Ask(oracle) => sources.push(format!("(?i:{})", oracle.source)),
            }
        }
        Self {
            ascii: sets.iter().fold(0, |ascii, set| ascii | set.ascii),
            wide: match sources.as_slice() {
                _ if has_all => Wide::All,
                [] => Wide::None,
                sources => Wide::Ask(Oracle::new(&sources.join("|"), 0)),
            },
        }
    }
}

/// The ASCII characters for which a test is true, as bits.
pub fn ascii_where(test: impl Fn(u8) -> bool) -> u128 {
    (0..128)
        .filter(|&byte| test(byte))
        .fold(0, |bits, byte| bits | 1 << byte)
}

/// The ASCII characters of a range, as bits.
pub fn ascii_range(low: char, high: char) -> u128 {
    let (low, high) = (u32::from(low), u32::from(high).min(127));
    if low > high {
        return 0;
    }
    u128::MAX >> (127 - (high - low)) << low
}

/// Asks Python which characters are in a set.
pub struct Oracle {
    source: String,
    flags: i32,
    pages: Mutex<HashMap<u32, Page>>,
    recent: Box<[OnceLock<Page>; 48]>,
}

impl Oracle {
    /// The oracle for the source of a set, such as `[^\w-]`.
    pub fn new(source: &str, flags: i32) -> Arc<Self> {
        static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
        let known = KNOWN.get_or_init(Mutex::default);
        let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (source.to_owned(), flags);
        if let Some(oracle) = known.oracles.get(&key).and_then(Weak::upgrade) {
            return oracle;
        }
        let oracle = Arc::new(Self {
            source: source.to_owned(),
            flags,
            pages: Mutex::default(),
            recent: Box::new([const { OnceLock::new() }; 48]),
        });
        known.oracles.insert(key, Arc::downgrade(&oracle));
        if known.oracles.len() > known.most {
            known.oracles.retain(|_, oracle| oracle.strong_count() > 0);
            known.most = known.oracles.len() * 2 + 1000;
        }
        oracle
    }

    pub fn has(&self, code: u32) -> PyResult<bool> {
        let number = code / PAGE;
        let page = match self.recent.get(number as usize) {
            Some(slot) => match slot.get() {
                Some(page) => *page,
                None => {
                    let page = self.ask(number)?;
                    *slot.get_or_init(|| page)
                }
            },
            None => self.other_page(number)?,
        };
        let bits = page.get((code % PAGE / 64) as usize);
        Ok(bits.is_some_and(|bits| bits >> (code % 64) & 1 == 1))
    }

    /// The ASCII characters in the set.
    pub fn ascii(&self) -> PyResult<u128> {
        let [low, high, ..] = self.ask(0)?;
        Ok(u128::from(high) << 64 | u128::from(low))
    }

    fn other_page(&self, number: u32) -> PyResult<Page> {
        let lock = || self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let known = lock().get(&number).copied();
        if let Some(page) = known {
            return Ok(page);
        }
        let page = self.ask(number)?;
        lock().insert(number, page);
        Ok(page)
    }

    fn ask(&self, number: u32) -> PyResult<Page> {
        Python::attach(|py| self.ask_python(py, number))
    }

    fn ask_python(&self, py: Python<'_>, number: u32) -> PyResult<Page> {
        let start = number * PAGE;
        let text: String = (start..start + PAGE).filter_map(char::from_u32).collect();
        let found: Vec<char> = py
            .import("re")?
            .call_method1("compile", (&self.source, self.flags))?
            .call_method1("findall", (text,))?
            .extract()?;
        let mut page = Page::default();
        for code in found.into_iter().map(|ch| u32::from(ch) % PAGE) {
            if let Some(bits) = page.get_mut((code / 64) as usize) {
                *bits |= 1 << (code % 64);
            }
        }
        Ok(page)
    }
}
