//! Code in backticks and escaped characters.

use super::{Found, Inline, Stashed};
use crate::text::{ETX, STX, after, char_at, escape_code, part, run_of, strip};
use crate::tree::Text;

/// What an escaped backslash becomes.
const BACKSLASH: &str = "\u{2}92\u{3}";

impl Inline<'_> {
    pub(super) fn backtick(&mut self, text: &str, start: usize) -> Option<Found> {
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
        let Some((size, end)) = closing(text, inside, count) else {
            let skipped = after(text, inside)
                .chars()
                .take(count)
                .map(char::len_utf8)
                .sum::<usize>();
            return Found::Skip(inside + skipped);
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

/// `find_code_spans`: how many backticks close the code and where they start.
///
/// Without an exact match, the longest shorter run closes it.
fn closing(text: &str, inside: usize, count: usize) -> Option<(usize, usize)> {
    let (mut longest, mut found) = (0, 0);
    let mut at = inside;
    while let Some(index) = after(text, at).find('`') {
        let start = at + index;
        let length = run_of(text, start, b'`');
        if length == count {
            return Some((count, start));
        }
        if length > longest {
            (longest, found) = (length, start);
        }
        at = start + length;
    }
    (0 < longest && longest < count).then_some((longest, found))
}
