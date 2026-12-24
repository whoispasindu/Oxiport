//! Paragraphs, code, quotes, lines and empty blocks.

use super::{Parser, Queue, State, detab, spaces};
use crate::text::{
    Decline, after, cut, escape_code, is_filled, line_end, lstrip, part, rstrip, run_of, strip,
};
use crate::tree::{Id, Text};

impl Parser<'_> {
    /// The `code` inside a `pre` that comes last in the parent.
    fn last_code(&self, parent: Id) -> Option<Id> {
        let last = self
            .tree
            .last(parent)
            .filter(|&last| self.tree.tag(last) == "pre")?;
        self.tree[last]
            .children
            .first()
            .copied()
            .filter(|&code| self.tree.tag(code) == "code")
    }

    pub(super) fn empty(&mut self, parent: Id, blocks: &mut Queue<'_>) -> bool {
        if !blocks.next().is_empty() && !blocks.next().starts_with('\n') {
            return false;
        }
        let block = blocks.take();
        let filler = if block.is_empty() { "\n\n" } else { "\n" };
        if block.len() > 1 {
            blocks.push(cut(&block, 1..block.len()));
        }
        if let Some(code) = self.last_code(parent) {
            let text = format!("{}{filler}", self.tree[code].text());
            self.tree[code].text = Text::atomic(text);
        }
        true
    }

    pub(super) fn code(&mut self, parent: Id, blocks: &mut Queue<'_>) -> bool {
        if spaces(blocks.next()) < self.doc.tab {
            return false;
        }
        let block = blocks.take();
        let (text, rest) = detab(&block, self.doc.tab);
        let mut text = escape_code(rstrip(&text));
        text.push('\n');
        if let Some(code) = self.last_code(parent) {
            let text = format!("{}\n{text}", self.tree[code].text());
            self.tree[code].text = Text::atomic(text);
        } else {
            let pre = self.tree.add(parent, "pre");
            let code = self.tree.add(pre, "code");
            self.tree[code].text = Text::atomic(text);
        }
        if let Some(rest) = rest.filter(|&rest| rest < block.len()) {
            blocks.push(cut(&block, rest..block.len()));
        }
        true
    }

    pub(super) fn quote(&mut self, parent: Id, blocks: &mut Queue<'_>) -> Result<bool, Decline> {
        let Some(start) = find_quote(blocks.next()) else {
            return Ok(false);
        };
        let block = blocks.take();
        self.parse_block(parent, part(&block, 0..start))?;
        let lines: Vec<_> = after(&block, start).split('\n').map(without_mark).collect();
        let quote = match self.tree.last(parent) {
            Some(last) if self.tree.tag(last) == "blockquote" => last,
            _ => self.tree.add(parent, "blockquote"),
        };
        self.within(State::Quote, |parser| {
            parser.parse(quote, &lines.join("\n"))
        })?;
        Ok(true)
    }

    pub(super) fn line(&mut self, parent: Id, blocks: &mut Queue<'_>) -> Result<bool, Decline> {
        let Some((start, end)) = find_line(blocks.next()) else {
            return Ok(false);
        };
        let block = blocks.take();
        let before = part(&block, 0..start).trim_end_matches('\n');
        if !before.is_empty() {
            self.parse_block(parent, before)?;
        }
        self.tree.add(parent, "hr");
        let start = end + run_of(&block, end, b'\n');
        if start < block.len() {
            blocks.push(cut(&block, start..block.len()));
        }
        Ok(true)
    }

    pub(super) fn paragraph(&mut self, parent: Id, blocks: &mut Queue<'_>) -> bool {
        let block = blocks.take();
        if !is_filled(&block) {
            return true;
        }
        if !self.is_state(State::List) {
            let paragraph = self.tree.add(parent, "p");
            self.tree[paragraph].text = Text::plain(lstrip(&block));
        } else if let Some(last) = self.tree.last(parent) {
            let text = format!("{}\n{block}", self.tree[last].tail());
            self.tree[last].tail = Text::plain(text);
        } else if self.tree[parent].text().is_empty() {
            self.tree[parent].text = Text::plain(lstrip(&block));
        } else {
            let text = format!("{}\n{block}", self.tree[parent].text());
            self.tree[parent].text = Text::plain(text);
        }
        true
    }
}

/// Whether a line starts like a quote, and what follows the mark.
fn quoted(line: &str) -> Option<&str> {
    let rest = after(line, spaces(line))
        .strip_prefix('>')
        .filter(|_| spaces(line) <= 3)?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

/// Where the first quoted line starts, together with the end of the line before.
fn find_quote(block: &str) -> Option<usize> {
    let mut at = 0;
    if !block.contains('>') {
        return None;
    }
    for line in block.split('\n') {
        if quoted(line).is_some() {
            return Some(at.max(1) - 1);
        }
        at += line.len() + 1;
    }
    None
}

fn without_mark(line: &str) -> &str {
    if strip(line) == ">" {
        ""
    } else {
        quoted(line).unwrap_or(line)
    }
}

/// Where the first horizontal rule starts and ends.
fn find_line(block: &str) -> Option<(usize, usize)> {
    let mut at = 0;
    while at <= block.len() {
        let end = line_end(block, at);
        if is_rule(part(block, at..end)) {
            return Some((at, end));
        }
        at = end + 1;
    }
    None
}

fn is_rule(line: &str) -> bool {
    let indent = spaces(line);
    let line = line.trim_matches(' ');
    let Some(mark @ (b'-' | b'_' | b'*')) = line.bytes().next() else {
        return false;
    };
    let is_plain = indent <= 3 && line.bytes().all(|byte| byte == mark || byte == b' ');
    is_plain && !line.contains("   ") && line.bytes().filter(|&byte| byte == mark).count() >= 3
}
