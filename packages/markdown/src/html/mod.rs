//! `HtmlBlockPreprocessor`: takes blocks of raw HTML out of the text.

mod tags;

use tags::Tag;

use crate::doc::Doc;
use crate::text::{Decline, after, lstrip, part, strip};

const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Replaces blocks of HTML with placeholders. `is_extra` is for the extension `md_in_html`.
pub fn extract(doc: &mut Doc, source: String, is_extra: bool) -> Result<String, Decline> {
    if !source.contains(['<', '&']) {
        return Ok(source);
    }
    if !source.is_ascii() && source.contains(['\u{17f}', '\u{212a}']) {
        return Err(Decline);
    }
    let mut extractor = Extractor::new(doc, &source, is_extra);
    extractor.run()?;
    Ok(extractor.finish())
}

/// `HTMLExtractor`.
struct Extractor<'a> {
    doc: &'a mut Doc,
    source: &'a str,
    is_extra: bool,
    /// Where the parser is, and where that line starts.
    at: usize,
    line: usize,
    /// The text without blocks, and where its last piece starts.
    clean: String,
    piece: usize,
    /// The block that is being read.
    block: String,
    is_raw: bool,
    is_tail: bool,
    open: Vec<String>,
    open_inline: Vec<String>,
    has_no_comment_end: bool,
}

impl<'a> Extractor<'a> {
    fn new(doc: &'a mut Doc, source: &'a str, is_extra: bool) -> Self {
        Self {
            doc,
            source,
            is_extra,
            at: 0,
            line: 0,
            clean: String::with_capacity(source.len()),
            piece: 0,
            block: String::new(),
            is_raw: false,
            is_tail: false,
            open: Vec::new(),
            open_inline: Vec::new(),
            has_no_comment_end: false,
        }
    }

    fn run(&mut self) -> Result<(), Decline> {
        while self.at < self.source.len() {
            let rest = after(self.source, self.at);
            let next = rest.find(['<', '&']).unwrap_or(rest.len());
            if next > 0 {
                self.data(part(rest, 0..next));
                self.go(next);
            }
            let rest = after(self.source, self.at);
            let length = match rest.as_bytes() {
                [] => return Ok(()),
                [b'&', ..] => self.entity(rest)?,
                _ => self.markup(rest)?,
            };
            self.go(length);
        }
        Ok(())
    }

    fn finish(mut self) -> String {
        if !self.block.is_empty() {
            let placeholder = self.doc.stash.store(std::mem::take(&mut self.block));
            self.clean += &placeholder;
        }
        self.clean
    }

    fn go(&mut self, length: usize) {
        if let Some(found) = part(self.source, self.at..self.at + length).rfind('\n') {
            self.line = self.at + found + 1;
        }
        self.at += length;
    }

    fn push(&mut self, piece: &str) {
        self.piece = self.clean.len();
        self.clean += piece;
    }

    fn is_line_start(&self) -> bool {
        let before = part(self.source, self.line..self.at);
        before.is_empty() || (before.chars().take(4).count() <= 3 && strip(before).is_empty())
    }

    /// Whether an empty line comes `length` after the current place.
    fn is_blank_after(&self, length: usize) -> bool {
        let mut lines = after(self.source, self.at + length).splitn(3, '\n');
        let mut is_blank = || {
            lines
                .next()
                .is_some_and(|line| line.bytes().all(|byte| byte == b' '))
        };
        is_blank() && is_blank() && lines.next().is_some()
    }

