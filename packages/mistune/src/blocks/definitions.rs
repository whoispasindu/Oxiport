//! Definition lists, `plugins/def_list.py`.

use super::{Parser, State, Stop};
use crate::env::Env;
use crate::plan::Used;
use crate::text::{
    after, byte_at, is_filled, line_end, part, run, split_lines, strip_end, trim_lines,
};
use crate::token::{Body, Kind, Token};

impl Parser<'_> {
    /// `parse_def_list`.
    pub(super) fn definitions(&mut self, state: &mut State<'_>) -> Result<Option<usize>, Stop> {
        let Some((head, is_loose)) = previous_paragraph(&state.tokens) else {
            return Ok(None);
        };
        let texts = split_lines(head).into_iter();
        let mut children: Vec<_> = texts
            .map(|line| Token::text(Kind::DefListHead, line))
            .collect();
        let (definitions, end) = collect(state.src, state.cursor, is_loose);
        for (text, is_loose) in definitions {
            children.push(self.definition(&text, is_loose)?);
        }
        state.tokens.pop_if(|token| token.kind == Kind::BlankLine);
        state.tokens.pop();
        match state.tokens.last_mut() {
            Some(Token {
                kind: Kind::DefList,
                body: Body::Children(before),
                ..
            }) => before.append(&mut children),
            _ => state.tokens.push(Token::parent(Kind::DefList, children)),
        }
        Ok(Some(end))
    }

    /// `_process_text`. References in definitions do not reach the rest of the document.
    fn definition(&mut self, text: &str, is_loose: bool) -> Result<Token, Stop> {
        let text = strip_end(trim_lines(text, 4));
        let mut state = State::new(&text);
        let outer = std::mem::take(self.env);
        self.plan.mark(Used::List);
        let rules = &self.plan.list_rules;
        self.parse(&mut state, rules)?;
        let _: Env = std::mem::replace(self.env, outer);
        if let [token] = state.tokens.as_mut_slice()
            && !is_loose
            && token.kind == Kind::Paragraph
        {
            token.kind = Kind::BlockText;
        }
        Ok(Token::parent(Kind::DefListItem, state.tokens))
    }
}

/// `_get_previous_paragraph`: the text, and whether blank lines come after it.
fn previous_paragraph(tokens: &[Token]) -> Option<(&str, bool)> {
    let (token, is_loose) = match tokens {
        [.., before, last] if last.kind == Kind::BlankLine => (before, true),
        [.., last] => (last, false),
        [] => return None,
    };
    match &token.body {
        Body::Text(text) if token.kind == Kind::Paragraph => Some((text, is_loose)),
        _ => None,
    }
}

/// The index after `:` and one blank at the start of a line.
fn marker_end(src: &str, start: usize) -> Option<usize> {
    let indent = run(src, start, |byte| byte == b' ');
    let pos = start + indent;
    let is_marker = indent <= 3
        && byte_at(src, pos) == Some(b':')
        && matches!(byte_at(src, pos + 1), Some(b' ' | b'\t'));
    is_marker.then_some(pos + 2)
}

/// `_collect_definitions`.
fn collect(src: &str, start: usize, mut is_loose: bool) -> (Vec<(String, bool)>, usize) {
    let mut definitions = Vec::new();
    let mut pos = start;
    while let Some(text) = marker_end(src, pos) {
        pos = tail_end(src, line_end(src, pos));
        let text = format!("  {}", part(src, text..pos));
        let next = ends_blank(&text);
        definitions.push((text, is_loose));
        is_loose = next;
    }
    (definitions, pos)
}

/// `HAS_BLANK_LINE_RE`.
fn ends_blank(text: &str) -> bool {
    let is_blank_end = |text: &str| {
        text.strip_suffix('\n')
            .is_some_and(|text| text.trim_end_matches([' ', '\t']).ends_with('\n'))
    };
    is_blank_end(text) || text.strip_suffix('\n').is_some_and(is_blank_end)
}

/// `_scan_definition_tail`.
fn tail_end(src: &str, start: usize) -> usize {
    let mut pos = start;
    while pos < src.len() && marker_end(src, pos).is_none() {
        let end = line_end(src, pos);
        if is_filled(part(src, pos..end)) {
            pos = end;
            continue;
        }
        while pos < src.len() {
            let end = line_end(src, pos);
            if is_filled(part(src, pos..end)) {
                break;
            }
            pos = end;
        }
        if !after(src, pos).starts_with([' ', '\t']) {
            break;
        }
    }
    pos
}
