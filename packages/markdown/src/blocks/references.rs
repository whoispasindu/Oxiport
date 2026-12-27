//! What is defined in one place and used in another: links, footnotes and abbreviations.

use super::{Parser, Queue, loose_detab, spaces};
use crate::chars::{is_space, lower};
use crate::text::{Decline, after, cut, is_filled, line_end, part, rstrip, strip};

/// How far footnotes are indented, whatever the tab length is.
const NOTE_INDENT: usize = 4;

/// A match of one of the three patterns.
struct Found<'t> {
    start: usize,
    end: usize,
    name: &'t str,
    value: &'t str,
    title: Option<&'t str>,
}

type Reader = fn(&str, usize) -> Option<Found<'_>>;

impl Parser<'_> {
    pub(super) fn reference(
        &mut self,
        blocks: &mut Queue<'_>,
        has_notes: bool,
    ) -> Result<bool, Decline> {
        if !blocks.next().contains("]:") {
            return Ok(false);
        }
        let read = if has_notes {
            read_no_note
        } else {
            read_reference
        };
        let Some(first) = search(blocks.next(), 0, read) else {
            return Ok(false);
        };
        let start = first.start;
        let mut end = start;
        let mut next = Some(first);
        while let Some(found) = next {
            let is_later = found.start > start;
            let between = part(blocks.next(), end..found.start).trim_matches('\n');
            if is_later
                && (!between.is_empty()
                    || part(blocks.next(), found.start..found.end).contains('\n'))
            {
                break;
            }
            let link = found.value.trim_start_matches('<').trim_end_matches('>');
            let value = (link.to_owned(), found.title.map(str::to_owned));
            self.doc.references.set(lower(strip(found.name))?, value);
            end = found.end;
            next = search(blocks.next(), end, read);
        }
        put_back(blocks, start, end);
        Ok(true)
    }

    pub(super) fn abbreviation(&mut self, blocks: &mut Queue<'_>) -> bool {
        let Some(found) = search(blocks.next(), 0, read_abbreviation) else {
            return false;
        };
        let (name, title) = (strip(found.name), strip(found.value));
        if name.is_empty() || title.is_empty() {
            return false;
        }
        if matches!(title, "''" | "\"\"") {
            self.doc.abbreviations.remove(name);
        } else {
            self.doc
                .abbreviations
                .set(name.to_owned(), title.to_owned());
        }
        let (start, end) = (found.start, found.end);
        put_back(blocks, start, end);
        true
    }

    pub(super) fn footnote(&mut self, blocks: &mut Queue<'_>) -> bool {
        if self.doc.notes.is_parsing || !blocks.next().contains("[^") {
            return false;
        }
        let Some(mut found) = search(blocks.next(), 0, read_footnote) else {
            return false;
        };
        let start = found.start;
        while let Some(next) = search(blocks.next(), found.end, read_footnote) {
            if !part(blocks.next(), found.end..next.start)
                .trim_matches('\n')
                .is_empty()
            {
                break;
            }
            self.doc
                .notes
                .define(found.name, rstrip(found.value).to_owned());
            found = next;
        }
        let (name, first, end) = (found.name.to_owned(), found.value.to_owned(), found.end);
        let block = blocks.take();
        let rest =
            end + after(&block, end).len() - after(&block, end).trim_start_matches('\n').len();
        let mut note = first + "\n";
        if let Some(next) = search(&block, rest, read_footnote) {
            note += &loose_detab(
                part(&block, rest..next.start).trim_end_matches('\n'),
                NOTE_INDENT,
            );
            note = note.trim_start_matches('\n').to_owned();
            blocks.push(cut(&block, next.start..block.len()));
        } else {
            note += &loose_detab(after(&block, rest), NOTE_INDENT);
            note = note.trim_matches('\n').to_owned();
            take_indented(blocks, &mut note);
        }
        self.doc.notes.define(&name, rstrip(&note).to_owned());
        if is_filled(part(&block, 0..start)) {
            blocks.push(
                part(&block, 0..start)
                    .trim_end_matches('\n')
                    .to_owned()
                    .into(),
            );
        }
        true
    }
}

/// Adds the indented blocks that follow to a footnote.
fn take_indented(blocks: &mut Queue<'_>, note: &mut String) {
    while !blocks.0.is_empty() && spaces(blocks.next()) >= NOTE_INDENT {
        let block = blocks.take();
        note.push_str("\n\n");
        let Some(next) = search(&block, 0, read_footnote) else {
            *note += &loose_detab(&block, NOTE_INDENT);
            continue;
        };
        *note += &loose_detab(
            part(&block, 0..next.start).trim_end_matches('\n'),
            NOTE_INDENT,
        );
        blocks.push(cut(&block, next.start..block.len()));
        return;
    }
}

/// Keeps what is around a definition for later.
fn put_back(blocks: &mut Queue<'_>, start: usize, end: usize) {
    let block = blocks.take();
    let rest = after(&block, end);
    if is_filled(rest) {
        let start = block.len() - rest.trim_start_matches('\n').len();
        blocks.push(cut(&block, start..block.len()));
    }
    let before = part(&block, 0..start);
    if is_filled(before) {
        blocks.push(cut(&block, 0..before.trim_end_matches('\n').len()));
    }
}

