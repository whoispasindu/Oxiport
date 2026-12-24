//! The inline parser, `inline_parser.py`.

mod abbreviations;
mod brackets;
mod delimiters;
mod emphasis;
mod plugins;
mod scan;

pub use abbreviations::Matcher;

use std::ops::Range;

use pyo3::prelude::*;

use crate::env::Env;
use crate::interrupt::Watch;
use crate::plan::{Plan, Used};
use crate::text::{after, byte_at, part, unescape_char};
use crate::token::{Attrs, Kind, Link, Title, Token};
use crate::url::escape_url;
use brackets::Brackets;
use delimiters::Delimiters;

/// The inline rules that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InlineRule {
    Escape,
    CodeSpan,
    Emphasis,
    Link,
    LinkClose,
    AutoLink,
    AutoEmail,
    InlineHtml,
    LineBreak,
    HardLineBreak,
    SoftBreak,
    UrlLink,
    Strikethrough,
    Mark,
    Insert,
    Superscript,
    Subscript,
    Footnote,
    InlineMath,
    Ruby,
    InlineSpoiler,
}

/// The text of a token: mostly a part of the source.
#[derive(Clone, Debug)]
enum Raw {
    Span(Range<usize>),
    Owned(String),
}

impl Raw {
    fn get<'t>(&'t self, src: &'t str) -> &'t str {
        match self {
            Self::Span(range) => part(src, range.clone()),
            Self::Owned(text) => text,
        }
    }

    /// A part of the text.
    fn slice(&self, src: &str, range: Range<usize>) -> Self {
        match self {
            Self::Span(whole) => Self::Span(whole.start + range.start..whole.start + range.end),
            Self::Owned(_) => Self::Owned(part(self.get(src), range).to_owned()),
        }
    }
}

/// A token while the text around it is being parsed.
#[derive(Clone, Debug)]
enum Item {
    Text {
        raw: Raw,
        /// Whether `*` and `_` in it can be emphasis.
        is_active: bool,
    },
    Node(Node),
}

/// A token that is no text.
#[derive(Clone, Debug)]
struct Node {
    token: Token,
    /// How many tokens with children are inside each other here.
    depth: usize,
    /// The source of an automatic link.
    autolink: Option<Raw>,
}

/// `InlineState`.
struct State<'s> {
    src: &'s str,
    items: Vec<Item>,
    depth: usize,
    is_in_link: bool,
    brackets: Brackets,
    delimiters: Delimiters,
}

impl State<'_> {
    fn text(&mut self, range: Range<usize>) {
        self.items.push(Item::Text {
            raw: Raw::Span(range),
            is_active: true,
        });
    }

    fn push(&mut self, token: Token) {
        self.items.push(Item::Node(Node {
            token,
            depth: 0,
            autolink: None,
        }));
    }

    /// Adds a token with children, `append_token`.
    fn push_parent(&mut self, token: Token, depth: usize, autolink: Option<Raw>) {
        self.brackets.see(depth, autolink.is_some());
        self.items.push(Item::Node(Node {
            token,
            depth,
            autolink,
        }));
    }
}

/// Finds inline tokens in texts.
#[derive(Debug)]
pub struct Inline<'p> {
    plan: &'p Plan,
    pub env: &'p mut Env,
    watch: Watch,
    /// Set when somebody has pressed Ctrl+C.
    stopped: Option<PyErr>,
}

impl<'p> Inline<'p> {
    pub fn new(plan: &'p Plan, env: &'p mut Env) -> Self {
        Self {
            plan,
            env,
            watch: Watch::default(),
            stopped: None,
        }
    }

    /// `InlineParser.__call__`.
    pub fn parse(&mut self, src: &str) -> PyResult<Vec<Token>> {
        let tokens = self.render(src, 0, false).0;
        self.stopped.take().map_or(Ok(tokens), Err)
    }

    /// Looks for Ctrl+C from time to time.
    fn is_stopped(&mut self) -> bool {
        if self.stopped.is_none() {
            self.stopped = self.watch.step().err();
        }
        self.stopped.is_some()
    }

    /// Gives the tokens of a text, and how many of them are inside each other.
    fn render(&mut self, src: &str, depth: usize, is_in_link: bool) -> (Vec<Token>, usize) {
        let mut state = State {
            src,
            items: Vec::new(),
            depth,
            is_in_link,
            brackets: Brackets::default(),
            delimiters: Delimiters::default(),
        };
        self.plan.mark(Used::Inline);
        if !src.is_empty() {
            self.plan.mark(Used::InlineText);
        }
        let mut pos = 0;
        while pos < src.len() && !self.is_stopped() {
            let end = self.text_end(src, pos);
            if end > pos {
                self.process_text(&mut state, Raw::Span(pos..end), true);
                pos = end;
                continue;
            }
            pos = self.at(&mut state, pos).unwrap_or_else(|| {
                self.process_text(&mut state, Raw::Span(pos..pos + 1), true);
                pos + 1
            });
        }
        if src.is_empty() {
            self.process_text(&mut state, Raw::Span(0..0), true);
        }
        self.finalize(src, state.items, depth)
    }

    /// `_find_fast_text_end`.
    fn text_end(&self, src: &str, start: usize) -> usize {
        let is_trigger = |byte: &u8| {
            let known = self.plan.triggers.get(usize::from(*byte));
            known.copied().unwrap_or_default()
        };
        let rest = after(src, start).as_bytes();
        let Some(place) = rest.iter().position(is_trigger) else {
            return src.len();
        };
        let place = start + place;
        if byte_at(src, place) != Some(b'\n') {
            return place;
        }
        let text = part(src, start..place);
        let kept = text.trim_end_matches(' ').len();
        if kept == text.len() && text.ends_with('\\') {
            return place - 1;
        }
        start + kept
    }

