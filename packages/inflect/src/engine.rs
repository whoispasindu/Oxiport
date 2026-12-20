//! Core engine state, count modes, user rules, and input validation.

/// Marker returned when input falls outside the Rust fast path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Declined;

/// Result of a Rust inflection call, or `Err(Declined)` to fall back to Python.
pub type Answer<T> = Result<T, Declined>;

/// Normalized count corresponding to Python `get_count`'s `""`, `1`, and `2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Unset,
    One,
    Many,
}

/// Classical inflection mode flags.
#[derive(Debug, Clone, Copy)]
pub struct Modes {
    pub all: bool,
    pub zero: bool,
    pub herd: bool,
    pub names: bool,
    pub persons: bool,
    pub ancient: bool,
}

impl Modes {
    pub(crate) const ALL: Self = Self {
        all: true,
        zero: true,
        herd: true,
        names: true,
        persons: true,
        ancient: true,
    };

    pub(crate) const NONE: Self = Self {
        all: false,
        zero: false,
        herd: false,
        names: false,
        persons: false,
        ancient: false,
    };
}

/// A plain user-defined inflection rule.
#[derive(Debug, Clone)]
pub struct Rule {
    pub pattern: String,
    pub replacement: Option<String>,
}

/// Snapshot of an inflection engine's configuration and user rules.
#[derive(Clone)]
pub struct Engine {
    pub modes: Modes,
    pub default: Count,
    pub gender: String,
    pub preserve: Vec<String>,
    pub nouns: Vec<Rule>,
    pub singulars: Vec<Rule>,
    pub verbs: Vec<Rule>,
    pub adjectives: Vec<Rule>,
    pub articles: Vec<Rule>,
}

impl Engine {
    pub(crate) fn resolve_count(&self, count: Count) -> Count {
        match count {
            Count::Unset => self.default,
            other => other,
        }
    }

    pub(crate) fn ud_match<'a>(&self, word: &str, rules: &'a [Rule]) -> Option<&'a str> {
        for rule in rules.iter().rev() {
            if rule.pattern.eq_ignore_ascii_case(word) {
                return rule.replacement.as_deref();
            }
        }
        None
    }
}

/// Returns true if `text` is short printable ASCII without `|`.
pub fn plain(text: &str) -> bool {
    text.len() <= 200 && text.bytes().all(|b| matches!(b, 0x20..=0x7e) && b != b'|')
}
