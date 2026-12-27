//! Links and images.

use super::{Found, Inline, Stashed};
use crate::chars::{is_space, lower};
use crate::text::{Decline, after, char_at, lstrip, part, strip};
use crate::tree::{Id, Text};

/// Which bracket closes which, in the last text that has one which nothing closes.
#[derive(Debug, Default)]
pub struct Brackets {
    version: usize,
    /// Where the search started.
    start: usize,
    /// The index behind each opening bracket, and the one behind the bracket that closes it.
    pairs: Vec<(usize, usize)>,
}

impl Brackets {
    /// Looks for the end of the text behind an opening bracket. If there is none, all pairs up to the end of the text are
    /// known.
    fn read(&mut self, text: &str, start: usize) -> Option<usize> {
        let mut pairs = Vec::new();
        let mut open = vec![start];
        for (index, bracket) in after(text, start).match_indices(['[', ']']) {
            let behind = start + index + 1;
            if bracket == "[" {
                open.push(behind);
                continue;
            }
            match open.pop() {
                Some(first) if first == start => return Some(behind),
                Some(first) => pairs.push((first, behind)),
                None => {}
            }
        }
        pairs.sort_unstable();
        self.pairs = pairs;
        self.start = start;
        None
    }

    /// The index behind the bracket that closes the one in front of `start`.
    fn end(&mut self, text: &str, version: usize, start: usize) -> Option<usize> {
        if self.version != version || start < self.start {
            let end = self.read(text, start);
            if end.is_none() {
                self.version = version;
            }
            return end;
        }
        let index = self
            .pairs
            .binary_search_by_key(&start, |pair| pair.0)
            .ok()?;
        self.pairs.get(index).map(|pair| pair.1)
    }
}

/// The part of a link in parentheses.
struct Target {
    address: String,
    title: Option<String>,
    end: usize,
}

impl Inline<'_> {
    /// The next `[` that starts a link, or `![` for images, whose text ends. Gives the start of the match, of the
    /// text and the index behind the text.
    fn next_label(
        &mut self,
        text: &str,
        start: usize,
        is_image: bool,
    ) -> Option<(usize, usize, usize)> {
        let mark = if is_image { "![" } else { "[" };
        for (index, _) in after(text, start).match_indices(mark) {
            let at = start + index;
            if !is_image && at > 0 && text.as_bytes()[at - 1] == b'!' {
                continue;
            }
            if let Some(end) = self.brackets.end(text, self.version, at + mark.len()) {
                return Some((at, at + mark.len(), end));
            }
        }
        None
    }

    pub(super) fn link(
        &mut self,
        text: &str,
        mut start: usize,
        is_image: bool,
    ) -> Result<Option<Found>, Decline> {
        while let Some((at, label, label_end)) = self.next_label(text, start, is_image) {
            start = label;
            let Some(target) = self.target(text, label_end)? else {
                continue;
            };
            let label = part(text, label..label_end - 1);
            let id = self.anchor(label, target.address, target.title, is_image);
            return Ok(Some(Found::Replace {
                with: Stashed::Element(id),
                start: at,
                end: target.end,
            }));
        }
        Ok(None)
    }

    fn anchor(
        &mut self,
        label: &str,
        address: String,
        title: Option<String>,
        is_image: bool,
    ) -> Id {
        let id = self.tree.make(if is_image { "img" } else { "a" });
        self.tree[id].set(if is_image { "src" } else { "href" }, Some(address));
        if title.is_some() {
            self.tree[id].set("title", title);
        }
        if is_image {
            let label = self.unescape(label);
            self.tree[id].set("alt", Some(label));
        } else {
            self.tree[id].text = Text::plain(label);
        }
        id
    }

    /// `getLink`.
    fn target(&self, text: &str, index: usize) -> Result<Option<Target>, Decline> {
        let Some(rest) = after(text, index).strip_prefix('(') else {
            return Ok(None);
        };
        let rest = lstrip(rest);
        let start = text.len() - rest.len();
        let found = match in_angles(rest) {
            Some((address, title, length)) => Some((address, title, start + length)),
            None => scan(text, start)?,
        };
        let Some((address, title, end)) = found else {
            return Ok(None);
        };
        let clean = |title: &str| {
            let title = self.unescape(strip(title));
            dequote(&title).replace(is_space, " ")
        };
        let title = title.map(clean);
        Ok(Some(Target {
            address: strip(&self.unescape(address)).to_owned(),
            title,
            end,
        }))
    }

    pub(super) fn reference(
        &mut self,
        text: &str,
        mut start: usize,
        is_short: bool,
        is_image: bool,
    ) -> Result<Option<Found>, Decline> {
        while let Some((at, label, label_end)) = self.next_label(text, start, is_image) {
            start = label;
            let label = part(text, label..label_end - 1);
            let (id, end) = if is_short {
                (label, label_end)
            } else {
                let Some((id, end)) = reference_id(text, label_end) else {
                    continue;
                };
                (if id.is_empty() { label } else { id }, end)
            };
            if self.doc.references.len() == 0 {
                return Ok(Some(Found::Skip(end)));
            }
            let Some((address, title)) =
                self.doc.references.get(&join_spaces(&lower(id)?)).cloned()
            else {
                return Ok(Some(Found::Skip(end)));
            };
            let title = title.filter(|title| !title.is_empty());
            let id = self.anchor(label, address, title, is_image);
            return Ok(Some(Found::Replace {
                with: Stashed::Element(id),
                start: at,
                end,
            }));
        }
        Ok(None)
    }

    /// Links such as `<https://example.com>`.
    pub(super) fn autolink(&mut self, text: &str, start: usize) -> Option<Found> {
        let (at, address) = in_brackets(text, start).find(|(_, address)| is_address(address))?;
        let id = self.tree.make("a");
        let target = self.unescape(address);
        self.tree[id].set("href", Some(target));
        self.tree[id].text = Text::atomic(address);
        Some(Found::Replace {
            with: Stashed::Element(id),
            start: at,
            end: at + address.len() + 2,
        })
    }
}

