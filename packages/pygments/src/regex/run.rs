//! Runs a program on a text, trying the choices in the same order as `re`.

use std::cell::Cell;
use std::sync::OnceLock;

use pyo3::prelude::*;

use super::code::{Many, Program, Step};
use super::node::At;
use super::set::Set;

/// A slot without a position.
const UNSET: usize = usize::MAX;

/// Matches that need more open choices are left to `re`.
const MOST_CHOICES: usize = 1 << 20;

/// How much to do between checks for Ctrl+C. One step counts as one.
const WORK_PER_CHECK: usize = 1 << 22;

/// How many bytes of a long repeat count as one step.
const BYTES_PER_STEP: usize = 8;

/// Something that stops a match before it has a result.
pub enum NoAnswer {
    /// Only `re` can tell.
    AskPython,
    Interrupted(PyErr),
}

/// The state of a match, kept to save allocations.
#[derive(Default)]
pub struct Memory {
    /// The start and end of each group. Group 0 is the whole match.
    slots: Vec<usize>,
    choices: Vec<Choice>,
    /// The work since the last check for Ctrl+C.
    work: usize,
}

/// What to go back to when a match fails.
enum Choice {
    Slot {
        slot: usize,
        old: usize,
    },
    Try {
        step: usize,
        next: usize,
        at: usize,
    },
    Fewer {
        step: usize,
        least: usize,
        at: usize,
    },
    More {
        step: usize,
        left: usize,
        at: usize,
    },
}

impl Memory {
    /// The start and end of a group, or None if it was not used.
    pub fn group(&self, number: usize) -> Option<(usize, usize)> {
        let start = *self.slots.get(number * 2)?;
        let end = *self.slots.get(number * 2 + 1)?;
        (start != UNSET && end != UNSET).then_some((start, end))
    }

    /// Take over the positions of a match that `re` found.
    pub fn set_slots(&mut self, slots: impl Iterator<Item = Option<usize>>) {
        self.slots.clear();
        self.slots.extend(slots.map(|at| at.unwrap_or(UNSET)));
    }

    fn save(&mut self, slot: usize, at: usize) {
        if let Some(place) = self.slots.get_mut(slot) {
            let old = std::mem::replace(place, at);
            self.choices.push(Choice::Slot { slot, old });
        }
    }

    fn restore(&mut self, slot: usize, old: usize) {
        if let Some(place) = self.slots.get_mut(slot) {
            *place = old;
        }
    }

    /// Drop the open choices from `base` on, but keep what is needed to restore slots.
    fn settle(&mut self, base: usize) {
        let mut kept = base;
        for index in base..self.choices.len() {
            if matches!(self.choices.get(index), Some(Choice::Slot { .. })) {
                self.choices.swap(kept, index);
                kept += 1;
            }
        }
        self.choices.truncate(kept);
    }
}

impl Program {
    /// Match at a position, like `pattern.match(text, at)`.
    pub fn matches(&self, text: &str, at: usize, memory: &mut Memory) -> Result<bool, NoAnswer> {
        memory.choices.clear();
        memory.slots.clear();
        memory.slots.resize(self.slots, UNSET);
        let mut runner = Runner {
            program: self,
            text,
            memory,
            error: Cell::new(None),
        };
        let end = runner.run(0, at)?;
        runner.raise()?;
        if let (Some(end), [first, last, ..]) = (end, memory.slots.as_mut_slice()) {
            (*first, *last) = (at, end);
        }
        Ok(end.is_some())
    }
}

struct Runner<'a> {
    program: &'a Program,
    text: &'a str,
    memory: &'a mut Memory,
    /// An error while Python was asked about a character.
    error: Cell<Option<PyErr>>,
}

