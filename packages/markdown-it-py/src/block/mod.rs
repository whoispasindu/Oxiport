//! `ParserBlock`: the loop that gives lines to the block rules.

mod code;
mod lists;
mod paragraphs;
mod quote;
mod reference;
mod simple;
mod state;
mod table;

pub use state::State;

use crate::config::{Context, Outcome, Stop};

/// The block rules, in the order of the library. Their numbers are the bits of `Config::block`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Table,
    Code,
    Fence,
    Blockquote,
    Hr,
    List,
    Reference,
    HtmlBlock,
    Heading,
    Lheading,
    Paragraph,
}

use Rule::{
    Blockquote, Code, Fence, Heading, Hr, HtmlBlock, Lheading, List, Paragraph, Reference, Table,
};

const ALL: [Rule; 11] = [
    Table, Code, Fence, Blockquote, Hr, List, Reference, HtmlBlock, Heading, Lheading, Paragraph,
];
/// The rules that can end a paragraph, and also a reference.
const ENDS_PARAGRAPH: [Rule; 7] = [Table, Fence, Blockquote, Hr, List, HtmlBlock, Heading];
const ENDS_QUOTE: [Rule; 6] = [Fence, Blockquote, Hr, List, HtmlBlock, Heading];
const ENDS_LIST: [Rule; 3] = [Fence, Blockquote, Hr];

#[derive(Clone, Copy)]
pub enum Chain {
    Paragraph,
    Quote,
    List,
}

fn is_on(context: &Context<'_>, rule: Rule) -> bool {
    context.config.block & (1 << rule as u32) != 0
}

fn apply(
    rule: Rule,
    state: &mut State<'_, '_>,
    line: usize,
    end: usize,
    silent: bool,
) -> Outcome<bool> {
    match rule {
        Table => table::table(state, line, end, silent),
        Code => code::code(state, line, end),
        Fence => code::fence(state, line, end, silent),
        Blockquote => quote::blockquote(state, line, end, silent),
        Hr => simple::hr(state, line, silent),
        List => lists::list(state, line, end, silent),
        Reference => reference::reference(state, line, silent),
        HtmlBlock => simple::html_block(state, line, end, silent),
        Heading => simple::heading(state, line, silent),
        Lheading => paragraphs::lheading(state, line, end),
        Paragraph => paragraphs::paragraph(state, line),
    }
}

/// Whether one of the rules of a chain starts at a line.
pub fn interrupts(
    state: &mut State<'_, '_>,
    chain: Chain,
    line: usize,
    end: usize,
) -> Outcome<bool> {
    let rules: &[Rule] = match chain {
        Chain::Paragraph => &ENDS_PARAGRAPH,
        Chain::Quote => &ENDS_QUOTE,
        Chain::List => &ENDS_LIST,
    };
    state.context.watch.step()?;
    for &rule in rules {
        if is_on(state.context, rule) && apply(rule, state, line, end, true)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn apply_first(state: &mut State<'_, '_>, line: usize, end: usize) -> Outcome<bool> {
    for rule in ALL {
        if is_on(state.context, rule) && apply(rule, state, line, end, false)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn lines(state: &mut State<'_, '_>, start: usize, end: usize) -> Outcome<()> {
    let mut line = start;
    let mut had_empty = false;
    while line < end {
        state.context.watch.step()?;
        line = state.skip_empty_lines(line);
        state.line = line;
        if line >= end || state.line_info(line).indent < state.blk_indent {
            break;
        }
        if state.level >= state.context.config.max_nesting {
            state.line = end;
            break;
        }
        if !apply_first(state, line, end)? || state.line <= line {
            return Err(Stop::Decline);
        }
        state.tight = !had_empty;
        line = state.line;
        if line > 0 && line - 1 < end && state.is_empty(line - 1) {
            had_empty = true;
        }
        if line < end && state.is_empty(line) {
            had_empty = true;
            line += 1;
            state.line = line;
        }
    }
    Ok(())
}

/// `ParserBlock.tokenize`
pub fn tokenize(state: &mut State<'_, '_>, start: usize, end: usize) -> Outcome<()> {
    state.context.enter()?;
    let done = lines(state, start, end);
    state.context.leave();
    done
}
