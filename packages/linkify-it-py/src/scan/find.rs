//! Searching the whole text for links and addresses without a schema, and the quick test.

use super::classes::{fold, is_break};
use super::{Matcher, at, is_at, run};
use crate::stop::Found;

/// Which of the two patterns without a schema.
#[derive(Debug, Clone, Copy)]
pub enum Fuzzy {
    Link { ip: bool },
    Email,
}

fn has_word(t: &[char], s: usize, word: &str) -> bool {
    let mut rest = t.get(s..).unwrap_or_default().iter();
    word.chars()
        .all(|c| rest.next().is_some_and(|&found| fold(found) == c))
}

impl Matcher<'_> {
    /// The next match from `from` on: where it starts and ends without what is before it.
    pub fn next_fuzzy(&mut self, fuzzy: Fuzzy, from: usize) -> Found<Option<(usize, usize)>> {
        for start in from..self.t.len() {
            self.watch.step()?;
            let found = match fuzzy {
                Fuzzy::Link { ip } => self.link_at(start, ip),
                Fuzzy::Email => self.email_at(start),
            };
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    fn is_host_at(&mut self, s: usize, is_whole: bool) -> bool {
        let t = self.t;
        if has_word(t, s, "localhost") {
            return true;
        }
        if at(t, s) != Some('.') {
            return is_at(t, s, |c| c == 'w' || c == 'W') && has_word(t, s, "www.");
        }
        let digits = run(t, s + 1, 3, |c| c.is_ascii_digit());
        if digits > 0 && at(t, s + 1 + digits) == Some('.') {
            return true;
        }
        self.rules.tlds.find(t, s + 1, &mut self.ends);
        let is_end = |&(_, e): &(u32, usize)| match at(t, e) {
            Some(c) => c == '>' || is_break(c),
            None => is_whole,
        };
        self.ends.iter().any(is_end)
    }

    /// `host_fuzzy_test`. If `is_whole` is not set, more text follows.
    pub fn has_host(&mut self, is_whole: bool) -> Found<bool> {
        for start in 0..self.t.len() {
            self.watch.step()?;
            if self.is_host_at(start, is_whole) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
