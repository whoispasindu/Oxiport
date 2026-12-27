//! `DelimiterProcessor`: pairs `*` and `_`.

use super::regions::{Region, build};
use super::runs::{Role, Scene, role};
use super::{Found, Stashed};
use crate::text::{Decline, ETX, part, run_of};
use crate::tree::Id;

/// The unused part of a closing run and what stood in front of the run.
pub type Remainder = (char, char);

/// `Delimiter`: one of the letters and its runs that wait for an end.
#[derive(Debug)]
struct Token {
    letter: u8,
    is_smart: bool,
    open: Vec<Run>,
    /// How many runs at the bottom each kind of closing run can not close.
    barred: [usize; 6],
}

/// An unclosed run of a delimiter.
#[derive(Clone, Copy, Debug)]
struct Run {
    start: usize,
    end: usize,
    is_ambiguous: bool,
    original: usize,
    length: usize,
}

impl Run {
    /// `is_blocked`: the "rule of 3" for a closing run of some length.
    fn is_barred(&self, closer: usize, is_ambiguous: bool) -> bool {
        (self.is_ambiguous || is_ambiguous)
            && (self.original + closer).is_multiple_of(3)
            && !closer.is_multiple_of(3)
    }
}

impl Token {
    fn pop(&mut self) -> Option<Run> {
        let run = self.open.pop();
        for count in &mut self.barred {
            *count = (*count).min(self.open.len());
        }
        run
    }

    /// `find_opener`: takes the nearest run that a closing run can close, and drops those behind it.
    fn take_opener(&mut self, closer: usize, is_ambiguous: bool) -> Option<Run> {
        let kind = closer % 3 * 2 + usize::from(is_ambiguous);
        let lowest = self.barred[kind];
        let is_right = |run: &Run| !run.is_barred(closer, is_ambiguous);
        let Some(found) = self.open.get(lowest..)?.iter().rposition(is_right) else {
            self.barred[kind] = self.open.len();
            return None;
        };
        self.open.truncate(lowest + found + 1);
        self.pop()
    }

    fn clear(&mut self) {
        self.open.clear();
        self.barred = [0; 6];
    }
}

/// What replaces a part of the text, and which delimiter comes next. Without an element, the part is skipped.
#[derive(Clone, Copy, Debug)]
struct Ready {
    id: Option<Id>,
    start: usize,
    end: usize,
    anchor: usize,
}

/// `DelimiterProcessor`.
#[derive(Debug, Default)]
pub struct Delimiters {
    tokens: Vec<Token>,
    regions: Vec<Region>,
    cache: Vec<Ready>,
    index: usize,
    position: usize,
    positions: Vec<usize>,
    pub remainder: Option<Remainder>,
}

impl Delimiters {
    /// Takes the letters and whether they are ignored inside words.
    pub fn new(tokens: &[(u8, bool)], remainder: Option<Remainder>) -> Self {
        let tokens = tokens
            .iter()
            .map(|&(letter, is_smart)| Token {
                letter,
                is_smart,
                open: Vec::new(),
                barred: [0; 6],
            })
            .collect();
        Self {
            tokens,
            remainder,
            ..Self::default()
        }
    }

    /// Whether everything that was found was also used.
    pub fn is_clean(&self) -> bool {
        self.cache.is_empty()
    }

    fn reset(&mut self) {
        self.tokens.iter_mut().for_each(Token::clear);
        self.regions.clear();
        self.cache.clear();
        self.positions.clear();
        self.index = 0;
        self.position = 0;
        self.remainder = None;
    }

    fn token_at(&self, text: &str, at: usize) -> Option<usize> {
        let letter = text.as_bytes().get(at)?;
        self.tokens.iter().position(|token| token.letter == *letter)
    }

    fn next_token(&self, text: &str, start: usize) -> Option<usize> {
        let bytes = text.as_bytes().get(start..)?;
        let is_token = |byte: &u8| self.tokens.iter().any(|token| token.letter == *byte);
        bytes.iter().position(is_token).map(|index| start + index)
    }

    /// What the run at an index can do, and where it ends.
    fn role(
        &self,
        scene: &Scene<'_>,
        token: usize,
        at: usize,
        before: Option<char>,
    ) -> Option<(Role, usize)> {
        let Token {
            letter, is_smart, ..
        } = self.tokens[token];
        role(scene, (letter, is_smart), at, before)
    }

    /// `handleMatch` for the next delimiter.
    pub(super) fn find(
        &mut self,
        scene: &mut Scene<'_>,
        start: usize,
    ) -> Result<Option<Found>, Decline> {
        let Some(at) = self.next_token(scene.text, start) else {
            return Ok(None);
        };
        let remainder = self.remainder.take();
        let found = if self.cache.is_empty() {
            self.find_new(scene, at, remainder)?
        } else {
            self.cached(Some(at))?
        };
        if let Found::Replace { end, .. } = found {
            self.remainder = rest_of_run(scene.text, end);
        }
        Ok(Some(found))
    }

