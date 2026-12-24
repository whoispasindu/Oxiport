//! `ParserCore`: the rules that run over the whole document.

use crate::block;
use crate::config::{Context, Outcome, Stop, TYPOGRAPHER};
use crate::inline;
use crate::smartquotes::smartquotes;
use crate::token::Token;
use crate::typography::replacements;

const NORMALIZE: u32 = 1;
const BLOCK: u32 = 1 << 1;
const INLINE: u32 = 1 << 2;
const REPLACEMENTS: u32 = 1 << 4;
const SMARTQUOTES: u32 = 1 << 5;
const TEXT_JOIN: u32 = 1 << 6;

fn normalize(src: &str, on: bool) -> Outcome<String> {
    if !src.contains(['\r', '\0']) {
        return Ok(src.to_owned());
    }
    if !on {
        return Err(Stop::Decline);
    }
    Ok(src
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\0', "\u{fffd}"))
}

fn blocks(src: &str, inline_mode: bool, context: &mut Context<'_>) -> Outcome<Vec<Token>> {
    if inline_mode {
        let mut token = Token::new("inline", "", 0);
        token.content = src.to_owned();
        token.map = Some((0, 1));
        token.children = Some(Vec::new());
        return Ok(vec![token]);
    }
    if src.is_empty() {
        return Ok(Vec::new());
    }
    let mut state = block::State::new(src, context);
    let end = state.line_max;
    block::tokenize(&mut state, 0, end)?;
    Ok(state.tokens)
}

fn inlines(tokens: &mut [Token], context: &mut Context<'_>) -> Outcome<()> {
    for token in tokens.iter_mut().filter(|t| t.kind == "inline") {
        context.watch.step()?;
        let children = inline::parse(&token.content, context)?;
        token.children = Some(children);
    }
    Ok(())
}

/// `_join_text_tokens`
fn join(tokens: Vec<Token>) -> Vec<Token> {
    let mut joined: Vec<Token> = Vec::with_capacity(tokens.len());
    for mut token in tokens {
        if token.kind == "text_special" {
            token.kind = "text";
        }
        match joined.last_mut() {
            Some(last) if last.kind == "text" && token.kind == "text" => {
                last.content.push_str(&token.content);
            }
            _ => joined.push(token),
        }
    }
    joined
}

fn text_join(tokens: &mut [Token]) {
    for token in tokens.iter_mut().filter(|t| t.kind == "inline") {
        let mut children = token.children.take().unwrap_or_default();
        for child in &mut children {
            if let Some(inner) = child.children.take() {
                child.children = Some(join(inner));
            }
        }
        token.children = Some(join(children));
    }
}

pub fn process(src: &str, inline_mode: bool, context: &mut Context<'_>) -> Outcome<Vec<Token>> {
    let config = context.config;
    let on = |rule: u32| config.core & rule != 0;
    let src = normalize(src, on(NORMALIZE))?;
    let mut tokens = if on(BLOCK) {
        blocks(&src, inline_mode, context)?
    } else {
        Vec::new()
    };
    if on(INLINE) {
        inlines(&mut tokens, context)?;
    }
    if config.has(TYPOGRAPHER) {
        if on(REPLACEMENTS) {
            replacements(&mut tokens);
        }
        if on(SMARTQUOTES) {
            smartquotes(&mut tokens, context)?;
        }
    }
    if on(TEXT_JOIN) {
        text_join(&mut tokens);
    }
    Ok(tokens)
}
