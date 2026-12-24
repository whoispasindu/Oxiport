//! `DelimiterProcessor`: pairs `*` and `_`.

use std::collections::HashMap;

use super::{Found, Stashed};
use crate::chars::{is_space, is_word};
use crate::text::{Decline, ETX, char_at, char_before, part, run_of};
use crate::tree::{Id, Kind, Text, Tree};

/// The unused part of a closing run and what stood in front of the run.
pub type Remainder = (char, char);

/// `Delimiter`: one of the letters and its runs that wait for an end.
#[derive(Debug)]
struct Token {
    letter: u8,
    is_smart: bool,
    stack: Vec<Run>,
}

/// An unclosed run of a delimiter.
#[derive(Clone, Copy, Debug)]
struct Run {
    start: usize,
    end: usize,
    is_ambiguous: bool,
    original: usize,
    length: usize,
    number: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Start,
    End,
    Both,
}

/// Text between two runs that belong together: `a..b` opens it, `c..d` closes it.
#[derive(Clone, Copy, Debug)]
struct Region {
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    size: usize,
}

/// An element that is ready, where it goes, and which delimiter comes next.
#[derive(Clone, Copy, Debug)]
struct Ready {
    id: Id,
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
    searched: HashMap<(u8, usize), (usize, usize)>,
    numbers: usize,
    pub remainder: Option<Remainder>,
}

/// `rule_of_3`.
fn is_barred(opener: usize, closer: usize) -> bool {
    (opener + closer).is_multiple_of(3) && !(opener.is_multiple_of(3) && closer.is_multiple_of(3))
}

impl Token {
    /// What the run at an index can do, and where it ends.
    fn role(&self, text: &str, at: usize, before: Option<char>) -> Option<(Role, usize)> {
        let end = at + run_of(text, at, self.letter);
        let next = char_at(text, end);
        let own = char::from(self.letter);
        let can_end = before.is_some_and(|letter| letter != own && !is_space(letter));
        let can_start = next.is_some_and(|letter| !is_space(letter));
        let no_word_before = !self.is_smart || !before.is_some_and(is_word);
        let no_word_behind = !self.is_smart || !next.is_some_and(is_word);
        if can_end && can_start && no_word_before && no_word_behind {
            Some((Role::Both, end))
        } else if can_end && no_word_behind {
            Some((Role::End, end))
        } else if can_start && no_word_before {
            Some((Role::Start, end))
        } else {
            None
        }
    }
}

