//! Statements and pragmas.

use super::Parser;
use crate::kind::Kind;
use crate::scan::Token;
use crate::stop::{Found, Stop};
use crate::tree::{Class, NodeId, Value};

impl<'s> Parser<'_, 's> {
    fn statement(&mut self) -> Found<NodeId> {
        match self.kind() {
            Kind::Case | Kind::Default => self.labeled_statement(),
            Kind::Id if self.kind_after(1) == Kind::Colon => self.labeled_statement(),
            Kind::LBrace => self.compound_statement(true),
            Kind::If => self.if_statement(),
            Kind::Switch => {
                let token = self.take()?;
                let value = self.condition()?;
                let body = self.body()?;
                let node = self.simple(Class::Switch, &token, &[value, body]);
                self.fix_switch(node)?;
                Ok(node)
            }
            Kind::While => {
                let token = self.take()?;
                let condition = self.condition()?;
                let body = self.body()?;
                Ok(self.simple(Class::While, &token, &[condition, body]))
            }
            Kind::Do => {
                let token = self.take()?;
                let body = self.body()?;
                self.expect(Kind::While)?;
                let condition = self.condition()?;
                self.expect(Kind::Semi)?;
                Ok(self.simple(Class::DoWhile, &token, &[condition, body]))
            }
            Kind::For => self.for_statement(),
            Kind::Goto | Kind::Break | Kind::Continue | Kind::Return => self.jump_statement(),
            Kind::Pragma | Kind::PragmaWord => self.pragma(),
            _ => {
                let value = self.optional_expression()?;
                let end = self.expect(Kind::Semi)?;
                match value {
                    Value::Node(value) => Ok(value),
                    _ => Ok(self.simple(Class::EmptyStatement, &end, &[])),
                }
            }
        }
    }

    /// A node at the place of a token.
    pub(super) fn simple(
        &mut self,
        class: Class,
        token: &Token<'s>,
        values: &[Value<'s>],
    ) -> NodeId {
        let place = self.place(token);
        self.tree.node(class, place, values)
    }

    /// A value in parentheses.
    fn condition(&mut self) -> Found<Value<'s>> {
        self.expect(Kind::LParen)?;
        let value = self.expression()?;
        self.expect(Kind::RParen)?;
        Ok(Value::Node(value))
    }

    /// The statement that belongs to another one.
    fn body(&mut self) -> Found<Value<'s>> {
        self.deeper(3, |parser| {
            if !parser.kind().is_pragma() {
                return Ok(Value::Node(parser.statement()?));
            }
            let mut items = Vec::new();
            parser.pragmas(&mut items)?;
            items.push(Value::Node(parser.statement()?));
            let Some(Value::Node(first)) = items.first() else {
                return Err(Stop::NotMine);
            };
            let place = parser.place_of(*first)?;
            let items = Value::List(parser.tree.list(items));
            Ok(Value::Node(parser.tree.node(
                Class::Compound,
                place,
                &[items],
            )))
        })
    }

    pub(super) fn compound_statement(&mut self, has_scope: bool) -> Found<NodeId> {
        let brace = self.expect(Kind::LBrace)?;
        if has_scope {
            self.scopes.push();
        }
        let mut items = Value::None;
        if self.accept(Kind::RBrace).is_none() {
            let mut found = Vec::new();
            self.deeper(3, |parser| {
                while !matches!(parser.kind(), Kind::RBrace | Kind::End) {
                    parser.block_item(&mut found)?;
                }
                Ok(())
            })?;
            self.expect(Kind::RBrace)?;
            items = Value::List(self.tree.list(found));
        }
        if has_scope {
            self.scopes.pop();
        }
        Ok(self.simple(Class::Compound, &brace, &[items]))
    }

    fn block_item(&mut self, found: &mut Vec<Value<'s>>) -> Found<()> {
        let kind = self.kind();
        if kind == Kind::StaticAssert || kind.starts_declaration() {
            return self.declaration(found);
        }
        found.push(Value::Node(self.statement()?));
        Ok(())
    }

    fn labeled_statement(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        let mut value = None;
        if token.kind == Kind::Case {
            value = Some(Value::Node(self.conditional_expression()?));
        }
        self.expect(Kind::Colon)?;
        let body = match self.kind().starts_statement() {
            true => self.body()?,
            false => Value::Node(self.simple(Class::EmptyStatement, &token, &[])),
        };
        let attributes = self.tree.empty();
        if token.kind == Kind::Id {
            let values = [Value::Text(token.text), body, attributes];
            return Ok(self.simple(Class::Label, &token, &values));
        }
        let body = Value::List(self.tree.list(vec![body]));
        Ok(match value {
            Some(value) => self.simple(Class::Case, &token, &[value, body, attributes]),
            None => self.simple(Class::Default, &token, &[body, attributes]),
        })
    }

    fn if_statement(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        let condition = self.condition()?;
        let body = self.body()?;
        let mut other = Value::None;
        if self.accept(Kind::Else).is_some() {
            other = self.body()?;
        }
        Ok(self.simple(Class::If, &token, &[condition, body, other]))
    }

    fn for_statement(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        self.expect(Kind::LParen)?;
        let kind = self.kind();
        let has_names = kind == Kind::StaticAssert || kind.starts_declaration();
        let init = if has_names {
            self.scopes.push();
            let mut found = Vec::new();
            self.declaration(&mut found)?;
            let found = Value::List(self.tree.list(found));
            Value::Node(self.simple(Class::DeclList, &token, &[found]))
        } else {
            let init = self.optional_expression()?;
            self.expect(Kind::Semi)?;
            init
        };
        let condition = self.optional_expression()?;
        self.expect(Kind::Semi)?;
        let next = self.optional_expression()?;
        self.expect(Kind::RParen)?;
        let body = self.body()?;
        if has_names {
            self.scopes.pop();
        }
        Ok(self.simple(Class::For, &token, &[init, condition, next, body]))
    }

    fn jump_statement(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        let (class, value) = match token.kind {
            Kind::Goto => {
                let name = self.expect(Kind::Id)?;
                (Class::Goto, Some(Value::Text(name.text)))
            }
            Kind::Break => (Class::Break, None),
            Kind::Continue => (Class::Continue, None),
            _ if self.kind() == Kind::Semi => (Class::Return, Some(Value::None)),
            _ => (Class::Return, Some(Value::Node(self.expression()?))),
        };
        self.expect(Kind::Semi)?;
        Ok(self.simple(class, &token, value.as_slice()))
    }

    pub(super) fn pragma(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        if token.kind == Kind::Pragma {
            let (token, text) = match self.accept(Kind::PragmaText) {
                Some(text) => (text, text.text),
                None => (token, ""),
            };
            return Ok(self.simple(Class::Pragma, &token, &[Value::Text(text)]));
        }
        let paren = self.expect(Kind::LParen)?;
        let text = self.string()?;
        self.expect(Kind::RParen)?;
        Ok(self.simple(Class::Pragma, &paren, &[Value::Node(text)]))
    }

    /// Reads all pragmas that come next.
    pub(super) fn pragmas(&mut self, found: &mut Vec<Value<'s>>) -> Found<()> {
        while self.kind().is_pragma() {
            found.push(Value::Node(self.pragma()?));
        }
        Ok(())
    }

    pub(super) fn static_assert(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        self.expect(Kind::LParen)?;
        let condition = Value::Node(self.conditional_expression()?);
        let mut message = Value::None;
        if self.accept(Kind::Comma).is_some() {
            message = Value::Node(self.string()?);
        }
        self.expect(Kind::RParen)?;
        self.expect(Kind::Semi)?;
        Ok(self.simple(Class::StaticAssert, &token, &[condition, message]))
    }
}