    fn entity(&mut self, rest: &str) -> Result<usize, Decline> {
        let name = after(rest, 1);
        if let Some(number) = name.strip_prefix('#') {
            let digits = match number.strip_prefix(['x', 'X']) {
                Some(digits) => {
                    digits.trim_start_matches(|letter: char| letter.is_ascii_hexdigit())
                }
                None => number.trim_start_matches(|letter: char| letter.is_ascii_digit()),
            };
            let length = rest.len() - digits.len();
            let is_number =
                part(rest, 0..length).ends_with(|letter: char| letter.is_ascii_hexdigit());
            let Some(next) = digits
                .chars()
                .next()
                .filter(|next| is_number && !next.is_ascii_hexdigit())
            else {
                return Err(Decline);
            };
            self.empty_tag(format!("{};", part(rest, 0..length)), false);
            return Ok(length + usize::from(next == ';'));
        }
        let is_name = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '.');
        let length = name.find(|letter| !is_name(letter)).ok_or(Decline)?;
        if name.starts_with(|letter: char| letter.is_ascii_alphabetic())
            && name.as_bytes()[length] == b';'
        {
            self.empty_tag(part(rest, 0..length + 2).to_owned(), false);
            return Ok(length + 2);
        }
        self.data("&");
        Ok(1)
    }

    fn markup(&mut self, rest: &str) -> Result<usize, Decline> {
        match rest.as_bytes() {
            [_, b'/', b'>', ..] => {
                self.data("</>");
                Ok(3)
            }
            [_, b'/', letter, ..] if letter.is_ascii_alphabetic() => {
                let tag = tags::end_tag(rest)?;
                self.end(&tag);
                Ok(tag.text.len())
            }
            [_, b'/', ..] => {
                self.data("</");
                Ok(2)
            }
            [_, letter, ..] if letter.is_ascii_alphabetic() => {
                let tag = tags::start_tag(rest)?;
                self.start(&tag);
                Ok(tag.text.len())
            }
            [_, b'!', b'-', b'-', ..] => Ok(self.comment(rest)),
            [_, b'!' | b'?', ..] if self.is_line_start() || self.is_tail => Err(Decline),
            [_, b'!' | b'?', ..] => {
                self.data(part(rest, 0..2));
                Ok(2)
            }
            [_, _, ..] => {
                self.data("<");
                Ok(1)
            }
            _ => Err(Decline),
        }
    }

    fn comment(&mut self, rest: &str) -> usize {
        let inside = after(rest, 4);
        let end = if self.has_no_comment_end {
            None
        } else {
            find_comment_end(inside)
        };
        let Some((end, length)) = end else {
            self.has_no_comment_end = true;
            self.data("<");
            return 1;
        };
        let inside = part(inside, 0..end);
        let text = format!("<!--{inside}-->");
        let is_block = blank_line(inside).is_some() || !self.is_closed_after(text.len());
        self.empty_tag(text, is_block);
        4 + end + length
    }

    /// Whether an open inline tag is closed in the same paragraph.
    fn is_closed_after(&self, length: usize) -> bool {
        if self.open_inline.is_empty() {
            return false;
        }
        let rest = after(self.source, self.at + length);
        let rest = part(rest, 0..blank_line(rest).unwrap_or(rest.len()));
        rest.match_indices("</").any(|(index, _)| {
            let found = lstrip(after(rest, index + 2));
            self.open_inline.iter().any(|name| {
                let is_same = found
                    .get(..name.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(name));
                is_same && lstrip(after(found, name.len())).starts_with('>')
            })
        })
    }

    fn start(&mut self, tag: &Tag<'_>) {
        let is_block = self.doc.is_block(&tag.name);
        let is_apart = self.is_extra && !(is_block && (self.is_line_start() || self.is_tail));
        if tag.is_closed || (tag.name == "hr" && !(is_apart && !self.is_raw)) {
            return self.empty_tag(tag.text.to_owned(), is_block);
        }
        if is_apart && !self.is_raw {
            self.data(tag.text);
            return self.open_inline(tag, is_block);
        }
        if is_block && (self.is_tail || (self.is_line_start() && !self.is_raw)) {
            self.is_raw = true;
            self.push("\n");
        }
        if self.is_raw {
            self.open.push(tag.name.clone());
            self.block += tag.text;
        } else {
            self.push(tag.text);
            self.open_inline(tag, is_block);
        }
    }

    fn open_inline(&mut self, tag: &Tag<'_>, is_block: bool) {
        if !is_block && !VOID.contains(&tag.name.as_str()) {
            self.open_inline.push(tag.name.clone());
        }
    }

    fn end(&mut self, tag: &Tag<'_>) {
        if !self.is_raw {
            if self.is_extra {
                self.data(tag.text);
            } else {
                self.push(tag.text);
            }
            if let Some(index) = self.open_inline.iter().rposition(|name| *name == tag.name) {
                self.open_inline.truncate(index);
            }
            return;
        }
        self.block += tag.text;
        if let Some(index) = self.open.iter().rposition(|name| *name == tag.name) {
            self.open.truncate(index);
        }
        if !self.open.is_empty() {
            return;
        }
        if self.is_blank_after(tag.text.len()) {
            self.block.push('\n');
        } else {
            self.is_tail = true;
        }
        self.is_raw = false;
        let placeholder = self.doc.stash.store(std::mem::take(&mut self.block));
        self.push(&placeholder);
        self.push("\n\n");
    }

    fn data(&mut self, data: &str) {
        if self.is_tail && data.contains('\n') {
            self.is_tail = false;
        }
        if self.is_raw {
            self.block += data;
            return;
        }
        if !self.open_inline.is_empty() && blank_line(data).is_some() {
            self.open_inline.clear();
        }
        self.push(data);
    }

    fn empty_tag(&mut self, mut text: String, is_block: bool) {
        if self.is_raw || self.is_tail {
            self.block += &text;
        } else if is_block && self.is_line_start() {
            if self.is_blank_after(text.len()) {
                text.push('\n');
            } else {
                self.is_tail = true;
            }
            let last = after(&self.clean, self.piece);
            if last.ends_with('\n') && !last.ends_with("\n\n") {
                self.push("\n");
            }
            let placeholder = self.doc.stash.store(text);
            self.push(&placeholder);
            self.push("\n\n");
        } else {
            self.push(&text);
        }
    }
}

/// Where the first `\n[ \t]*\n` starts.
fn blank_line(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    text.match_indices('\n')
        .map(|(index, _)| index)
        .find(|&index| {
            let rest = bytes.get(index + 1..).unwrap_or_default();
            rest.iter().find(|byte| !matches!(byte, b' ' | b'\t')) == Some(&b'\n')
        })
}

/// Where `--!?>` is and how long it is.
fn find_comment_end(text: &str) -> Option<(usize, usize)> {
    text.match_indices('>').find_map(|(index, _)| {
        let before = part(text, 0..index);
        let start = before
            .strip_suffix('!')
            .unwrap_or(before)
            .strip_suffix("--")?
            .len();
        Some((start, index + 1 - start))
    })
}
