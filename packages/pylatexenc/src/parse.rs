//! Parses a full node list and its groups, environments and math.

use crate::context::Context;
use crate::specs::Specs;
use crate::state::State;
use crate::stop::{Found, Stop};
use crate::text::Text;
use crate::token::{Kind as Tok, Lexer, Token};
use crate::tree::{Kind, Math, Node};

#[derive(Clone, Copy, Debug)]
pub enum End<'a> {
    Text,
    Brace(char),
    Environment(&'a str),
    Math(Math),
}

#[derive(Debug)]
pub struct Parser<'a, 'text> {
    pub lexer: Lexer<'a, 'text>,
    pub states: Vec<State<'a>>,
    pub nonempty: Vec<bool>,
    pub default: State<'a>,
    contexts: Vec<Context<'a>>,
    pub indices: [usize; 2],
    specs: &'text Specs,
}

impl<'a, 'text> Parser<'a, 'text> {
    pub fn new(
        text: &'text Text<'a>,
        states: Vec<State<'a>>,
        nonempty: Vec<bool>,
        default: State<'a>,
        contexts: Vec<Context<'a>>,
        specs: &'text Specs,
    ) -> Self {
        Self {
            lexer: Lexer::new(text),
            states,
            nonempty,
            default,
            contexts,
            indices: [0, 1],
            specs,
        }
    }

    pub fn state(&self, index: usize) -> Found<State<'a>> {
        self.states.get(index).copied().ok_or(Stop::NotMine)
    }

    pub fn push_state(&mut self, state: State<'a>) -> usize {
        let index = self.states.len();
        self.states.push(state);
        index
    }

    pub fn token(
        &mut self,
        at: usize,
        state: State<'_>,
        square: bool,
        env: bool,
    ) -> Found<Token<'a>> {
        let index = *self.indices.get(state.origin).ok_or(Stop::NotMine)?;
        let context = self.contexts.get(index).ok_or(Stop::NotMine)?;
        self.lexer
            .scan(at, context, state.math && state.dollar, square, env)
    }

    pub fn list(
        &mut self,
        mut at: usize,
        state: usize,
        end: End<'a>,
        depth: usize,
    ) -> Found<(Vec<Node<'a>>, usize)> {
        if depth > 60 {
            return Err(Stop::NotMine);
        }
        let mut nodes = Vec::new();
        let mut chars = at;
        let current = self.state(state)?;
        loop {
            let token = self.token(at, current, matches!(end, End::Brace(']')), true)?;
            if matches!(token.kind, Tok::Char) {
                at = token.end;
                continue;
            }
            if chars < token.start {
                nodes.push(Node::chars(chars, token.start, state));
            }
            if end.accepts(&token.kind)? {
                return Ok((nodes, token.end));
            }
            let node = self.node(token, state, depth.saturating_add(1))?;
            at = node.end;
            chars = at;
            nodes.push(node);
        }
    }

    pub fn group(
        &mut self,
        token: Token<'a>,
        open: char,
        state: usize,
        depth: usize,
    ) -> Found<Node<'a>> {
        let close = if open == '[' { ']' } else { '}' };
        let (nodes, end) = self.list(token.end, state, End::Brace(close), depth)?;
        Ok(Node::new(
            token.start,
            end,
            state,
            Kind::Group(open, close, nodes),
        ))
    }

    fn node(&mut self, token: Token<'a>, state: usize, depth: usize) -> Found<Node<'a>> {
        let (kind, end) = match token.kind {
            Tok::Open(open) => return self.group(token, open, state, depth),
            Tok::Comment(value, post) => (Kind::Comment(value, post), token.end),
            Tok::Macro(name, post) => {
                let spec = self.lookup(state, name, false)?;
                let (args, end) = self.arguments(&spec.args, token.end, state, depth)?;
                (Kind::Macro(name, post, args), end)
            }
            Tok::Special(spec) => {
                let parser = spec.args.as_ref().ok_or(Stop::NotMine)?;
                let (args, end) = self.arguments(parser, token.end, state, depth)?;
                (Kind::Special(spec, args), end)
            }
            Tok::Begin(name) => self.environment(name, token.end, state, depth)?,
            Tok::Math(open) => {
                let close = open.closing().ok_or(Stop::NotMine)?;
                let inner = self.push_state(self.state(state)?.for_math(open));
                let (nodes, end) = self.list(token.end, inner, End::Math(close), depth)?;
                (Kind::Math(open, close, inner, nodes), end)
            }
            _ => return Err(Stop::NotMine),
        };
        Ok(Node::new(token.start, end, state, kind))
    }

    fn lookup(&mut self, state: usize, name: &'a str, env: bool) -> Found<crate::specs::Spec> {
        let context = *self
            .indices
            .get(self.state(state)?.origin)
            .ok_or(Stop::NotMine)?;
        self.contexts
            .get_mut(context)
            .ok_or(Stop::NotMine)?
            .lookup(name, env, self.specs)
    }

    fn environment(
        &mut self,
        name: &'a str,
        at: usize,
        state: usize,
        depth: usize,
    ) -> Found<(Kind<'a>, usize)> {
        let spec = self.lookup(state, name, true)?;
        let (args, at) = self.arguments(&spec.args, at, state, depth)?;
        let inner = if spec.math {
            self.push_state(self.state(state)?.for_environment(name))
        } else {
            state
        };
        let (children, end) = self.list(at, inner, End::Environment(name), depth)?;
        Ok((
            Kind::Environment(name, children, args.ok_or(Stop::NotMine)?),
            end,
        ))
    }
}

impl End<'_> {
    fn accepts(self, token: &Tok<'_>) -> Found<bool> {
        match token {
            Tok::Eof if matches!(self, Self::Text) => Ok(true),
            Tok::Close(actual) if matches!(self, Self::Brace(wanted) if wanted == *actual) => {
                Ok(true)
            }
            Tok::End(actual) if matches!(self, Self::Environment(wanted) if wanted == *actual) => {
                Ok(true)
            }
            Tok::Math(actual) if matches!(self, Self::Math(wanted) if wanted == *actual) => {
                Ok(true)
            }
            Tok::Eof | Tok::Close(_) | Tok::End(_) => Err(Stop::NotMine),
            _ => Ok(false),
        }
    }
}