    fn find_new(
        &mut self,
        scene: &mut Scene<'_>,
        at: usize,
        remainder: Option<Remainder>,
    ) -> Result<Found, Decline> {
        let text = scene.text;
        let token = self.token_at(text, at).ok_or(Decline)?;
        let letter = self.tokens[token].letter;
        let before = remainder
            .filter(|(rest, _)| *rest == char::from(letter) && part(text, 0..at).ends_with(ETX))
            .map(|(_, before)| before);
        let (role, end) = match self.role(scene, token, at, before) {
            None => return Ok(Found::Skip(at + run_of(text, at, letter))),
            Some((Role::End, end)) => return Ok(Found::Skip(end)),
            Some(found) => found,
        };
        self.tokens[token].open.push(Run {
            start: at,
            end,
            is_ambiguous: role == Role::Both,
            original: end - at,
            length: end - at,
        });
        let is_complete = self.pair(scene, end);
        if self.regions.is_empty() {
            self.reset();
            return Ok(Found::Skip(text.len()));
        }
        self.build_cache(scene, is_complete);
        self.cached(None)
    }

    /// Pairs delimiters until none waits. Gives whether the search came to the end of the text.
    fn pair(&mut self, scene: &Scene<'_>, mut from: usize) -> bool {
        while self.tokens.iter().any(|token| !token.open.is_empty()) {
            let Some((token, role, start, end)) = self.search(scene, from) else {
                return true;
            };
            from = end;
            self.pair_one(token, role, start, end);
        }
        false
    }

    /// `search`: the next run that can do something.
    fn search(&mut self, scene: &Scene<'_>, start: usize) -> Option<(usize, Role, usize, usize)> {
        let mut from = start;
        loop {
            let at = self.next_token(scene.text, from)?;
            self.positions.push(at);
            from = at + 1;
            let token = self.token_at(scene.text, at)?;
            if let Some((role, end)) = self.role(scene, token, at, None)
                && !(self.tokens[token].open.is_empty() && role == Role::End)
            {
                return Some((token, role, at, end));
            }
        }
    }

    /// Closes what a run can close, from the inside out. What is left of it can open something.
    fn pair_one(&mut self, token: usize, role: Role, mut start: usize, end: usize) {
        let is_ambiguous = role == Role::Both;
        let original = end - start;
        while role != Role::Start
            && start < end
            && let Some(run) = self.tokens[token].take_opener(original, is_ambiguous)
        {
            let size = match run.length.min(end - start) {
                3 => 1,
                shorter => shorter.min(2),
            };
            let left = Run {
                end: run.end - size,
                length: run.length - size,
                ..run
            };
            self.add_region(Region {
                a: left.end,
                b: run.end,
                c: start,
                d: start + size,
                size,
            });
            start += size;
            if left.length > 0 {
                self.tokens[token].open.push(left);
            }
        }
        if role != Role::End && start < end {
            self.tokens[token].open.push(Run {
                start,
                end,
                is_ambiguous,
                original,
                length: end - start,
            });
        }
    }

    /// `add_region`: runs inside the region can no longer be used.
    fn add_region(&mut self, region: Region) {
        self.regions.push(region);
        for token in &mut self.tokens {
            while let Some(run) = token.open.last()
                && (region.a..region.d).contains(&run.start)
            {
                token.pop();
            }
        }
    }

    /// `build_cache`: makes the elements for all regions.
    fn build_cache(&mut self, scene: &mut Scene<'_>, is_complete: bool) {
        let letters: Vec<_> = self
            .tokens
            .iter()
            .map(|token| char::from(token.letter))
            .collect();
        let mut regions = std::mem::take(&mut self.regions);
        regions.sort_by_key(|region| region.a);
        let mut rest = regions.as_slice();
        while let Some(first) = rest.first() {
            let count = rest
                .iter()
                .position(|region| region.a >= first.d)
                .unwrap_or(rest.len());
            let id = build(scene, &rest[..count], rest.get(count), &letters);
            self.cache.push(Ready {
                id: Some(id),
                start: first.a,
                end: first.d,
                anchor: self.anchor(scene.text, first.d),
            });
            rest = &rest[count..];
        }
        let length = scene.text.len();
        let last = self.cache.last().map(|ready| ready.anchor);
        if let Some(start) = last
            && is_complete
            && self.token_at(scene.text, start).is_some()
        {
            self.cache.push(Ready {
                id: None,
                start,
                end: length,
                anchor: length,
            });
        }
        self.positions.clear();
        self.index = 0;
    }

    /// The delimiter that comes next after an element.
    fn anchor(&self, text: &str, end: usize) -> usize {
        if self.token_at(text, end).is_some() {
            return end;
        }
        let next = self.positions.partition_point(|&position| position < end);
        self.positions.get(next).copied().unwrap_or(end)
    }

    /// `get_cached_result`: what comes next, moved by what changed in front of it.
    fn cached(&mut self, at: Option<usize>) -> Result<Found, Decline> {
        let ready = *self.cache.get(self.index).ok_or(Decline)?;
        let from = self.position;
        let moved = |index: usize| {
            at.map_or(Some(index), |at| (index + at).checked_sub(from))
                .ok_or(Decline)
        };
        let end = moved(ready.end)?;
        let found = match ready.id {
            Some(id) => Found::Replace {
                with: Stashed::Element(id),
                start: moved(ready.start)?,
                end,
            },
            None => Found::Skip(end),
        };
        self.index += 1;
        if self.index < self.cache.len() {
            self.position = ready.anchor;
        } else {
            self.reset();
        }
        Ok(found)
    }
}

/// The letter behind an element that has used only a part of a closing run, and what stood in front of the run.
fn rest_of_run(text: &str, end: usize) -> Option<Remainder> {
    let letter = *text.as_bytes().get(end)?;
    let letter = char::from(letter);
    let used = part(text, 0..end);
    let before = used.trim_end_matches(letter);
    let last = before.chars().next_back()?;
    (before.len() < used.len()).then_some((letter, last))
}
