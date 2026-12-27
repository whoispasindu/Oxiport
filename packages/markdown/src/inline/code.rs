//! Code in backticks and escaped characters.

use std::collections::HashMap;

use super::{Found, Inline, Stashed};
use crate::text::{ETX, STX, after, char_at, escape_code, part, run_of, strip};
use crate::tree::Text;

/// The runs of backticks in a text by their length, the last one first.
///
/// Each is kept as the distance from its end to the end of the text, which stays the same when something in front of it
/// is replaced.
#[derive(Debug, Default)]
pub struct Ticks(HashMap<usize, Vec<usize>>);

impl Ticks {
    fn read(&mut self, text: &str) {
        self.0.clear();
        let mut end = text.len();
        while let Some(last) = part(text, 0..end).rfind('`') {
            let start = part(text, 0..last).trim_end_matches('`').len();
            let runs = self.0.entry(last + 1 - start).or_default();
            runs.push(text.len() - last - 1);
            end = start;
        }
    }

    /// `find_code_spans`: how many of the backticks in front of an index open code, and where the ones start that close
    /// it.
    fn closing(&mut self, text: &str, inside: usize, count: usize) -> Option<(usize, usize)> {
        (1..=count).rev().find_map(|size| {
            let runs = self.0.get_mut(&size)?;
            while runs.pop_if(|end| *end >= text.len() - inside).is_some() {}
            Some((size, text.len() - runs.last()? - size))
        })
    }
}

/// What an escaped backslash becomes.
const BACKSLASH: &str = "\u{2}92\u{3}";

impl Inline<'_> {
    pub(super) fn backtick(&mut self, text: &str, start: usize) -> Option<Found> {
        if start == 0 {
            self.ticks.read(text);
        }
        for (index, _) in after(text, start).match_indices('`') {
            let at = start + index;
            let slashes = part(text, 0..at)
                .bytes()
                .rev()
                .take_while(|&byte| byte == b'\\')
                .count();
            if slashes == 0 {
                return Some(self.code_span(text, at));
            }
            let from = at - slashes;
            if slashes % 2 == 0 && from >= start {
                let with = Stashed::Text(BACKSLASH.repeat(slashes / 2));
                return Some(Found::Replace {
                    with,
                    start: from,
                    end: at,
                });
            }
        }
        None
    }

    fn code_span(&mut self, text: &str, at: usize) -> Found {
        let count = run_of(text, at, b'`');
        let inside = at + count;
        let Some((size, end)) = self.ticks.closing(text, inside, count) else {
            return Found::Skip(inside);
        };
        let code = self.tree.make("code");
        self.tree[code].text = Text::atomic(escape_code(strip(part(text, at + size..end))));
        Found::Replace {
            with: Stashed::Element(code),
            start: at,
            end: end + size,
        }
    }

    pub(super) fn escape(&mut self, text: &str, start: usize) -> Option<Found> {
        let at = start + after(text, start).find('\\')?;
        let letter = char_at(text, at + 1)?;
        let end = at + 1 + letter.len_utf8();
        if !self.doc.escaped.contains(&letter) {
            return Some(Found::Skip(end));
        }
        let with = Stashed::Text(format!("{STX}{}{ETX}", letter as u32));
        Some(Found::Replace {
            with,
            start: at,
            end,
        })
    }
}
