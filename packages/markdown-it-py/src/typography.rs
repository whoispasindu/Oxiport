//! The `replacements` rule, with its regular expressions written out.

use crate::chars::{char_at, char_before, cut, is_python_space};
use crate::token::Token;

/// `(c)`, `(tm)` or `(r)` at the start of a text: its length and what it becomes.
fn abbreviation(text: &str) -> Option<(usize, &'static str)> {
    let inside = text.strip_prefix('(')?;
    [("c)", "\u{a9}"), ("r)", "\u{ae}"), ("tm)", "\u{2122}")]
        .into_iter()
        .find(|(name, _)| {
            inside
                .get(..name.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(name))
        })
        .map(|(name, symbol)| (name.len() + 1, symbol))
}

fn has_abbreviation(text: &str) -> bool {
    text.match_indices('(')
        .any(|(at, _)| abbreviation(cut(text, at, text.len())).is_some())
}

fn replace_abbreviations(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (at, _) in text.match_indices('(') {
        if let Some((length, symbol)) = abbreviation(cut(text, at, text.len())) {
            out.push_str(cut(text, done, at));
            out.push_str(symbol);
            done = at + length;
        }
    }
    out.push_str(cut(text, done, text.len()));
    out
}

fn has_rare(text: &str) -> bool {
    ["+-", "..", "????", "!!!!", ",,", "--"]
        .iter()
        .any(|found| text.contains(found))
}

/// Replaces runs of two or more of one character.
fn runs(text: &str, mark: char, becomes: char) -> String {
    let mut out = String::with_capacity(text.len());
    let mut count = 0;
    for c in text.chars().map(Some).chain([None]) {
        if c == Some(mark) {
            count += 1;
            continue;
        }
        match count {
            0 => {}
            1 => out.push(mark),
            _ => out.push(becomes),
        }
        count = 0;
        out.extend(c);
    }
    out
}

/// `([?!])…` becomes `\1..`, and four or more of `?!` become three of the last.
fn marks(text: &str) -> String {
    let mut first = String::with_capacity(text.len());
    let mut before = ' ';
    for c in text.chars() {
        if c == '\u{2026}' && matches!(before, '?' | '!') {
            first.push_str("..");
        } else {
            first.push(c);
        }
        before = c;
    }
    let mut out = String::with_capacity(first.len());
    let mut run = String::new();
    for c in first.chars().map(Some).chain([None]) {
        if let Some(mark @ ('?' | '!')) = c {
            run.push(mark);
            continue;
        }
        match run.chars().next_back() {
            Some(last) if run.len() >= 4 => out.extend([last; 3]),
            _ => out.push_str(&run),
        }
        run.clear();
        out.extend(c);
    }
    out
}

struct Dash {
    marks: &'static str,
    symbol: char,
    before: fn(char) -> bool,
    after: fn(char) -> bool,
}

const DASHES: [Dash; 3] = [
    Dash {
        marks: "---",
        symbol: '\u{2014}',
        before: |c| c != '-',
        after: |c| c != '-',
    },
    Dash {
        marks: "--",
        symbol: '\u{2013}',
        before: is_python_space,
        after: is_python_space,
    },
    Dash {
        marks: "--",
        symbol: '\u{2013}',
        before: |c| c != '-' && !is_python_space(c),
        after: |c| c == '\n' || (c != '-' && !is_python_space(c)),
    },
];

impl Dash {
    fn follows(&self, text: &str, pos: usize) -> bool {
        cut(text, pos, text.len()).starts_with(self.marks)
            && char_at(text, pos + self.marks.len()).is_none_or(self.after)
    }

    /// Where the dashes of a match that starts at `pos` begin.
    fn start(&self, text: &str, pos: usize, found: char) -> Option<usize> {
        let line_start = char_before(text, pos).is_none_or(|c| c == '\n');
        if line_start && self.follows(text, pos) {
            return Some(pos);
        }
        let next = pos + found.len_utf8();
        ((self.before)(found) && self.follows(text, next)).then_some(next)
    }

    fn replace(&self, text: &str) -> String {
        if !text.contains(self.marks) {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let mut pos = 0;
        while let Some(found) = char_at(text, pos) {
            match self.start(text, pos, found) {
                Some(start) => {
                    out.push_str(cut(text, pos, start));
                    out.push(self.symbol);
                    pos = start + self.marks.len();
                }
                None => {
                    out.push(found);
                    pos += found.len_utf8();
                }
            }
        }
        out
    }
}

fn replace_rare(text: &str) -> String {
    let text = text.replace("+-", "\u{b1}");
    let text = marks(&runs(&text, '.', '\u{2026}'));
    let text = runs(&text, ',', ',');
    DASHES.iter().fold(text, |text, dash| dash.replace(&text))
}

/// Changes the text tokens that are not inside an automatic link.
fn change(tokens: &mut [Token], replace: impl Fn(&str) -> Option<String>) {
    let mut inside = 0;
    for token in tokens {
        if token.kind == "text"
            && inside == 0
            && let Some(content) = replace(&token.content)
        {
            token.content = content;
        }
        if token.info == "auto" {
            match token.kind {
                "link_open" => inside -= 1,
                "link_close" => inside += 1,
                _ => {}
            }
        }
    }
}

pub fn replacements(tokens: &mut [Token]) {
    for token in tokens.iter_mut().filter(|t| t.kind == "inline") {
        let Some(children) = token.children.as_mut() else {
            continue;
        };
        if has_abbreviation(&token.content) {
            change(children, |text| {
                has_abbreviation(text).then(|| replace_abbreviations(text))
            });
        }
        if has_rare(&token.content) {
            change(children, |text| has_rare(text).then(|| replace_rare(text)));
        }
    }
}
