//! Finds rules and declarations in a list of tokens, as the functions of `parser.py` do.

use std::ops::Range;

/// What matters about a token here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Space,
    Comment,
    AtKeyword,
    Ident,
    /// The name `important`.
    Important,
    Semicolon,
    Colon,
    Bang,
    /// `<!--` or `-->`.
    Html,
    Curly,
    Other,
}

/// The message of an error.
#[derive(Clone, Copy, Debug)]
pub enum Message {
    Fixed(&'static str),
    /// Something else is where the name of a declaration has to be.
    NoName,
    /// Something follows the only rule.
    Extra,
}

/// A part of the result. The numbers are places in the list of tokens.
#[derive(Debug)]
pub enum Part {
    Empty,
    Token(usize),
    AtRule {
        keyword: usize,
        prelude: Range<usize>,
        block: Option<usize>,
    },
    Rule {
        first: usize,
        prelude: Range<usize>,
        block: usize,
    },
    Declaration {
        name: usize,
        value: Range<usize>,
        is_important: bool,
    },
    Error {
        at: usize,
        kind: &'static str,
        message: Message,
    },
}

/// Which lists of parts there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Stylesheet,
    Rules,
    Declarations,
    Contents,
}

const EOF: &str = "EOF reached before {} block for a qualified rule.";
const STOP: &str = "Stop token reached before {} block for a qualified rule.";

fn invalid(at: usize, message: Message) -> Part {
    Part::Error {
        at,
        kind: "invalid",
        message,
    }
}

/// The tokens that are left.
#[derive(Debug)]
pub struct Tokens<'a> {
    kinds: &'a [Kind],
    at: usize,
}

impl<'a> Tokens<'a> {
    pub fn new(kinds: &'a [Kind]) -> Self {
        Self { kinds, at: 0 }
    }

    /// `parse_one_component_value`.
    pub fn one_value(mut self) -> Part {
        let first = self.significant();
        match (first, self.significant()) {
            (None, _) => Part::Empty,
            (_, Some(at)) => Part::Error {
                at,
                kind: "extra-input",
                message: Message::Fixed("Got more than one token"),
            },
            (Some(first), None) => Part::Token(first),
        }
    }

    /// `parse_one_declaration`.
    pub fn one_declaration(mut self) -> Part {
        match self.significant() {
            None => Part::Empty,
            Some(name) => declaration(self.kinds, name),
        }
    }

    /// `parse_one_rule`.
    pub fn one_rule(mut self) -> Part {
        let Some(first) = self.significant() else {
            return Part::Empty;
        };
        let rule = self.any_rule(first);
        match self.significant() {
            None => rule,
            Some(at) => Part::Error {
                at,
                kind: "extra-input",
                message: Message::Extra,
            },
        }
    }

    /// The next part of a list.
    pub fn next_part(
        &mut self,
        layout: Layout,
        is_without_comments: bool,
        is_without_space: bool,
    ) -> Option<Part> {
        loop {
            let (at, kind) = self.next()?;
            let is_rules = matches!(layout, Layout::Stylesheet | Layout::Rules);
            match kind {
                Kind::Space if is_without_space => {}
                Kind::Comment if is_without_comments => {}
                Kind::Space | Kind::Comment => return Some(Part::Token(at)),
                Kind::Html if layout == Layout::Stylesheet => {}
                Kind::Semicolon if !is_rules => {}
                Kind::AtKeyword => return Some(self.at_rule(at)),
                _ if is_rules => return Some(self.rule(at)),
                _ if layout == Layout::Declarations => return Some(self.declaration(at)),
                _ => return Some(self.content(at)),
            }
        }
    }

    fn next(&mut self) -> Option<(usize, Kind)> {
        let at = self.at;
        let kind = *self.kinds.get(at)?;
        self.at += 1;
        Some((at, kind))
    }

    /// `_next_significant`.
    fn significant(&mut self) -> Option<usize> {
        loop {
            let (at, kind) = self.next()?;
            if !matches!(kind, Kind::Space | Kind::Comment) {
                return Some(at);
            }
        }
    }

