//! The settings of one call, and what stops the Rust code.

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::interrupt::Watch;
use crate::refs::Refs;

/// Why the Rust code can not finish.
pub enum Stop {
    /// The Python code has to do the work.
    Decline,
    /// An error that has to reach the program.
    Error(PyErr),
}

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Stop::Error(error)
    }
}

pub type Outcome<T> = Result<T, Stop>;

pub const HTML: u32 = 1;
pub const TYPOGRAPHER: u32 = 1 << 1;
pub const XHTML: u32 = 1 << 2;
pub const BREAKS: u32 = 1 << 3;
pub const STORE_LABELS: u32 = 1 << 4;
pub const TASKLISTS: u32 = 1 << 5;
pub const ALERTS: u32 = 1 << 6;
pub const EDITABLE: u32 = 1 << 7;
pub const SINGLE_TILDE: u32 = 1 << 8;
pub const DEFINITIONS: u32 = 1 << 9;

/// How deep the Rust code follows nested text. Deeper text is left to Python.
pub const MAX_DEPTH: usize = 100;

/// The options and the rules that are turned on.
pub struct Config {
    pub flags: u32,
    pub max_nesting: i64,
    pub core: u32,
    pub block: u32,
    pub inline: u32,
    pub post: u32,
    pub quotes: Option<[Py<PyString>; 4]>,
}

impl Config {
    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}

/// What all parts of one parse share.
pub struct Context<'c> {
    pub config: &'c Config,
    pub refs: Refs,
    pub watch: Watch,
    pub depth: usize,
    pub deepest: usize,
}

impl<'c> Context<'c> {
    pub fn new(config: &'c Config, refs: Refs) -> Self {
        Context {
            config,
            refs,
            watch: Watch::default(),
            depth: 0,
            deepest: 0,
        }
    }

    /// Counts one more level of nesting.
    pub fn enter(&mut self) -> Outcome<()> {
        if self.depth >= MAX_DEPTH {
            return Err(Stop::Decline);
        }
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
        Ok(())
    }

    pub fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}
