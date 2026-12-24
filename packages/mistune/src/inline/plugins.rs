//! Inline tokens of the plugins.

use super::{Inline, InlineRule, State, push_auto_link, scan};
use crate::links::{label_end, link};
use crate::plan::DEFAULT_LEVEL;
use crate::text::{byte_at, find, part, strip, unikey};
use crate::token::{Attrs, Kind, Token};
use crate::url::escape_url;

impl Inline<'_> {
    /// Runs a rule of a plugin that has matched.
    pub(super) fn plugin(
        &mut self,
        state: &mut State<'_>,
        rule: InlineRule,
        pos: usize,
        end: usize,
    ) -> Option<usize> {
        match rule {
            InlineRule::UrlLink => Some(self.url_link(state, pos, end)),
            InlineRule::Strikethrough => self.formatting(state, Kind::Strikethrough, "~~", end),
            InlineRule::Mark => self.formatting(state, Kind::Mark, "==", end),
            InlineRule::Insert => self.formatting(state, Kind::Insert, "^^", end),
            InlineRule::Superscript => self.script(state, Kind::Superscript, pos, end),
            InlineRule::Subscript => self.script(state, Kind::Subscript, pos, end),
            InlineRule::InlineSpoiler => self.spoiler(state, end),
            InlineRule::Ruby => Some(self.ruby(state, pos, end)),
            InlineRule::Footnote => {
                self.footnote(state, pos, end);
                Some(end)
            }
            InlineRule::InlineMath => {
                let (is_block, text, end) = scan::math(state.src, pos)?;
                let kind = if is_block {
                    Kind::BlockMath
                } else {
                    Kind::InlineMath
                };
                state.push(Token::raw(kind, part(state.src, text)));
                Some(end)
            }
            _ => None,
        }
    }

    /// `parse_url_link`.
    fn url_link(&mut self, state: &mut State<'_>, pos: usize, end: usize) -> usize {
        let mut text = part(state.src, pos..end);
        if state.brackets.is_open()
            && let Some(close) = text.find(']')
        {
            text = part(text, 0..close);
        }
        let range = pos..pos + text.len();
        if self.is_no_link(state) {
            self.process_text(state, super::Raw::Span(range.clone()), true);
        } else {
            push_auto_link(state, text, escape_url(text), range.clone());
        }
        range.end
    }

    /// Adds a token with the text between two markers inside.
    fn nested(&mut self, state: &mut State<'_>, kind: Kind, text: &str) {
        let (children, depth) = self.render(text, state.depth + 1, state.is_in_link);
        state.push_parent(Token::parent(kind, children), depth + 1, None);
    }

    fn is_deep(&self, state: &State<'_>) -> bool {
        state.depth >= self.plan.max_inline_level
    }

    /// `_parse_to_end`.
    fn formatting(
        &mut self,
        state: &mut State<'_>,
        kind: Kind,
        marker: &'static str,
        start: usize,
    ) -> Option<usize> {
        if self.is_deep(state) {
            return None;
        }
        let close = state.delimiters.find(state.src, marker, start, true)?;
        self.nested(state, kind, part(state.src, start..close));
        Some(close + marker.len())
    }

    /// `_parse_script`.
    fn script(
        &mut self,
        state: &mut State<'_>,
        kind: Kind,
        pos: usize,
        end: usize,
    ) -> Option<usize> {
        if self.is_deep(state) {
            return None;
        }
        let text = part(state.src, pos + 1..end - 1).replace("\\ ", " ");
        self.nested(state, kind, &text);
        Some(end)
    }

    /// `parse_inline_spoiler`.
    fn spoiler(&mut self, state: &mut State<'_>, start: usize) -> Option<usize> {
        if self.is_deep(state) {
            return None;
        }
        let src = state.src;
        let close = state.delimiters.find(src, "!<", start + 1, false)?;
        let text = part(src, start..close);
        if find(text, "\n", 0).is_some() || strip(text).is_empty() {
            return None;
        }
        self.nested(state, Kind::InlineSpoiler, strip(text));
        Some(close + 2)
    }

    /// `parse_inline_footnote`.
    fn footnote(&mut self, state: &mut State<'_>, pos: usize, end: usize) {
        let key = unikey(part(state.src, pos + 2..end - 1));
        if self.env.note_texts.get(&key).is_none() {
            state.text(pos..end);
            return;
        }
        let number = self.env.number(&key);
        state.push(Token::raw(Kind::FootnoteRef, key).with(Attrs::Index(number)));
    }

    /// `parse_ruby`.
    fn ruby(&mut self, state: &mut State<'_>, start: usize, end: usize) -> usize {
        let src = state.src;
        let (mut pos, mut end) = (start, end);
        let mut tokens = ruby_tokens(part(src, pos..end));
        while let Some(next) = scan::ruby(src, end) {
            tokens.into_iter().for_each(|token| state.push(token));
            (pos, end) = (end, next);
            tokens = ruby_tokens(part(src, pos..end));
        }
        if state.depth < self.plan.max_inline_level {
            match byte_at(src, end) {
                Some(b'(') => {
                    if let Some((link, next)) = link(src, end + 1, DEFAULT_LEVEL) {
                        let token = Token::parent(Kind::Link, tokens);
                        state.push_parent(token.with(Attrs::Link(Box::new(link))), 1, None);
                        return next;
                    }
                }
                Some(b'[') => {
                    if let Some(close) = label_end(src, end + 1, true).filter(|&at| at > end + 1) {
                        self.ruby_reference(state, tokens, end..close + 1);
                        return close + 1;
                    }
                }
                _ => {}
            }
        }
        tokens.into_iter().for_each(|token| state.push(token));
        end
    }

    fn ruby_reference(
        &self,
        state: &mut State<'_>,
        tokens: Vec<Token>,
        range: std::ops::Range<usize>,
    ) {
        let key = unikey(part(state.src, range.start + 1..range.end - 1));
        if let Some(link) = self.reference_link(&key) {
            let token = Token::parent(Kind::Link, tokens);
            state.push_parent(token.with(Attrs::Link(Box::new(link))), 1, None);
        } else {
            tokens.into_iter().for_each(|token| state.push(token));
            state.text(range);
        }
    }
}

/// `_parse_ruby_tokens`.
fn ruby_tokens(text: &str) -> Vec<Token> {
    let inner = part(text, 1..text.len().saturating_sub(2));
    let pairs = inner.split(')').filter_map(|pair| pair.split_once('('));
    pairs
        .map(|(text, ruby)| Token::raw(Kind::Ruby, text).with(Attrs::Ruby(ruby.to_owned())))
        .collect()
}
