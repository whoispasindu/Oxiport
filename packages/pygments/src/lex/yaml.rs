//! The indentation levels of YAML, which the original tracks with functions in Python.

use pyo3::prelude::*;

use super::engine::Token;
use crate::kind::Kind;

/// What a rule of the YAML lexer does with the indentation.
pub struct Indent {
    step: Step,
    kind: Kind,
    /// The type of the text that is too much, or of the content after the indentation.
    other: Kind,
}

enum Step {
    /// Do not produce empty tokens.
    Something,
    Reset,
    /// Remember a possible level, at the start of a line or later.
    Start,
    Save,
    /// Use the remembered level, for text that takes part in the indentation or not.
    Set,
    SetImplicit,
    /// Set the level of a block scalar from its header.
    ScalarHeader,
    /// An empty line in a block scalar.
    ScalarEmpty,
    /// The indentation of a line in a block scalar, or in a plain one.
    ScalarLine,
    PlainLine,
}

/// The levels so far. Outside of any block, the level is -1.
pub struct Levels {
    outer: Vec<isize>,
    now: isize,
    next: isize,
    scalar: Option<isize>,
}

/// The text that a rule matched.
pub struct Matched {
    pub start: usize,
    pub end: usize,
    /// The digit in the header of a block scalar.
    pub digit: Option<isize>,
}

impl Indent {
    /// Read the note that a function of the YAML lexer carries.
    pub fn read(note: &Bound<'_, PyAny>) -> PyResult<Option<Self>> {
        let (name, kind, other): (String, Bound<'_, PyAny>, Bound<'_, PyAny>) = note.extract()?;
        let step = match name.as_str() {
            "something" => Step::Something,
            "reset" => Step::Reset,
            "start" => Step::Start,
            "save" => Step::Save,
            "set" => Step::Set,
            "set implicit" => Step::SetImplicit,
            "scalar header" => Step::ScalarHeader,
            "scalar empty" => Step::ScalarEmpty,
            "scalar line" => Step::ScalarLine,
            "plain line" => Step::PlainLine,
            _ => return Ok(None),
        };
        Ok(Some(Self {
            step,
            kind: Kind::of(&kind),
            other: Kind::of(&other),
        }))
    }
}

impl Levels {
    /// The levels of a new context of the YAML lexer, or None for any other context.
    pub fn of(context: &Bound<'_, PyAny>) -> PyResult<Option<Self>> {
        let class = context.get_type();
        if class.name()? != "YamlLexerContext" || class.module()? != "oxiport_pygments.lexers.data"
        {
            return Ok(None);
        }
        let new = Self::default();
        let is_new = context.getattr("indent_stack")?.eq(&new.outer)?
            && context.getattr("indent")?.eq(new.now)?
            && context.getattr("next_indent")?.eq(new.next)?
            && context.getattr("block_scalar_indent")?.eq(new.scalar)?;
        Ok(is_new.then_some(new))
    }
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            outer: Vec::new(),
            now: -1,
            next: 0,
            scalar: None,
        }
    }
}

impl Levels {
    /// Add the tokens of a rule. Return false if the block ends here, before the matched text.
    pub fn apply(&mut self, indent: &Indent, matched: &Matched, tokens: &mut Vec<Token>) -> bool {
        let length = (matched.end - matched.start).cast_signed();
        let mut own = length;
        match indent.step {
            Step::Something => {}
            Step::Reset => *self = Self::default(),
            Step::Start => own = self.start_line(length),
            Step::Save => self.next += length,
            Step::Set | Step::SetImplicit => {
                if self.now < self.next {
                    self.outer.push(self.now);
                    self.now = self.next;
                }
                if matches!(indent.step, Step::Set) {
                    self.next += length;
                }
            }
            Step::ScalarHeader => {
                self.scalar = matched.digit.map(|digit| self.now.max(0) + digit);
            }
            Step::ScalarEmpty => own = self.scalar.map_or(length, |scalar| scalar.min(length)),
            Step::ScalarLine => {
                let least = self.scalar.unwrap_or(self.now.max(0) + 1);
                if length < least {
                    return false;
                }
                self.scalar.get_or_insert(length);
            }
            Step::PlainLine if length <= self.now => return false,
            Step::PlainLine => {}
        }
        let middle = matched.start + own.unsigned_abs();
        for (start, end, kind) in [
            (matched.start, middle, indent.kind),
            (middle, matched.end, indent.other),
        ] {
            if start < end {
                tokens.push(Token { start, end, kind });
            }
        }
        true
    }

    /// Leave the levels that end with a line. Return how much of its indentation is right.
    fn start_line(&mut self, length: isize) -> isize {
        self.next = length;
        if length >= self.now {
            return length;
        }
        while length < self.now {
            self.now = self.outer.pop().unwrap_or(-1);
        }
        match self.now {
            -1 => (length - 1).max(0),
            now => now,
        }
    }
}