    fn any_rule(&mut self, first: usize) -> Part {
        if self.kinds.get(first) == Some(&Kind::AtKeyword) {
            self.at_rule(first)
        } else {
            self.rule(first)
        }
    }

    /// `_consume_at_rule`.
    fn at_rule(&mut self, keyword: usize) -> Part {
        let start = self.at;
        let mut block = None;
        let mut end = self.kinds.len();
        while let Some((at, kind)) = self.next() {
            if matches!(kind, Kind::Curly | Kind::Semicolon) {
                block = (kind == Kind::Curly).then_some(at);
                end = at;
                break;
            }
        }
        Part::AtRule {
            keyword,
            prelude: start..end,
            block,
        }
    }

    /// `_consume_qualified_rule` without a token that stops it.
    fn rule(&mut self, first: usize) -> Part {
        self.at = first;
        while let Some((at, kind)) = self.next() {
            if kind == Kind::Curly {
                return Part::Rule {
                    first,
                    prelude: first..at,
                    block: at,
                };
            }
        }
        invalid(self.at - 1, Message::Fixed(EOF))
    }

    /// `_consume_declaration_in_list`.
    fn declaration(&mut self, name: usize) -> Part {
        let mut end = self.kinds.len();
        while let Some((at, kind)) = self.next() {
            if kind == Kind::Semicolon {
                end = at;
                break;
            }
        }
        declaration(self.kinds.get(..end).unwrap_or_default(), name)
    }

    /// `_consume_blocks_content`: a declaration, or else a rule that ends at a semicolon.
    fn content(&mut self, first: usize) -> Part {
        self.at = first;
        let mut last = None;
        while let Some((at, kind)) = self.next() {
            if matches!(kind, Kind::Curly | Kind::Semicolon) {
                last = Some((at, kind));
                break;
            }
        }
        let end = match last {
            Some((at, Kind::Semicolon)) => at,
            _ => self.at,
        };
        let found = declaration(self.kinds.get(..end).unwrap_or_default(), first);
        match (found, last) {
            (found @ Part::Declaration { .. }, _) => found,
            (_, Some((block, Kind::Curly))) => Part::Rule {
                first,
                prelude: first..block,
                block,
            },
            (_, Some((at, _))) => invalid(at, Message::Fixed(STOP)),
            (_, None) => invalid(self.at - 1, Message::Fixed(EOF)),
        }
    }
}

/// `_parse_declaration` for all tokens from the name on.
fn declaration(kinds: &[Kind], name: usize) -> Part {
    if !matches!(kinds.get(name), Some(Kind::Ident | Kind::Important)) {
        return invalid(name, Message::NoName);
    }
    let mut rest = Tokens {
        kinds,
        at: name + 1,
    };
    let Some(colon) = rest.significant() else {
        let message = "Expected ':' after declaration name, got EOF";
        return invalid(name, Message::Fixed(message));
    };
    if kinds.get(colon) != Some(&Kind::Colon) {
        let message = "Expected ':' after declaration name, got {colon.type}.";
        return invalid(colon, Message::Fixed(message));
    }
    let (mut bang, mut is_important) = (None, false);
    let (mut is_filled, mut has_block) = (false, false);
    while let Some((at, kind)) = rest.next() {
        match kind {
            Kind::Bang if bang.is_none() => bang = Some(at),
            Kind::Important if bang.is_some() && !is_important => is_important = true,
            Kind::Space | Kind::Comment => {}
            _ => {
                (bang, is_important) = (None, false);
                has_block |= kind == Kind::Curly && is_filled;
                is_filled = true;
            }
        }
    }
    if has_block {
        return invalid(colon, Message::Fixed("Declaration contains {} block"));
    }
    let end = bang.filter(|_| is_important).unwrap_or(kinds.len());
    Part::Declaration {
        name,
        value: colon + 1..end,
        is_important,
    }
}
