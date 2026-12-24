//! Definitions of footnotes and abbreviations.

use std::sync::Arc;

use super::scan::Found;
use super::{Parser, State, Stop};
use crate::chars::is_space;
use crate::env::{Env, Key};
use crate::shared::Shared;
use crate::text::{after, before, byte_at, find, line_end, part, run, split_lines, strip, unikey};
use crate::token::{Attrs, Kind, Token};

/// The end of the key of a footnote.
pub fn key_end(src: &str, start: usize) -> Option<usize> {
    let mut letters = after(src, start).char_indices();
    let mut count = 0;
    loop {
        let (index, letter) = letters.next()?;
        match letter {
            ']' => return (count > 0).then_some(start + index),
            '[' => return None,
            letter if is_space(letter) || count == 500 => return None,
            '\\' => {
                letters.next().filter(|&(_, letter)| letter != '\n')?;
            }
            _ => {}
        }
        count += 1;
    }
}

/// `REF_FOOTNOTE`.
pub fn footnote_at(src: &str, start: usize, indent: usize) -> Option<Found> {
    let pos = start + indent;
    if indent > 4 || !after(src, pos).starts_with("[^") {
        return None;
    }
    let key = pos + 2..key_end(src, pos + 2)?;
    if byte_at(src, key.end + 1) != Some(b':')
        || !matches!(byte_at(src, key.end + 2), Some(b' ' | b'\t' | b'\n'))
    {
        return None;
    }
    let skip = |pos: usize| pos + run(src, pos, |byte| byte == b'\n');
    let text = key.end + 3;
    let mut end = skip(line_end(src, text));
    loop {
        let spaces = run(src, end, |byte| byte == b' ');
        let next = line_end(src, end);
        let is_more = (indent + 1..=indent + 4).contains(&spaces)
            && byte_at(src, next.saturating_sub(1)) == Some(b'\n');
        if !is_more {
            break;
        }
        end = skip(next);
    }
    Some(Found::Footnote {
        key,
        text: text..end,
        end,
    })
}

/// `parse_ref_footnote`.
pub fn footnote(env: &mut Env, key: &str, text: &str) {
    let key = unikey(key);
    if env.note_texts.get(&key).is_none() {
        env.add_key(Key::NoteTexts);
        env.note_texts.set(key, text.to_owned());
    }
}

/// `REF_ABBR`.
pub fn abbreviation_at(src: &str, pos: usize) -> Option<Found> {
    if byte_at(src, pos + 1) != Some(b'[') {
        return None;
    }
    let start = pos + 2;
    let close = find(src, "]", start)?;
    let key = before(src, close).trim_end_matches('\\').len().max(start);
    if key == start || !(close - key).is_multiple_of(2) || byte_at(src, close + 1) != Some(b':') {
        return None;
    }
    let text = close + 2;
    let line = line_end(src, text);
    let end = second_line(src, text, line).unwrap_or_else(|| without_break(src, text, line));
    Some(Found::Abbreviation {
        key: start..key,
        text: text..end,
        end,
    })
}

/// The end of a line without its line break.
fn without_break(src: &str, start: usize, end: usize) -> usize {
    start + part(src, start..end).trim_end_matches('\n').len()
}

/// The end of the line after an empty one, if it is indented.
fn second_line(src: &str, start: usize, end: usize) -> Option<usize> {
    let blanks = part(src, start..end).strip_suffix('\n')?;
    let next = without_break(src, end, line_end(src, end));
    let line = part(src, end..next);
    let is_text = blanks.bytes().all(|byte| matches!(byte, b' ' | b'\t'))
        && ((line.starts_with("   ") && line.len() > 3)
            || (line.starts_with('\t') && line.len() > 1));
    is_text.then_some(next)
}

/// `parse_ref_abbr`.
pub fn abbreviation(env: &mut Env, key: &str, text: &str) {
    env.add_key(Key::Abbreviations);
    env.abbreviations.set(
        key.to_owned(),
        Arc::new(Shared::new(strip(text).to_owned())),
    );
}

impl Parser<'_> {
    /// `parse_footnote_item`.
    pub fn footnote_item(&mut self, key: &str, index: usize) -> Result<Token, Stop> {
        let text = self.env.note_texts.get(key).ok_or(Stop::Decline)?.clone();
        let lines = split_lines(&text);
        let second = lines.iter().skip(1).find(|line| !line.is_empty());
        let children = match second {
            Some(second) => {
                let spaces = second
                    .chars()
                    .take_while(|&letter| is_space(letter))
                    .count();
                let mut made = String::with_capacity(text.len());
                for line in text.split_inclusive('\n') {
                    let indent = run(line, 0, |byte| byte == b' ');
                    made.push_str(after(line, if indent >= spaces { indent } else { 0 }));
                }
                let src = format!("{}\n", strip(&made));
                let mut state = State::new("").child(&src);
                self.parse(&mut state, &self.plan.rules)?;
                state.tokens
            }
            None => vec![Token::text(Kind::Paragraph, strip(&text))],
        };
        Ok(
            Token::parent(Kind::FootnoteItem, children).with(Attrs::Note {
                key: key.to_owned(),
                index,
            }),
        )
    }
}
