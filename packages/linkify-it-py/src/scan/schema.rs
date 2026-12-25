//! `schema_search`: a prefix such as `http:`, after nothing or after a break.

use super::classes::{fold, is_break, is_separator};
use super::{Matcher, is_at};

/// One match of the pattern.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    /// Where the prefix starts.
    pub name: usize,
    /// Where the prefix ends.
    pub end: usize,
}

impl Matcher<'_> {
    /// The first prefix of the pattern that is at `s`.
    fn prefix_end(&self, s: usize) -> Option<usize> {
        self.rules.schemas.iter().find_map(|name| {
            let found = self.t.get(s..s + name.len())?;
            let is_same = found.iter().zip(name).all(|(&a, &b)| fold(a) == fold(b));
            is_same.then_some(s + name.len())
        })
    }

    fn hit_at(&self, start: usize) -> Option<Hit> {
        let hit = |name, end| Hit { name, end };
        if start == 0
            && let Some(end) = self.prefix_end(0)
        {
            return Some(hit(0, end));
        }
        if !is_at(self.t, start, |c| {
            c != '_' && (is_separator(c) || is_break(c))
        }) {
            return None;
        }
        self.prefix_end(start + 1).map(|end| hit(start + 1, end))
    }

    /// The next match from `from` on.
    pub fn next_hit(&mut self, from: usize) -> crate::stop::Found<Option<Hit>> {
        for start in from..self.t.len() {
            self.watch.step()?;
            if let Some(hit) = self.hit_at(start) {
                return Ok(Some(hit));
            }
        }
        Ok(None)
    }

    /// All matches, as `re.finditer` gives them.
    pub fn hits(&mut self) -> crate::stop::Found<Vec<Hit>> {
        let mut hits = Vec::new();
        let mut from = 0;
        while let Some(hit) = self.next_hit(from)? {
            from = hit.end;
            hits.push(hit);
        }
        Ok(hits)
    }

    /// `schema_at_start`.
    pub fn hit_at_start(&self) -> Option<Hit> {
        self.hit_at(0)
    }
}
