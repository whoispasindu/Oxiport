//! The place in the text, and the ways to look around it.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use pyo3::prelude::*;

use crate::chars::is_space;
use crate::rows::Quotes;
use crate::stop::{Outcome, Stop};
use crate::text::Text;

const MOST_FRAMES: usize = 350;
const PAUSE: usize = 1 << 24;
const EFFORT: isize = 100;
const AROUND: isize = 10;

/// Where a value stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// It is the key of an object.
    Key,
    /// It is a value in an object.
    Member,
    /// It is in an array.
    Array,
}

/// How to repair.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Refuse the text instead of guessing.
    pub strict: bool,
    /// Give the same result for the start of a text as for the whole.
    pub stable: bool,
    /// Try to read the rest as valid JSON.
    pub suffix: bool,
}

/// A repair that was made: what it was, and the text around it.
#[derive(Debug)]
pub struct Note {
    /// What was done.
    pub text: Cow<'static, str>,
    /// The text around the place.
    pub context: Text,
}

/// Reads broken JSON.
#[derive(Debug)]
pub struct Parser {
    text: Vec<char>,
    end: Cell<isize>,
    /// The place of the next character.
    pub index: isize,
    /// What the values around this place are.
    pub context: Vec<Place>,
    /// Places that the next value gets.
    pub deferred: Vec<Place>,
    /// How to repair.
    pub options: Options,
    /// Whether the rest was tried as valid JSON.
    pub tried_suffix: bool,
    /// The quotes found by the last look through an array.
    pub quotes: Option<Quotes>,
    /// Whether member lines follow the commas that were looked at.
    pub member_lines: HashMap<isize, bool>,
    /// The repairs, if someone wants to know them.
    pub notes: Option<Vec<Note>>,
    /// The error that ended the work.
    pub error: RefCell<Option<PyErr>>,
    /// Whether only the original Python code can tell what a part of the text means.
    pub is_given_up: Cell<bool>,
    effort: Cell<usize>,
    frames: usize,
    deepest: usize,
}

impl Parser {
    /// Starts at the beginning of a text.
    pub fn new(text: Vec<char>, options: Options, logging: bool) -> Self {
        Self {
            end: Cell::new(text.len().cast_signed()),
            text,
            index: 0,
            context: Vec::new(),
            deferred: Vec::new(),
            options,
            tried_suffix: false,
            quotes: None,
            member_lines: HashMap::new(),
            notes: logging.then(Vec::new),
            error: RefCell::new(None),
            is_given_up: Cell::new(false),
            effort: Cell::new(0),
            frames: 0,
            deepest: 0,
        }
    }

    /// How many calls deep the original gets for this text.
    pub fn deepest(&self) -> usize {
        self.deepest
    }

    /// Counts the calls that the original makes inside each other, and leaves deep texts to it.
    pub fn nest<T>(
        &mut self,
        calls: usize,
        work: impl FnOnce(&mut Self) -> Outcome<T>,
    ) -> Outcome<T> {
        self.work(EFFORT);
        self.frames += calls;
        self.deepest = self.deepest.max(self.frames);
        if self.frames > MOST_FRAMES {
            return Err(Stop::LeaveToPython);
        }
        let result = work(self);
        self.frames -= calls;
        result
    }

    /// Does some work with another place around it.
    pub fn within<T>(
        &mut self,
        place: Place,
        work: impl FnOnce(&mut Self) -> Outcome<T>,
    ) -> Outcome<T> {
        self.context.push(place);
        let result = work(self)?;
        self.context.pop();
        Ok(result)
    }

    /// Whether the innermost place is this one.
    pub fn is_in(&self, place: Place) -> bool {
        self.context.last() == Some(&place)
    }

    /// Whether this is one of the places around.
    pub fn is_inside(&self, place: Place) -> bool {
        self.context.contains(&place)
    }

    /// The length of the text.
    pub fn end(&self) -> isize {
        self.end.get()
    }

    /// The whole text.
    pub fn whole(&self) -> &[char] {
        &self.text
    }