/// `\s?\[([^\]]*)\]`
fn reference_id(text: &str, index: usize) -> Option<(&str, usize)> {
    let space = char_at(text, index)
        .filter(|&letter| is_space(letter))
        .map_or(0, char::len_utf8);
    let start = index + space;
    let id = after(text, start).strip_prefix('[')?;
    let length = id.find(']')?;
    Some((part(id, 0..length), start + length + 2))
}

/// Replaces white space of any length with one space.
fn join_spaces(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    let mut was_space = false;
    for letter in text.chars() {
        let is_space = is_space(letter);
        if !is_space {
            joined.push(letter);
        } else if !was_space {
            joined.push(' ');
        }
        was_space = is_space;
    }
    joined
}

/// What stands between `<` and `>`, without another of them in between.
pub fn in_brackets(text: &str, start: usize) -> impl Iterator<Item = (usize, &str)> {
    after(text, start)
        .match_indices('<')
        .filter_map(move |(index, _)| {
            let inside = after(text, start + index + 1);
            let end = inside.find(['<', '>'])?;
            inside.as_bytes()[end]
                .eq(&b'>')
                .then(|| (start + index, part(inside, 0..end)))
        })
}

fn is_address(text: &str) -> bool {
    let is_scheme =
        |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '.' | '-');
    let end = text.find(|letter| !is_scheme(letter)).unwrap_or(text.len());
    text.starts_with(|letter: char| letter.is_ascii_alphabetic())
        && after(text, end).starts_with("://")
}

/// `<address> "title")`, and how long it is.
fn in_angles(text: &str) -> Option<Parts<'_>> {
    let inside = text.strip_prefix('<')?;
    let end = inside
        .find(['<', '>'])
        .filter(|&end| inside.as_bytes()[end] == b'>')?;
    let mut rest = lstrip(after(inside, end + 1));
    let mut title = None;
    if let Some(quote) = rest
        .chars()
        .next()
        .filter(|letter| matches!(letter, '"' | '\''))
    {
        let length = after(rest, 1).find(quote)?;
        title = Some(part(rest, 1..length + 1));
        rest = lstrip(after(rest, length + 2));
    }
    let rest = rest.strip_prefix(')')?;
    Some((part(inside, 0..end), title, text.len() - rest.len()))
}

fn dequote(text: &str) -> &str {
    let is_in = |quote| text.starts_with(quote) && text.ends_with(quote);
    if is_in('"') || is_in('\'') {
        part(text, 1..text.len().max(2) - 1)
    } else {
        text
    }
}

/// A quote that may start the title of a link.
#[derive(Default)]
struct Quote {
    letter: Option<char>,
    start: usize,
    end: Option<usize>,
}

impl Quote {
    fn is_closed_by(&self, last: Option<char>) -> bool {
        self.end.is_some() && self.letter == last
    }
}

/// The address, the title and the index behind a link.
type Parts<'t> = (&'t str, Option<&'t str>, usize);

/// The loop of `getLink`.
fn scan(text: &str, start: usize) -> Result<Option<Parts<'_>>, Decline> {
    let (mut depth, mut backup) = (1usize, 1usize);
    let mut backup_end = None;
    let (mut first, mut second) = (Quote::default(), Quote::default());
    let mut last = None;
    for (index, letter) in after(text, start).char_indices() {
        let index = start + index;
        let is_title = first.letter.is_some();
        match letter {
            '(' if is_title => backup = backup.saturating_sub(1),
            '(' => depth += 1,
            ')' if first.is_closed_by(last) || second.is_closed_by(last) => depth = 0,
            ')' if is_title => {
                if backup == 1 {
                    backup_end = Some(index);
                }
                backup = backup.saturating_sub(1);
            }
            ')' => depth -= 1,
            '"' | '\'' if !is_title => {
                (backup, depth) = (depth, 1);
                first = Quote {
                    letter: Some(letter),
                    start: index,
                    end: None,
                };
            }
            '"' | '\'' if first.letter == Some(letter) => first.end = Some(index),
            '"' | '\'' if second.letter.is_none() => {
                second = Quote {
                    letter: Some(letter),
                    start: index,
                    end: None,
                };
            }
            '"' | '\'' => second.end = Some(index),
            _ => {}
        }
        if depth == 0 {
            let quote = [&first, &second]
                .into_iter()
                .find(|quote| quote.is_closed_by(last));
            let Some((quote, end)) = quote.and_then(|quote| Some((quote, quote.end?))) else {
                return Ok(Some((part(text, start..index), None, index + 1)));
            };
            let title = part(text, quote.start + 1..end);
            return Ok(Some((
                part(text, start..quote.start),
                Some(title),
                index + 1,
            )));
        }
        if letter != ' ' {
            last = Some(letter);
        }
    }
    if backup > 0 {
        return Ok(None);
    }
    let end = backup_end.ok_or(Decline)?;
    Ok(Some((part(text, start..end), None, end + 1)))
}
