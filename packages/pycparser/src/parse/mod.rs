//! Builds the syntax tree. Whatever is wrong in the code is left to the original.
//!
//! The functions follow those of `c_parser.py`, so that every node gets the same place and every list is shared by
//! the same nodes.

mod constants;
mod declarations;
mod declarators;
mod expressions;
mod fixes;
mod specifiers;
mod statements;

use crate::kind::Kind;
use crate::scan::Token;
use crate::scope::Scopes;
use crate::stop::{Found, Stop, Watch};
use crate::tree::{Class, ListId, NodeId, PlaceId, Tree, Value};

/// About how many Python functions may be open in the original for the same code. Python stops at 1,000.
const DEEPEST: usize = 500;

/// How many nodes there may be, for each token and at least. Code that is read again and again makes more.
const MOST_NODES: (usize, usize) = (16, 10_000);

/// Reads tokens.
#[derive(Debug)]
pub struct Parser<'t, 's> {
    tokens: &'t [Token<'s>],
    at: usize,
    is_c23: bool,
    pub tree: Tree<'s>,
    pub scopes: Scopes<'s>,
    /// The last name that was looked up, with the version of the scopes, and what it is.
    looked_up: (usize, usize, Kind),
    depth: usize,
    watch: &'t mut Watch,
}

/// The parts of a declaration before its names.
#[derive(Clone, Debug)]
pub struct Specifiers {
    qualifiers: ListId,
    storage: ListId,
    functions: ListId,
    alignment: ListId,
    types: Vec<NodeId>,
}

/// A name that is declared, with what follows it.
#[derive(Clone, Copy, Debug, Default)]
struct Declared {
    node: Option<NodeId>,
    init: Option<NodeId>,
    bitsize: Option<NodeId>,
}

impl<'t, 's> Parser<'t, 's> {
    pub fn new(tokens: &'t [Token<'s>], is_c23: bool, watch: &'t mut Watch) -> Self {
        Self {
            tokens,
            at: 0,
            is_c23,
            tree: Tree::default(),
            scopes: Scopes::new(),
            looked_up: (usize::MAX, 0, Kind::Id),
            depth: 0,
            watch,
        }
    }

    /// Reads everything.
    pub fn run(&mut self) -> Found<NodeId> {
        let mut found = Vec::new();
        while self.kind() != Kind::End {
            self.external_declaration(&mut found)?;
        }
        let list = self.tree.list(found);
        Ok(self.tree.node(Class::FileAST, None, &[Value::List(list)]))
    }

    /// Goes deeper by about as many functions as the original.
    fn deeper<T>(&mut self, by: usize, work: impl FnOnce(&mut Self) -> Found<T>) -> Found<T> {
        self.depth += by;
        let most = self.tokens.len() * MOST_NODES.0 + MOST_NODES.1;
        if self.depth > DEEPEST || self.tree.counts().0 > most {
            return Err(Stop::NotMine);
        }
        self.watch.step()?;
        let found = work(self)?;
        self.depth -= by;
        Ok(found)
    }

    /// The kind of the next token.
    fn kind(&mut self) -> Kind {
        self.kind_after(0)
    }

    /// The kind of the token after `skipped` others.
    fn kind_after(&mut self, skipped: usize) -> Kind {
        let at = self.at + skipped;
        let Some(token) = self.tokens.get(at) else {
            return Kind::End;
        };
        if token.kind != Kind::Id {
            return token.kind;
        }
        let version = self.scopes.version;
        if (self.looked_up.0, self.looked_up.1) != (at, version) {
            let kind = match self.scopes.is_type(token.text) {
                true => Kind::TypeId,
                false => Kind::Id,
            };
            self.looked_up = (at, version, kind);
        }
        self.looked_up.2
    }

    /// The next token, whatever it is.
    fn take(&mut self) -> Found<Token<'s>> {
        let token = self.tokens.get(self.at).ok_or(Stop::NotMine)?;
        self.at += 1;
        Ok(*token)
    }

    /// The next token if it is of this kind.
    fn accept(&mut self, kind: Kind) -> Option<Token<'s>> {
        if self.kind() != kind {
            return None;
        }
        self.take().ok()
    }

    /// The next token, which has to be of this kind.
    fn expect(&mut self, kind: Kind) -> Found<Token<'s>> {
        self.accept(kind).ok_or(Stop::NotMine)
    }

    /// A new place object.
    fn place(&mut self, token: &Token<'s>) -> Option<PlaceId> {
        Some(self.tree.place(token.place))
    }

    fn place_of(&self, node: NodeId) -> Found<Option<PlaceId>> {
        self.tree.place_of(node)
    }

    /// `int`, where C does not need it.
    fn implicit_int(&mut self, place: Option<PlaceId>) -> NodeId {
        let names = self.tree.list(vec![Value::Text("int")]);
        self.tree
            .node(Class::IdentifierType, place, &[Value::List(names)])
    }

    fn list(&mut self, nodes: impl IntoIterator<Item = NodeId>) -> Value<'s> {
        Value::List(self.tree.list(nodes.into_iter().map(Value::Node).collect()))
    }
}