    /// Runs the first rule that matches at an index.
    fn at(&mut self, state: &mut State<'_>, pos: usize) -> Option<usize> {
        let first = byte_at(state.src, pos)?;
        let plan = self.plan;
        let rules = plan.inline_by_first.get(usize::from(first))?;
        let (rule, end) = rules
            .iter()
            .find_map(|&rule| Some((rule, scan::rule_end(rule, state.src, pos)?)))?;
        self.apply(state, rule, pos, end)
    }

    /// `parse_method`.
    fn apply(
        &mut self,
        state: &mut State<'_>,
        rule: InlineRule,
        pos: usize,
        end: usize,
    ) -> Option<usize> {
        let src = state.src;
        match rule {
            InlineRule::Escape => {
                let text = Raw::Owned(unescape_char(part(src, pos..end)));
                self.process_text(state, text, false);
            }
            InlineRule::CodeSpan => return Some(code_span(state, pos, end)),
            InlineRule::Emphasis => self.process_text(state, Raw::Span(pos..end), true),
            InlineRule::Link => brackets::open(state, pos, end),
            InlineRule::LinkClose => return Some(self.close(state, pos, end)),
            InlineRule::AutoLink | InlineRule::AutoEmail => {
                self.auto_link(state, pos, end, rule == InlineRule::AutoEmail);
            }
            InlineRule::InlineHtml => return inline_html(state, pos),
            InlineRule::LineBreak | InlineRule::HardLineBreak => {
                state.push(Token::new(Kind::LineBreak));
            }
            InlineRule::SoftBreak => state.push(Token::new(Kind::SoftBreak)),
            _ => return self.plugin(state, rule, pos, end),
        }
        Some(end)
    }

    fn process_text(&mut self, state: &mut State<'_>, raw: Raw, is_active: bool) {
        if self.plan.has_abbreviations
            && !self.env.abbreviations.is_empty()
            && state.depth < self.plan.max_inline_level
        {
            abbreviations::process_text(self.env, state, raw, is_active);
        } else {
            state.items.push(Item::Text { raw, is_active });
        }
    }

    fn auto_link(&mut self, state: &mut State<'_>, pos: usize, end: usize, is_email: bool) {
        if self.is_no_link(state) {
            self.process_text(state, Raw::Span(pos..end), true);
            return;
        }
        let text = part(state.src, pos + 1..end - 1);
        let url = if is_email {
            escape_url(&format!("mailto:{text}"))
        } else {
            escape_url(text)
        };
        push_auto_link(state, text, url, pos..end);
    }

    fn is_no_link(&self, state: &State<'_>) -> bool {
        state.is_in_link || state.depth >= self.plan.max_inline_level
    }

    /// `finalize_tokens`.
    fn finalize(&self, src: &str, items: Vec<Item>, depth: usize) -> (Vec<Token>, usize) {
        let remaining = self.plan.max_inline_level.saturating_sub(depth);
        let is_enabled = self.plan.has_emphasis && remaining > 0;
        emphasis::finalize(src, items, is_enabled, remaining)
    }
}

/// `_add_auto_link`.
fn push_auto_link(state: &mut State<'_>, text: &str, url: String, source: Range<usize>) {
    let link = Link {
        url,
        title: Title::Missing,
        label: None,
    };
    let token = Token::parent(Kind::Link, vec![Token::raw(Kind::Text, text)]);
    let token = token.with(Attrs::Link(Box::new(link)));
    state.push_parent(token, 1, Some(Raw::Span(source)));
}

/// `parse_codespan`.
fn code_span(state: &mut State<'_>, pos: usize, end: usize) -> usize {
    let src = state.src;
    let Some(close) = state.delimiters.code_end(src, end - pos, end) else {
        state.text(pos..end);
        return end;
    };
    let code = part(src, end..close).replace('\n', " ");
    let is_padded = code.starts_with(' ') && code.ends_with(' ');
    let code = if is_padded && !code.trim_matches(' ').is_empty() {
        part(&code, 1..code.len() - 1).to_owned()
    } else {
        code
    };
    state.push(Token::raw(Kind::CodeSpan, code));
    close + end - pos
}

/// `parse_inline_html`.
fn inline_html(state: &mut State<'_>, pos: usize) -> Option<usize> {
    let src = state.src;
    let rest = after(src, pos);
    let mut end_at = |marker, offset| {
        let close = state.delimiters.find(src, marker, pos + offset, false)?;
        Some(close + marker.len())
    };
    let end = if rest.starts_with("<!-->") {
        pos + 5
    } else if rest.starts_with("<!--->") {
        pos + 6
    } else if rest.starts_with("<!--") {
        end_at("-->", 4)?
    } else if rest.starts_with("<?") {
        end_at("?>", 2)?
    } else if rest.starts_with("<![CDATA[") {
        end_at("]]>", 9)?
    } else if rest.starts_with("<!") {
        end_at(">", scan::declaration_length(rest)?)?
    } else {
        scan::tag(src, pos)?
    };
    let html = part(src, pos..end);
    state.push(Token::raw(Kind::InlineHtml, html));
    let starts = |known: [&str; 4]| known.iter().any(|each| html.starts_with(each));
    if starts(["<a ", "<a>", "<A ", "<A>"]) {
        state.is_in_link = true;
    } else if starts(["</a ", "</a>", "</A ", "</A>"]) {
        state.is_in_link = false;
    }
    Some(end)
}
