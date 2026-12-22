//! Matching a compiled pattern.

use super::compile::{MAX_GROUPS, Op, Regex};
use crate::stop::{Step, Stop};

const UNSET: usize = usize::MAX;
const MAX_STEPS: usize = 5_000_000;

/// A character of the text that is searched.
pub trait Symbol: Copy {
    /// Its code point.
    fn code(self) -> u32;
}

impl Symbol for char {
    fn code(self) -> u32 {
        self as u32
    }
}

impl Symbol for u8 {
    fn code(self) -> u32 {
        u32::from(self)
    }
}

/// Where a match and its groups start and end.
#[derive(Clone, Debug)]
pub struct Groups([usize; (MAX_GROUPS + 1) * 2]);

impl Groups {
    /// The start and end of a group, if it took part.
    pub fn get(&self, group: usize) -> Option<(usize, usize)> {
        let start = *self.0.get(group * 2)?;
        let end = *self.0.get(group * 2 + 1)?;
        (start != UNSET && end != UNSET).then_some((start, end))
    }

    /// Where the match starts.
    pub fn start(&self) -> usize {
        self.0[0]
    }

    /// Where the match ends.
    pub fn end(&self) -> usize {
        self.0[1]
    }

    /// The text of a group, if it took part.
    pub fn text<'t, T>(&self, group: usize, text: &'t [T]) -> Option<&'t [T]> {
        let (start, end) = self.get(group)?;
        text.get(start..end)
    }
}

enum Back {
    Branch(usize, usize, usize),
    Shorter(usize, usize, usize),
    Restore(usize, usize),
}

struct Run<'r, T> {
    code: &'r [Op],
    text: &'r [T],
    whole: bool,
    back: Vec<Back>,
    groups: Groups,
    steps: usize,
}

impl Regex {
    /// Match at the start of the text, like `Pattern.match`.
    pub fn starts<T: Symbol>(&self, text: &[T]) -> Step<Option<Groups>> {
        self.at(text, 0, false, &mut 0)
    }

    /// Match the whole text, like `Pattern.fullmatch`.
    pub fn whole<T: Symbol>(&self, text: &[T]) -> Step<Option<Groups>> {
        self.at(text, 0, true, &mut 0)
    }

    /// Find the first match from a position on, like `Pattern.search`.
    pub fn search<T: Symbol>(&self, text: &[T], from: usize) -> Step<Option<Groups>> {
        let mut steps = 0;
        for start in from..=text.len() {
            if let Some(found) = self.at(text, start, false, &mut steps)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    fn at<T: Symbol>(
        &self,
        text: &[T],
        start: usize,
        whole: bool,
        steps: &mut usize,
    ) -> Step<Option<Groups>> {
        if !self.first.allows(text.get(start).map(|c| c.code())) {
            return Ok(None);
        }
        let mut run = Run {
            code: &self.code,
            text,
            whole,
            back: Vec::new(),
            groups: Groups([UNSET; (MAX_GROUPS + 1) * 2]),
            steps: *steps,
        };
        let end = run.matches(start)?;
        *steps = run.steps;
        Ok(end.map(|end| {
            run.groups.0[0] = start;
            run.groups.0[1] = end;
            run.groups
        }))
    }
}

impl<T: Symbol> Run<'_, T> {
    fn matches(&mut self, start: usize) -> Step<Option<usize>> {
        let mut next = Some((0, start));
        loop {
            let Some((op, position)) = next.or_else(|| self.retry()) else {
                return Ok(None);
            };
            self.steps += 1;
            if self.steps > MAX_STEPS {
                return Err(Stop::Decline);
            }
            next = match self.code.get(op) {
                Some(Op::Take { set, min, max }) => {
                    let rest = self.text.get(position..).unwrap_or_default();
                    let fits = |c: &&T| set.contains(c.code());
                    let taken = rest.iter().take(*max).take_while(fits).count();
                    self.steps += taken;
                    if taken > *min {
                        let shortest = position + min;
                        self.back
                            .push(Back::Shorter(op + 1, shortest, position + taken));
                    }
                    (taken >= *min).then_some((op + 1, position + taken))
                }
                Some(Op::Branch(_)) => self.branch(op, 0, position),
                Some(Op::Jump(target)) => Some((*target, position)),
                Some(Op::Save(slot)) => {
                    self.save(*slot, position);
                    Some((op + 1, position))
                }
                Some(Op::End) => self.is_end(position).then_some((op + 1, position)),
                Some(Op::Done) | None => {
                    if !self.whole || position == self.text.len() {
                        return Ok(Some(position));
                    }
                    None
                }
            };
        }
    }

    fn is_end(&self, position: usize) -> bool {
        match self.text.get(position..) {
            Some([last]) => last.code() == u32::from(b'\n'),
            Some([]) => true,
            _ => false,
        }
    }

    fn save(&mut self, slot: usize, position: usize) {
        if let Some(place) = self.groups.0.get_mut(slot) {
            self.back.push(Back::Restore(slot, *place));
            *place = position;
        }
    }

    fn branch(&mut self, op: usize, from: usize, position: usize) -> Option<(usize, usize)> {
        let Some(Op::Branch(branches)) = self.code.get(op) else {
            return None;
        };
        let next = self.text.get(position).map(|c| c.code());
        let mut open = branches
            .iter()
            .enumerate()
            .skip(from)
            .filter(|(_, (first, _))| first.allows(next));
        let (_, (_, target)) = open.next()?;
        if let Some((other, _)) = open.next() {
            self.back.push(Back::Branch(op, other, position));
        }
        Some((*target, position))
    }

    fn retry(&mut self) -> Option<(usize, usize)> {
        loop {
            match self.back.pop()? {
                Back::Restore(slot, position) => {
                    if let Some(place) = self.groups.0.get_mut(slot) {
                        *place = position;
                    }
                }
                Back::Branch(op, from, position) => return self.branch(op, from, position),
                Back::Shorter(op, shortest, position) => {
                    let shorter = position - 1;
                    if shorter > shortest {
                        self.back.push(Back::Shorter(op, shortest, shorter));
                    }
                    return Some((op, shorter));
                }
            }
        }
    }
}