impl Runner<'_> {
    fn byte(&self, at: usize) -> Option<u8> {
        self.text.as_bytes().get(at).copied()
    }

    /// Run from a step to the end of its part. Return where the match ends.
    fn run(&mut self, step: usize, at: usize) -> Result<Option<usize>, NoAnswer> {
        let base = self.memory.choices.len();
        let mut now = Some((step, at));
        loop {
            self.check()?;
            now = match now {
                Some((step, at)) => match self.program.steps.get(step) {
                    None | Some(Step::Done) => return Ok(Some(at)),
                    Some(what) => self.step(what, step, at)?,
                },
                None if self.memory.choices.len() > base => self.go_back(),
                None => return Ok(None),
            };
        }
    }

    fn raise(&self) -> Result<(), NoAnswer> {
        let error = self.error.take().map(NoAnswer::Interrupted);
        error.map_or(Ok(()), Err)
    }

    /// Count the work for a part of the text.
    fn count(&mut self, from: usize, to: usize) {
        self.memory.work += from.abs_diff(to) / BYTES_PER_STEP;
    }

    fn check(&mut self) -> Result<(), NoAnswer> {
        self.memory.work += 1;
        if self.memory.work > WORK_PER_CHECK {
            self.memory.work = 0;
            self.raise()?;
            Python::attach(|py| py.check_signals()).map_err(NoAnswer::Interrupted)?;
        }
        if self.memory.choices.len() > MOST_CHOICES {
            return Err(NoAnswer::AskPython);
        }
        Ok(())
    }

    /// Run one step. Return the next step and position, or None if it does not match.
    fn step(
        &mut self,
        what: &Step,
        step: usize,
        at: usize,
    ) -> Result<Option<(usize, usize)>, NoAnswer> {
        let next = |at| Some((step + 1, at));
        Ok(match what {
            Step::Byte(byte) if self.byte(at) == Some(*byte) => next(at + 1),
            Step::Text(text) if self.rest(at).starts_with(text.as_bytes()) => next(at + text.len()),
            Step::Set(set) => self.one(set, at).and_then(next),
            Step::Many(many) => self.many(many, step, at),
            Step::Try(_) => self.try_from(step, 0, at),
            Step::Jump(step) => Some((*step, at)),
            Step::Save(slot) => {
                self.memory.save(*slot, at);
                next(at)
            }
            Step::Unmoved { slot, end } if self.memory.slots.get(*slot) == Some(&at) => {
                Some((*end, at))
            }
            Step::Unmoved { .. } => next(at),
            Step::Same(group) => self.memory.group(*group).and_then(|(start, end)| {
                let same = self.text.as_bytes().get(start..end)?;
                let found = self.rest(at).starts_with(same);
                found.then_some((step + 1, at + same.len()))
            }),
            Step::SameLetters(group) => self.same_letters(*group, at)?.and_then(next),
            Step::At(kind) if self.is_at(*kind, at) => next(at),
            Step::Look { negate, back, end } => self
                .look(step + 1, *back, at)?
                .ne(negate)
                .then_some((*end, at)),
            Step::Byte(_) | Step::Text(_) | Step::At(_) | Step::Done => None,
        })
    }

    /// The position after the text of a group, in upper or lower case.
    fn same_letters(&self, group: usize, at: usize) -> Result<Option<usize>, NoAnswer> {
        let Some((start, end)) = self.memory.group(group) else {
            return Ok(None);
        };
        let same = self.text.as_bytes().get(start..end).unwrap_or_default();
        let end = at + same.len();
        let found = self.text.as_bytes().get(at..end);
        if !same.is_ascii() || !found.unwrap_or(self.rest(at)).is_ascii() {
            return Err(NoAnswer::AskPython);
        }
        let is_same = found.is_some_and(|found| found.eq_ignore_ascii_case(same));
        Ok(is_same.then_some(end))
    }

    fn rest(&self, at: usize) -> &[u8] {
        self.text.as_bytes().get(at..).unwrap_or_default()
    }

    /// The position after one character of a set.
    fn one(&self, set: &Set, at: usize) -> Option<usize> {
        let byte = self.byte(at)?;
        if byte.is_ascii() {
            return set.has_ascii(byte).then_some(at + 1);
        }
        let ch = self.text.get(at..)?.chars().next()?;
        let is_in = set.has(ch).unwrap_or_else(|error| {
            self.error.set(Some(error));
            false
        });
        is_in.then_some(at + ch.len_utf8())
    }

    fn many(&mut self, many: &Many, step: usize, at: usize) -> Option<(usize, usize)> {
        let mut end = at;
        let mut least = at;
        let most = if many.lazy { many.min } else { many.max };
        let mut count = 0;
        while count < most {
            let Some(next) = self.one(&many.set, end) else {
                break;
            };
            end = next;
            count += 1;
            if count == many.min {
                least = end;
            }
        }
        self.count(at, end);
        if count < many.min {
            return None;
        }
        if many.lazy {
            let left = many.max - count;
            return self.more(many, step, left, end);
        }
        if many.is_final {
            return Some((step + 1, end));
        }
        self.fewer(many, step, least, end)
    }

    /// Go on from the last position, down to `least`, where the rest can match.
    fn fewer(
        &mut self,
        many: &Many,
        step: usize,
        least: usize,
        mut at: usize,
    ) -> Option<(usize, usize)> {
        let from = at;
        while !many.after.has(self.byte(at)) {
            let Some(before) = self.before(at).filter(|&at| at >= least) else {
                self.count(at, from);
                return None;
            };
            at = before;
        }
        self.count(at, from);
        if at > least {
            self.memory.choices.push(Choice::Fewer { step, least, at });
        }
        Some((step + 1, at))
    }

    /// Go on from the first position, up to `left` more characters, where the rest can match.
    fn more(
        &mut self,
        many: &Many,
        step: usize,
        mut left: usize,
        mut at: usize,
    ) -> Option<(usize, usize)> {
        let from = at;
        while !many.after.has(self.byte(at)) {
            let next = left.checked_sub(1).zip(self.one(&many.set, at));
            let Some(next) = next else {
                self.count(from, at);
                return None;
            };
            (left, at) = next;
        }
        self.count(from, at);
        if left > 0 {
            self.memory.choices.push(Choice::More { step, left, at });
        }
        Some((step + 1, at))
    }

    /// The position of the character before a position.
    fn before(&self, at: usize) -> Option<usize> {
        let mut at = at.checked_sub(1)?;
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        Some(at)
    }

    fn try_from(&mut self, step: usize, from: usize, at: usize) -> Option<(usize, usize)> {
        let Some(Step::Try(dispatch)) = self.program.steps.get(step) else {
            return None;
        };
        let (first, next) = dispatch.pick(self.byte(at), from)?;
        if let Some(next) = next {
            self.memory.choices.push(Choice::Try { step, next, at });
        }
        Some((first as usize, at))
    }

    /// Continue with the last open choice.
    fn go_back(&mut self) -> Option<(usize, usize)> {
        let choice = self.memory.choices.pop()?;
        let (Choice::Fewer { step, .. } | Choice::More { step, .. } | Choice::Try { step, .. }) =
            choice
        else {
            if let Choice::Slot { slot, old } = choice {
                self.memory.restore(slot, old);
            }
            return None;
        };
        match (choice, self.program.steps.get(step)?) {
            (Choice::Try { next, at, .. }, _) => self.try_from(step, next, at),
            (Choice::Fewer { least, at, .. }, Step::Many(many)) => {
                let at = self.before(at)?;
                self.fewer(many, step, least, at)
            }
            (Choice::More { left, at, .. }, Step::Many(many)) => {
                let at = self.one(&many.set, at)?;
                self.more(many, step, left - 1, at)
            }
            _ => None,
        }
    }

    /// Whether the part from `step` on matches here, or `back` characters earlier.
    fn look(&mut self, step: usize, back: usize, at: usize) -> Result<bool, NoAnswer> {
        let Some(start) = (0..back).try_fold(at, |at, _| self.before(at)) else {
            return Ok(false);
        };
        let base = self.memory.choices.len();
        let found = self.run(step, start)?.is_some();
        self.memory.settle(base);
        Ok(found)
    }

    fn is_at(&self, kind: At, at: usize) -> bool {
        let is_end = at == self.text.len();
        match kind {
            At::Start => at == 0,
            At::End => is_end,
            At::EndOrLastBreak => is_end || self.rest(at) == b"\n",
            At::LineStart => self
                .before(at)
                .is_none_or(|before| self.byte(before) == Some(b'\n')),
            At::LineEnd => is_end || self.byte(at) == Some(b'\n'),
            At::WordEdge => self.is_word_edge(at),
            At::WordInside if self.text.is_empty() => inside_matches_empty_text(),
            At::WordInside => !self.is_word_edge(at),
        }
    }

    fn is_word_edge(&self, at: usize) -> bool {
        let word = Set::word();
        let before = self.before(at).and_then(|at| self.one(word, at));
        before.is_some() != self.one(word, at).is_some()
    }
}

/// Whether `\B` matches in an empty text. This changed in Python 3.14.
fn inside_matches_empty_text() -> bool {
    static ANSWER: OnceLock<bool> = OnceLock::new();
    ANSWER.get().copied().unwrap_or_else(|| {
        let answer = Python::attach(|py| py.version_info() >= (3, 14));
        *ANSWER.get_or_init(|| answer)
    })
}