/// The first match in a line that starts at `from` or later.
fn search(block: &str, from: usize, read: Reader) -> Option<Found<'_>> {
    if (from == 0 || block.as_bytes().get(from - 1) == Some(&b'\n'))
        && let Some(found) = read(block, from)
    {
        return Some(found);
    }
    after(block, from)
        .match_indices('\n')
        .find_map(|(index, _)| read(block, from + index + 1))
}

/// `^[*]\[([^\\\n]*?)\][ ]?:[ ]*\n?[ ]*(.*)$`
fn read_abbreviation(block: &str, start: usize) -> Option<Found<'_>> {
    let line = part(block, start..line_end(block, start)).strip_prefix("*[")?;
    let is_end = |index: &usize| {
        let rest = after(line, index + 1);
        rest.strip_prefix(' ').unwrap_or(rest).starts_with(':')
    };
    let end = line
        .match_indices(']')
        .map(|(index, _)| index)
        .find(is_end)?;
    let name = part(line, 0..end);
    if name.contains('\\') {
        return None;
    }
    let colon = start + 2 + end + after(line, end).find(':')?;
    let mut title = colon + 1;
    title += spaces(after(block, title));
    if block.as_bytes().get(title) == Some(&b'\n') {
        title += 1;
        title += spaces(after(block, title));
    }
    let end = line_end(block, title);
    Some(Found {
        start,
        end,
        name,
        value: part(block, title..end),
        title: None,
    })
}

/// `^[ ]{0,3}\[\^([^\]]*)\]:[ ]*(.*)$`
fn read_footnote(block: &str, start: usize) -> Option<Found<'_>> {
    let indent = spaces(after(block, start));
    let rest = after(block, start + indent)
        .strip_prefix("[^")
        .filter(|_| indent <= 3)?;
    let close = rest.find(']')?;
    let text = after(rest, close + 1)
        .strip_prefix(':')?
        .trim_start_matches(' ');
    let text_start = block.len() - text.len();
    let end = line_end(block, text_start);
    Some(Found {
        start,
        end,
        name: part(rest, 0..close),
        value: part(block, text_start..end),
        title: None,
    })
}

/// The pattern of `ReferenceProcessor`.
fn read_reference(block: &str, start: usize) -> Option<Found<'_>> {
    let indent = spaces(after(block, start));
    let rest = after(block, start + indent)
        .strip_prefix('[')
        .filter(|_| indent <= 3)?;
    let close = rest.find(['[', ']'])?;
    let name = part(rest, 0..close);
    let mut link = after(rest, close)
        .strip_prefix("]:")?
        .trim_start_matches(' ');
    if let Some(next) = link.strip_prefix('\n') {
        link = next.trim_start_matches(' ');
    }
    let from = block.len() - link.len();
    let length = link.find(is_space).unwrap_or(link.len());
    if length == 0 {
        return None;
    }
    let found = |to: usize, end, title| {
        Some(Found {
            start,
            end,
            name,
            value: part(block, from..to),
            title,
        })
    };
    let whole = from + length;
    if let Some((title, end)) = title_behind(block, whole) {
        return found(whole, end, title);
    }
    let end = line_end(block, whole);
    let line = part(block, from..end);
    let mut quotes = part(block, from..whole)
        .rmatch_indices(['"', '\'', '('])
        .filter(|(index, _)| *index > 0);
    let (index, title) =
        quotes.find_map(|(index, _)| Some((index, read_title(after(line, index))?)))?;
    found(from + index, end, title)
}

/// The pattern of `FootnoteReferenceProcessor`.
fn read_no_note(block: &str, start: usize) -> Option<Found<'_>> {
    read_reference(block, start).filter(|found| !found.name.starts_with('^'))
}

/// The title behind a whole link, and where the match ends.
fn title_behind(block: &str, link_end: usize) -> Option<(Option<&str>, usize)> {
    let at = link_end + spaces(after(block, link_end));
    let end = line_end(block, at);
    if at < end {
        return read_title(part(block, at..end)).map(|title| (title, end));
    }
    if at == block.len() {
        return Some((None, at));
    }
    let next = at + 1 + spaces(after(block, at + 1));
    let end = line_end(block, next);
    if next == end {
        return Some((None, end));
    }
    Some(read_title(part(block, next..end)).map_or((None, at), |title| (title, end)))
}

/// Reads a title that takes the whole rest of a line. One with nothing in its quotes counts as no title.
fn read_title(line: &str) -> Option<Option<&str>> {
    let line = line.trim_end_matches(' ');
    let open = line
        .chars()
        .next()
        .filter(|open| matches!(open, '"' | '\'' | '('))?;
    let close = if open == '(' { ')' } else { open };
    let title = after(line, 1).strip_suffix(close)?;
    Some(Some(title).filter(|title| open == '(' || !title.is_empty()))
}
