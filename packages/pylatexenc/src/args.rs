//! Reads standard arguments, expressions and verbatim content.

use std::sync::Arc;

use crate::parse::Parser;
use crate::specs::{Arguments, Standard};
use crate::stop::{Found, Stop};
use crate::token::Kind as Tok;
use crate::tree::{Kind, Node, Parsed};

impl<'a> Parser<'a, '_> {
    pub fn arguments(
        &mut self,
        args: &Arguments,
        at: usize,
        state: usize,
        depth: usize,
    ) -> Found<(Option<Parsed<'a>>, usize)> {
        match args {
            Arguments::None => Ok((None, at)),
            Arguments::Standard(spec) => self.standard(spec, at, state, depth),
            Arguments::VerbMacro => self.verbatim(at, state, true),
            Arguments::VerbEnvironment => self.verbatim(at, state, false),
        }
    }

    fn standard(
        &mut self,
        spec: &Arc<Standard>,
        mut at: usize,
        state: usize,
        depth: usize,
    ) -> Found<(Option<Parsed<'a>>, usize)> {
        let mut nodes = Vec::with_capacity(spec.kinds.len());
        for (index, &kind) in spec.kinds.iter().enumerate() {
            self.lexer.watch.step()?;
            let mode = spec.modes.get(index).copied().flatten();
            let node = match kind {
                b'{' => {
                    let inner = self.argument_state(state, mode)?;
                    Some(self.expression(at, inner, depth)?)
                }
                b'[' if spec.no_space && self.lexer.space_at(at)? => None,
                b'[' => {
                    let inner = self.argument_state(state, mode)?;
                    self.optional(at, inner, depth)?
                }
                b'*' => self.star(at, state, mode)?,
                _ => return Err(Stop::NotMine),
            };
            if let Some(node) = &node {
                at = node.end;
            }
            nodes.push(node);
        }
        Ok((Some(Parsed::Standard(Arc::clone(spec), nodes)), at))
    }

    fn argument_state(&mut self, state: usize, mode: Option<bool>) -> Found<usize> {
        let parent = self.state(state)?;
        let Some(mode) = mode.filter(|mode| *mode != parent.math) else {
            return Ok(state);
        };
        let nonempty = *self.nonempty.get(parent.origin).ok_or(Stop::NotMine)?;
        Ok(self.push_state(parent.with_mode(mode, nonempty)))
    }

    fn optional(&mut self, at: usize, state: usize, depth: usize) -> Found<Option<Node<'a>>> {
        let token = self.token(at, self.state(state)?, true, false)?;
        if matches!(token.kind, Tok::Open('[')) {
            return self.group(token, '[', state, depth).map(Some);
        }
        Ok(None)
    }

    fn star(&mut self, at: usize, state: usize, mode: Option<bool>) -> Found<Option<Node<'a>>> {
        let token = self.token(at, self.default, false, true)?;
        match token.kind {
            Tok::Char if self.lexer.text.at(token.start) == Some('*') => {
                let inner = self.argument_state(state, mode)?;
                Ok(Some(Node::chars(token.start, token.end, inner)))
            }
            Tok::Eof => Err(Stop::NotMine),
            _ => Ok(None),
        }
    }

    fn expression(&mut self, mut at: usize, state: usize, depth: usize) -> Found<Node<'a>> {
        let current = self.state(state)?;
        loop {
            let token = self.token(at, current, false, false)?;
            let kind = match token.kind {
                Tok::Macro("end", _) | Tok::Eof => return Err(Stop::NotMine),
                Tok::Macro(name, post) => Kind::Macro(name, post, None),
                Tok::Special(spec) => Kind::Special(spec, None),
                Tok::Comment(..) => {
                    at = token.end;
                    continue;
                }
                Tok::Open('{') => return self.group(token, '{', state, depth),
                Tok::Close(_) => return Ok(Node::chars(token.start, token.start, state)),
                Tok::Char => Kind::Chars,
                Tok::Math(math) if math.spelling().starts_with('\\') => {
                    Kind::Macro(math.spelling(), "", Some(Parsed::Default))
                }
                Tok::Math(_) => Kind::Chars,
                _ => return Err(Stop::NotMine),
            };
            return Ok(Node::new(token.start, token.end, state, kind));
        }
    }

    fn verbatim(
        &mut self,
        mut at: usize,
        state: usize,
        inline: bool,
    ) -> Found<(Option<Parsed<'a>>, usize)> {
        if inline {
            while self.lexer.space_at(at)? {
                self.lexer.watch.step()?;
                at = at.saturating_add(1);
            }
        }
        let delim = if inline {
            Some(self.lexer.text.at(at).ok_or(Stop::NotMine)?)
        } else {
            None
        };
        let start = at.saturating_add(usize::from(inline));
        let mut end = start;
        while let Some(ch) = self.lexer.text.at(end) {
            self.lexer.watch.step()?;
            if delim == Some(ch) || (!inline && self.lexer.text.starts(end, r"\end{verbatim}")) {
                let chars = Node::chars(start, end, state);
                let args = Parsed::Verbatim(Box::new(chars), delim);
                return Ok((Some(args), end.saturating_add(usize::from(inline))));
            }
            end = end.saturating_add(1);
        }
        Err(Stop::NotMine)
    }
}