    /// The character at an index, which counts from the end if it is negative.
    pub fn get(&self, index: isize) -> Option<char> {
        let index = if index < 0 { index + self.end() } else { index };
        if index >= self.end() {
            return None;
        }
        self.text.get(usize::try_from(index).ok()?).copied()
    }

    /// The character some places after the next one.
    pub fn at(&self, offset: isize) -> Option<char> {
        self.get(self.index + offset)
    }

    /// The next character.
    pub fn here(&self) -> Option<char> {
        self.get(self.index)
    }

    /// A part of the text, with the limits of a slice in Python.
    pub fn slice(&self, start: isize, stop: isize) -> &[char] {
        let limit = |index: isize| {
            let index = if index < 0 { index + self.end() } else { index };
            usize::try_from(index.min(self.end())).unwrap_or(0)
        };
        self.text.get(limit(start)..limit(stop)).unwrap_or_default()
    }

    /// Puts other characters into a part of the text.
    pub fn replace(&mut self, start: isize, stop: isize, letters: Vec<char>) {
        self.work(self.end());
        if self.error.borrow().is_some() {
            return;
        }
        let limit = |index: isize| usize::try_from(index.clamp(0, self.end())).unwrap_or(0);
        let (start, stop) = (limit(start), limit(stop).max(limit(start)));
        self.text.splice(start..stop, letters);
        self.end.set(self.text.len().cast_signed());
        self.quotes = None;
        self.member_lines.clear();
    }

    /// Goes on to the next character that is not a space.
    pub fn skip_spaces(&mut self) {
        self.index += self.scroll(0);
    }

    /// The offset of the first character from here on that is not a space.
    pub fn scroll(&self, mut offset: isize) -> isize {
        let start = offset;
        while self.index + offset >= 0 && self.at(offset).is_some_and(is_space) {
            offset += 1;
        }
        self.work(offset - start);
        offset
    }

    /// The offset of the first character from here back that is not a space.
    pub fn scroll_back(&self, mut offset: isize) -> isize {
        while self.index + offset >= 0 && self.at(offset).is_some_and(is_space) {
            offset -= 1;
        }
        offset
    }

    /// The offset of the first of these characters that has no backslash before it, or of the end.
    pub fn find(&self, targets: &[char], offset: isize) -> isize {
        let start = self.index + offset;
        let mut slashes = 0;
        for (letter, index) in self.slice(start, self.end()).iter().zip(start..) {
            if *letter == '\\' {
                slashes += 1;
                continue;
            }
            if slashes % 2 == 0 && targets.contains(letter) {
                self.work(index - start);
                return index - self.index;
            }
            slashes = 0;
        }
        self.work(self.end() - start);
        self.end() - self.index
    }

    /// Counts steps, and looks for Ctrl+C now and then. After that the text seems to end here.
    pub fn work(&self, steps: isize) {
        let effort = self.effort.get() + usize::try_from(steps).unwrap_or(0);
        self.effort.set(effort % PAUSE);
        if effort < PAUSE {
            return;
        }
        if let Err(error) = Python::attach(|py| py.check_signals()) {
            self.error.replace(Some(error));
            self.end.set(0);
        }
    }

    /// Leaves the text to the original code. After that the text seems to end here.
    pub fn give_up(&self) {
        self.is_given_up.set(true);
        self.end.set(0);
    }

    /// Notes a repair.
    pub fn log(&mut self, text: &'static str) {
        self.note(|| Cow::Borrowed(text));
    }

    /// Notes a repair that takes some work to describe.
    pub fn log_with(&mut self, text: impl FnOnce() -> String) {
        self.note(|| Cow::Owned(text()));
    }

    fn note(&mut self, text: impl FnOnce() -> Cow<'static, str>) {
        if self.notes.is_none() {
            return;
        }
        let start = (self.index - AROUND).max(0);
        let stop = (self.index + AROUND).min(self.end());
        let context = self.slice(start, stop).iter().copied().collect();
        if let Some(notes) = &mut self.notes {
            notes.push(Note {
                text: text(),
                context,
            });
        }
    }
}