impl Delimiters {
    /// Takes the letters and whether they are ignored inside words.
    pub fn new(tokens: &[(u8, bool)], remainder: Option<Remainder>) -> Self {
        let tokens = tokens
            .iter()
            .map(|&(letter, is_smart)| Token {
                letter,
                is_smart,
                stack: Vec::new(),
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
        self.tokens.iter_mut().for_each(|token| token.stack.clear());
        self.regions.clear();
        self.cache.clear();
        self.positions.clear();
        self.searched.clear();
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

    /// `handleMatch` for the next delimiter.
    pub(super) fn find(
        &mut self,
        tree: &mut Tree,
        text: &Text,
        start: usize,
    ) -> Result<Option<Found>, Decline> {
        let value = text.value.as_str();
        let Some(at) = self.next_token(value, start) else {
            return Ok(None);
        };
        let remainder = self.remainder.take();
        let found = self.find_at(tree, text, at, remainder)?;
        if let Found::Replace { end, .. } = found {
            let letter = value
                .as_bytes()
                .get(end.max(1) - 1)
                .copied()
                .unwrap_or_default();
            if value.as_bytes().get(end) == Some(&letter) {
                let run = part(value, 0..end).trim_end_matches(char::from(letter));
                if let Some(before) = run.chars().next_back() {
                    self.remainder = Some((char::from(letter), before));
                }
            }
        }
        Ok(Some(found))
    }

    fn find_at(
        &mut self,
        tree: &mut Tree,
        text: &Text,
        at: usize,
        remainder: Option<Remainder>,
    ) -> Result<Found, Decline> {
        let value = text.value.as_str();
        let token = self.token_at(value, at).ok_or(Decline)?;
        if !self.cache.is_empty() {
            if text.kind == Kind::Evaluated {
                return Ok(Found::Skip(
                    at + run_of(value, at, self.tokens[token].letter),
                ));
            }
            return self.cached(Some(at));
        }
        let before = match remainder {
            Some((letter, before))
                if value.as_bytes()[at] == letter as u8 && part(value, 0..at).ends_with(ETX) =>
            {
                Some(before)
            }
            _ => char_before(value, at),
        };
        let role = self.tokens[token].role(value, at, before);
        let (role, end) = match role {
            None => {
                return Ok(Found::Skip(
                    at + run_of(value, at, self.tokens[token].letter),
                ));
            }
            Some((Role::End, end)) => return Ok(Found::Skip(end)),
            Some(found) => found,
        };
        let length = end - at;
        let is_ambiguous = role == Role::Both;
        self.push(
            token,
            Run {
                start: at,
                end,
                is_ambiguous,
                original: length,
                length,
                number: 0,
            },
        );
        self.pair(value, end)?;
        if !self.regions.is_empty() {
            self.build_cache(tree, value);
            return self.cached(None);
        }
        let runs = self.tokens.iter().flat_map(|token| &token.stack);
        let next = runs
            .max_by_key(|run| run.start)
            .map_or(at + 1, |run| run.end);
        self.reset();
        Ok(Found::Skip(next))
    }

    /// Adds a run with a number of its own.
    fn push(&mut self, token: usize, run: Run) {
        self.numbers += 1;
        self.tokens[token].stack.push(Run {
            number: self.numbers,
            ..run
        });
    }

    /// Pairs delimiters until none waits or no more come.
    fn pair(&mut self, text: &str, mut from: usize) -> Result<(), Decline> {
        while self.tokens.iter().any(|token| !token.stack.is_empty()) {
            let Some((token, role, start, end)) = self.search(text, from) else {
                break;
            };
            from = end;
            if !self.pair_one(token, role, start, end)? {
                break;
            }
        }
        Ok(())
    }

    /// `search`: the next run that can do something.
    fn search(&mut self, text: &str, start: usize) -> Option<(usize, Role, usize, usize)> {
        let mut from = start;
        loop {
            let at = self.next_token(text, from)?;
            self.positions.push(at);
            from = at + 1;
            let index = self.token_at(text, at)?;
            let token = &self.tokens[index];
            if let Some((role, end)) = token.role(text, at, char_before(text, at))
                && !(token.stack.is_empty() && role == Role::End)
            {
                return Some((index, role, at, end));
            }
        }
    }

    /// Uses one run. Gives whether to go on.
    fn pair_one(
        &mut self,
        token: usize,
        role: Role,
        start: usize,
        end: usize,
    ) -> Result<bool, Decline> {
        let is_ambiguous = role == Role::Both;
        let current = end - start;
        let last = self.tokens[token].stack.last().map_or(0, |run| run.length);
        let mut run = Closing {
            start,
            end,
            current,
            last,
            is_ambiguous,
        };
        let mut is_start = role != Role::End;
        let mut is_end = role != Role::Start;
        self.skip_barred(token, &mut run);
        if let Some(top) = self.tokens[token].stack.last().filter(|_| is_end) {
            let is_larger =
                current > run.last && !(is_ambiguous && is_barred(top.original, current));
            if is_larger || current == run.last || current >= 3 {
                is_start = false;
                is_end = self.close_smaller(token, &mut run);
            }
        }
        let is_open = !self.tokens[token].stack.is_empty();
        if is_open && is_end && (run.last >= 3 || !is_ambiguous) && run.last > run.current {
            let Some(open) = self.pop_certain(token, &mut run) else {
                return Ok(self.tokens.iter().any(|token| !token.stack.is_empty()));
            };
            is_start = false;
            self.close_larger(token, open, run)?;
        }
        if is_start {
            self.push(
                token,
                Run {
                    start: run.start,
                    end,
                    is_ambiguous,
                    original: run.current,
                    length: run.current,
                    number: 0,
                },
            );
        }
        Ok(true)
    }

    /// Drops the runs that an ambiguous one may not close, down to one that it may close.
    fn skip_barred(&mut self, token: usize, run: &mut Closing) {
        let Token { letter, stack, .. } = &mut self.tokens[token];
        let current = run.current;
        let is_barred_by = |open: &Run| is_barred(open.original, current);
        if !run.is_ambiguous || current == run.last || !stack.last().is_some_and(is_barred_by) {
            return;
        }
        let key = (*letter, current);
        let is_same = |&&(depth, number): &&(usize, usize)| {
            depth < stack.len() && stack.get(depth - 1).is_some_and(|run| run.number == number)
        };
        let lowest = self
            .searched
            .get(&key)
            .filter(is_same)
            .map_or(0, |found| found.0);
        let is_right = |open: &Run| open.length == current && !is_barred_by(open);
        let below = stack.len() - 1;
        if let Some(index) = (lowest..below).rev().find(|&index| is_right(&stack[index])) {
            stack.truncate(index + 1);
            run.last = current;
        } else if below > 0 {
            self.searched.insert(key, (below, stack[below - 1].number));
        }
    }

    /// Closes runs that are not longer than what is left of this one. Gives whether it can close a longer one.
    fn close_smaller(&mut self, token: usize, run: &mut Closing) -> bool {
        let whole = run.current;
        while run.current > 0
            && run.last <= run.current
            && let Some(open) = self.tokens[token].stack.pop()
        {
            let size = if open.length == 3 {
                1
            } else {
                open.length.min(2)
            };
            self.add_region(Region {
                a: open.end - size,
                b: open.end,
                c: run.start,
                d: run.start + size,
                size,
            });
            run.start += size;
            run.current -= size;
            if size < open.length {
                self.push(
                    token,
                    Run {
                        end: open.end - size,
                        length: open.length - size,
                        ..open
                    },
                );
            }
            run.last = self.tokens[token]
                .stack
                .last()
                .map_or(run.last, |run| run.length);
        }
        let Closing {
            start,
            end,
            current,
            last,
            is_ambiguous,
        } = *run;
        if whole >= 3 && current > 0 && is_ambiguous {
            self.push(
                token,
                Run {
                    start,
                    end,
                    is_ambiguous: false,
                    original: whole,
                    length: current,
                    number: 0,
                },
            );
            return false;
        }
        current > 0 && last > current && !self.tokens[token].stack.is_empty()
    }

    /// The last run that surely starts something. Without one, all runs of the letter are given up.
    fn pop_certain(&mut self, token: usize, run: &mut Closing) -> Option<Run> {
        let stack = &mut self.tokens[token].stack;
        let mut open = stack.pop()?;
        while open.length != 3
            && open.is_ambiguous
            && let Some(next) = stack.pop()
        {
            open = next;
            run.last = open.length;
        }
        (open.length == 3 || !open.is_ambiguous).then_some(open)
    }

    /// Closes a part of a run that is longer than this one.
    fn close_larger(&mut self, token: usize, open: Run, run: Closing) -> Result<(), Decline> {
        let Closing {
            mut start,
            mut current,
            mut last,
            ..
        } = run;
        let mut end = open.end;
        while current > 0 {
            let size = if current == 3 { 1 } else { current.min(2) };
            last = last.checked_sub(size).ok_or(Decline)?;
            self.add_region(Region {
                a: open.start + last,
                b: end,
                c: start,
                d: start + size,
                size,
            });
            start += size;
            current -= size;
            end -= size;
        }
        if last > 0 {
            self.push(
                token,
                Run {
                    end,
                    is_ambiguous: false,
                    length: last,
                    ..open
                },
            );
        }
        Ok(())
    }

    /// `add_region`: runs inside the region can no longer be used.
    fn add_region(&mut self, region: Region) {
        self.regions.push(region);
        for token in &mut self.tokens {
            while token
                .stack
                .pop_if(|run| (region.a..region.d).contains(&run.start))
                .is_some()
            {}
        }
    }

    /// `build_cache`: makes the elements for all regions.
    fn build_cache(&mut self, tree: &mut Tree, text: &str) {
        let mut regions = std::mem::take(&mut self.regions);
        regions.sort_by_key(|region| region.a);
        let mut rest = regions.as_slice();
        while let Some(first) = rest.first() {
            let count = rest
                .iter()
                .position(|region| region.a >= first.d)
                .unwrap_or(rest.len());
            let id = build(tree, text, &rest[..count], rest.get(count));
            let anchor = if self.token_at(text, first.d).is_some() {
                first.d
            } else {
                let next = self
                    .positions
                    .partition_point(|&position| position < first.d);
                self.positions.get(next).copied().unwrap_or(first.d)
            };
            self.cache.push(Ready {
                id,
                start: first.a,
                end: first.d,
                anchor,
            });
            rest = &rest[count..];
        }
        self.positions.clear();
        self.index = 0;
    }

    /// `get_cached_result`: the next element, moved by what changed in front of it.
    fn cached(&mut self, at: Option<usize>) -> Result<Found, Decline> {
        let Ready {
            id,
            start,
            end,
            anchor,
        } = *self.cache.get(self.index).ok_or(Decline)?;
        let from = self.position;
        let moved = |index: usize| {
            at.map_or(Some(index), |at| (index + at).checked_sub(from))
                .ok_or(Decline)
        };
        let found = Found::Replace {
            with: Stashed::Element(id),
            start: moved(start)?,
            end: moved(end)?,
        };
        self.index += 1;
        if self.index < self.cache.len() {
            self.position = anchor;
        } else {
            self.reset();
        }
        Ok(found)
    }
}

/// A run while it closes others.
#[derive(Clone, Copy, Debug)]
struct Closing {
    start: usize,
    end: usize,
    /// How much of the run is left.
    current: usize,
    /// How long the last waiting run is.
    last: usize,
    is_ambiguous: bool,
}

/// `_build_element`: the element of the first region, with all others inside it.
fn build(tree: &mut Tree, text: &str, regions: &[Region], next: Option<&Region>) -> Id {
    let evaluated = |from, to| {
        Some(Text {
            value: part(text, from..to).to_owned(),
            kind: Kind::Evaluated,
        })
    };
    let mut outer: Vec<(Id, Region)> = Vec::new();
    let mut last: Option<(Id, Region)> = None;
    for (index, region) in regions.iter().enumerate() {
        let id = tree.make(if region.size == 2 { "strong" } else { "em" });
        if let (Some((before, previous)), Some(&(parent, around))) = (last, outer.last()) {
            if tree[before].text.is_none() {
                tree[before].text = Text::plain(part(text, previous.b..previous.c.min(region.a)));
            }
            if before != parent && tree[before].tail.is_none() {
                tree[before].tail = evaluated(previous.d, region.a.min(around.c));
                if region.a >= around.d {
                    tree[parent].tail = evaluated(around.d, region.a);
                }
            }
        }
        while outer.len() > 1 && outer.last().is_some_and(|(_, around)| region.d > around.d) {
            outer.pop();
        }
        if let Some(&(parent, _)) = outer.last() {
            tree[parent].children.push(id);
        }
        let following = regions.get(index + 1).or(next);
        if outer.is_empty() || following.is_some_and(|following| region.d > following.d) {
            outer.push((id, *region));
        }
        last = Some((id, *region));
    }
    let root = outer.first().map_or(Tree::ROOT, |first| first.0);
    while let (Some((id, region)), Some(&(parent, around))) = (last, outer.last()) {
        if tree[id].text.is_none() {
            tree[id].text = Text::plain(part(text, region.b..region.c));
        }
        if id != parent && tree[id].tail.is_none() {
            tree[id].tail = evaluated(region.d, around.c);
        }
        last = outer.pop();
    }
    root
}
