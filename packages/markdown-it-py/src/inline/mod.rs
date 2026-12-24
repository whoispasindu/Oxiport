//! `ParserInline`: the loop that gives text to the inline rules.

mod balance;
mod delimiters;
mod links;
mod rules;
mod state;

use state::State;

use crate::chars::char_at;
use crate::config::{Context, Outcome, Stop};
use crate::token::Token;

/// The inline rules, in the order of the library. Their numbers are the bits of `Config::inline`.
#[derive(Clone, Copy)]
enum Rule {
    Text,
    /// Only works with the option that sends the whole call to Python.
    Linkify,
    Newline,
    Escape,
    Backticks,
    Strikethrough,
    Emphasis,
    Link,
    Image,
    Autolink,
    HtmlInline,
    Entity,
}

const ALL: [Rule; 12] = [
    Rule::Text,
    Rule::Linkify,
    Rule::Newline,
    Rule::Escape,
    Rule::Backticks,
    Rule::Strikethrough,
    Rule::Emphasis,
    Rule::Link,
    Rule::Image,
    Rule::Autolink,
    Rule::HtmlInline,
    Rule::Entity,
];

const BALANCE_PAIRS: u32 = 1;
const STRIKETHROUGH: u32 = 2;
const EMPHASIS: u32 = 4;
const FRAGMENTS_JOIN: u32 = 8;

fn apply(rule: Rule, state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    match rule {
        Rule::Text => Ok(rules::text(state, silent)),
        Rule::Linkify => Ok(false),
        Rule::Newline => Ok(rules::newline(state, silent)),
        Rule::Escape => Ok(rules::escape(state, silent)),
        Rule::Backticks => Ok(rules::backticks(state, silent)),
        Rule::Strikethrough => delimiters::strikethrough(state, silent),
        Rule::Emphasis => delimiters::emphasis(state, silent),
        Rule::Link => links::link(state, silent),
        Rule::Image => links::image(state, silent),
        Rule::Autolink => rules::autolink(state, silent),
        Rule::HtmlInline => Ok(rules::html_inline(state, silent)),
        Rule::Entity => rules::entity(state, silent),
    }
}

/// Lets the first rule that fits take the text, and checks that it moved.
fn first_match(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    let pos = state.pos;
    for rule in ALL {
        if state.context.config.inline & (1 << rule as u32) == 0 {
            continue;
        }
        state.level += i64::from(silent);
        let found = apply(rule, state, silent);
        state.level -= i64::from(silent);
        if found? {
            if state.pos <= pos {
                return Err(Stop::Decline);
            }
            return Ok(true);
        }
    }
    Ok(false)
}

/// `skipToken`: moves over one token without making it.
fn skip_token(state: &mut State<'_, '_>) -> Outcome<()> {
    let pos = state.pos;
    if let Some(&end) = state.cache.get(&pos) {
        state.pos = end;
        return Ok(());
    }
    state.context.watch.step()?;
    let mut found = false;
    if state.level < state.context.config.max_nesting {
        state.context.enter()?;
        found = first_match(state, true)?;
        state.context.leave();
    } else {
        state.pos = state.pos_max;
    }
    if !found {
        state.pos += char_at(state.src, state.pos).map_or(1, char::len_utf8);
    }
    state.cache.insert(pos, state.pos);
    Ok(())
}

fn tokenize(state: &mut State<'_, '_>) -> Outcome<()> {
    let end = state.pos_max;
    while state.pos < end {
        state.context.watch.step()?;
        if state.level < state.context.config.max_nesting && first_match(state, false)? {
            if state.pos >= end {
                break;
            }
            continue;
        }
        let Some(c) = char_at(state.src, state.pos) else {
            return Err(Stop::Decline);
        };
        state.pending.push(c);
        state.pos += c.len_utf8();
    }
    if !state.pending.is_empty() {
        state.push_pending();
    }
    Ok(())
}

fn finish(state: &mut State<'_, '_>) -> Outcome<()> {
    let post = state.context.config.post;
    if post & BALANCE_PAIRS != 0 {
        balance::pairs(state)?;
    }
    if post & STRIKETHROUGH != 0 {
        delimiters::finish_strikethrough(state);
    }
    if post & EMPHASIS != 0 {
        delimiters::finish_emphasis(state);
    }
    if post & FRAGMENTS_JOIN != 0 {
        balance::join_fragments(&mut state.tokens);
    }
    Ok(())
}

/// `ParserInline.parse`
pub fn parse(src: &str, context: &mut Context<'_>) -> Outcome<Vec<Token>> {
    context.enter()?;
    let mut state = State::new(src, context);
    tokenize(&mut state)?;
    finish(&mut state)?;
    let tokens = std::mem::take(&mut state.tokens);
    context.leave();
    Ok(tokens)
}
