//! Expressions and initializers.

use super::Parser;
use crate::kind::Kind;
use crate::scan::Token;
use crate::stop::{Found, Stop};
use crate::tree::{Class, NodeId, Value};

/// A type in parentheses.
struct InParens<'s> {
    node: NodeId,
    paren: Token<'s>,
    storage: Vec<Value<'s>>,
}

impl<'s> Parser<'_, 's> {
    pub(super) fn optional_expression(&mut self) -> Found<Value<'s>> {
        match self.kind().starts_expression() {
            true => Ok(Value::Node(self.expression()?)),
            false => Ok(Value::None),
        }
    }

    /// A node at the place of another one.
    fn at_place_of(&mut self, first: NodeId, class: Class, values: &[Value<'s>]) -> Found<NodeId> {
        let place = self.place_of(first)?;
        Ok(self.tree.node(class, place, values))
    }

    pub(super) fn expression(&mut self) -> Found<NodeId> {
        let first = self.assignment_expression()?;
        if self.kind() != Kind::Comma {
            return Ok(first);
        }
        self.expression_list(first)
    }

    /// The rest of values with commas between them.
    fn expression_list(&mut self, first: NodeId) -> Found<NodeId> {
        let mut found = vec![first];
        while self.accept(Kind::Comma).is_some() {
            found.push(self.assignment_expression()?);
        }
        let found = self.list(found);
        self.at_place_of(first, Class::ExprList, &[found])
    }

    pub(super) fn assignment_expression(&mut self) -> Found<NodeId> {
        self.deeper(2, |parser| {
            let left = parser.conditional_expression()?;
            if !matches!(parser.kind(), Kind::Equals | Kind::Assign) {
                return Ok(left);
            }
            let operator = Value::Text(parser.take()?.text);
            let right = parser.assignment_expression()?;
            let values = [operator, Value::Node(left), Value::Node(right)];
            parser.at_place_of(left, Class::Assignment, &values)
        })
    }

    pub(super) fn conditional_expression(&mut self) -> Found<NodeId> {
        self.deeper(1, |parser| {
            let first = parser.cast_expression()?;
            let first = parser.binary_expression(0, first)?;
            if parser.accept(Kind::Question).is_none() {
                return Ok(first);
            }
            let yes = parser.expression()?;
            parser.expect(Kind::Colon)?;
            let no = parser.conditional_expression()?;
            let values = [Value::Node(first), Value::Node(yes), Value::Node(no)];
            parser.at_place_of(first, Class::TernaryOp, &values)
        })
    }

    fn binary_expression(&mut self, least: u8, mut left: NodeId) -> Found<NodeId> {
        while let Some(own) = self.kind().precedence().filter(|own| *own >= least) {
            let operator = Value::Text(self.take()?.text);
            let mut right = self.cast_expression()?;
            while let Some(next) = self.kind().precedence().filter(|next| *next > own) {
                right = self.deeper(1, |parser| parser.binary_expression(next, right))?;
            }
            let values = [operator, Value::Node(left), Value::Node(right)];
            left = self.at_place_of(left, Class::BinaryOp, &values)?;
        }
        Ok(left)
    }

    /// Reads a type in parentheses if there is one.
    fn type_in_parens(&mut self) -> Found<Option<InParens<'s>>> {
        let start = self.at;
        if self.kind() != Kind::LParen || !self.kind_after(1).starts_declaration() {
            return Ok(None);
        }
        let paren = self.take()?;
        let mut storage = Vec::new();
        while self.kind().is_storage() {
            if !self.is_c23 {
                return Err(Stop::NotMine);
            }
            storage.push(Value::Text(self.take()?.text));
        }
        let node = self.deeper(2, Self::type_name)?;
        if self.accept(Kind::RParen).is_none() {
            self.at = start;
            return Ok(None);
        }
        if !storage.is_empty() && self.kind() != Kind::LBrace {
            return Err(Stop::NotMine);
        }
        Ok(Some(InParens {
            node,
            paren,
            storage,
        }))
    }

    fn cast_expression(&mut self) -> Found<NodeId> {
        self.deeper(3, |parser| {
            let start = parser.at;
            if let Some(found) = parser.type_in_parens()? {
                if parser.kind() != Kind::LBrace {
                    let value = parser.cast_expression()?;
                    let values = [Value::Node(found.node), Value::Node(value)];
                    return Ok(parser.simple(Class::Cast, &found.paren, &values));
                }
                parser.at = start;
            }
            parser.unary_expression()
        })
    }

    fn unary_expression(&mut self) -> Found<NodeId> {
        let kind = self.kind();
        match kind {
            Kind::Step | Kind::And | Kind::Times | Kind::Plus | Kind::Minus | Kind::Not => {
                let token = self.take()?;
                let value = match kind {
                    Kind::Step => self.deeper(1, Self::unary_expression)?,
                    _ => self.cast_expression()?,
                };
                let values = [Value::Text(token.text), Value::Node(value)];
                self.at_place_of(value, Class::UnaryOp, &values)
            }
            Kind::Sizeof => {
                let token = self.take()?;
                let start = self.at;
                let mut value = None;
                if let Some(found) = self.type_in_parens()? {
                    if self.kind() == Kind::LBrace {
                        self.at = start;
                    } else {
                        value = Some(found.node);
                    }
                }
                let value = match value {
                    Some(value) => value,
                    None => self.deeper(1, Self::unary_expression)?,
                };
                let values = [Value::Text(token.text), Value::Node(value)];
                Ok(self.simple(Class::UnaryOp, &token, &values))
            }
            Kind::Alignof => {
                let token = self.take()?;
                self.expect(Kind::LParen)?;
                let value = self.deeper(2, Self::type_name)?;
                self.expect(Kind::RParen)?;
                let values = [Value::Text(token.text), Value::Node(value)];
                Ok(self.simple(Class::UnaryOp, &token, &values))
            }
            _ => self.postfix_expression(),
        }
    }

    fn postfix_expression(&mut self) -> Found<NodeId> {
        let start = self.at;
        let mut literal = None;
        if let Some(found) = self.type_in_parens()? {
            if self.kind() == Kind::LBrace {
                let init = self.initializer()?;
                let storage = Value::List(self.tree.list(found.storage));
                let values = [Value::Node(found.node), Value::Node(init), storage];
                literal = Some(self.simple(Class::CompoundLiteral, &found.paren, &values));
            } else {
                self.at = start;
            }
        }
        let mut value = match literal {
            Some(literal) => literal,
            None => self.primary_expression()?,
        };
        loop {
            let first = Value::Node(value);
            let (class, values) = match self.kind() {
                Kind::LBracket => {
                    self.take()?;
                    let index = self.expression()?;
                    self.expect(Kind::RBracket)?;
                    (Class::ArrayRef, vec![first, Value::Node(index)])
                }
                Kind::LParen => (Class::FuncCall, vec![first, self.arguments()?]),
                Kind::Period | Kind::Arrow => {
                    let operator = Value::Text(self.take()?.text);
                    let field = self.any_name()?;
                    let values = vec![first, operator, Value::Node(field)];
                    (Class::StructRef, values)
                }
                Kind::Step => {
                    let operator = match self.take()?.text {
                        "++" => "p++",
                        _ => "p--",
                    };
                    (Class::UnaryOp, vec![Value::Text(operator), first])
                }
                _ => return Ok(value),
            };
            value = self.at_place_of(value, class, &values)?;
        }
    }

    /// The values that a function is called with.
    fn arguments(&mut self) -> Found<Value<'s>> {
        self.take()?;
        if self.accept(Kind::RParen).is_some() {
            return Ok(Value::None);
        }
        let first = self.assignment_expression()?;
        let all = self.expression_list(first)?;
        self.expect(Kind::RParen)?;
        Ok(Value::Node(all))
    }

    fn primary_expression(&mut self) -> Found<NodeId> {
        match self.kind() {
            Kind::Id => self.identifier(),
            Kind::Int | Kind::Float | Kind::Char | Kind::Bool | Kind::Nullptr => self.constant(),
            Kind::Text => self.string(),
            Kind::LParen => {
                self.take()?;
                let value = self.deeper(2, |parser| match parser.kind() {
                    Kind::LBrace => parser.compound_statement(true),
                    _ => parser.expression(),
                })?;
                self.expect(Kind::RParen)?;
                Ok(value)
            }
            Kind::Generic => self.generic_selection(),
            Kind::VaArg => self.built_in(|parser| {
                let value = parser.assignment_expression()?;
                parser.expect(Kind::Comma)?;
                Ok([value, parser.type_name()?])
            }),
            Kind::Offsetof => self.built_in(|parser| {
                let value = parser.type_name()?;
                parser.expect(Kind::Comma)?;
                Ok([value, parser.member_designator()?])
            }),
            _ => Err(Stop::NotMine),
        }
    }

    /// `offsetof` and `__builtin_va_arg`, which become calls.
    fn built_in(&mut self, read: impl FnOnce(&mut Self) -> Found<[NodeId; 2]>) -> Found<NodeId> {
        let token = self.take()?;
        self.expect(Kind::LParen)?;
        let values = self.deeper(2, read)?;
        self.expect(Kind::RParen)?;
        let place = self.place(&token);
        let name = [Value::Text(token.text)];
        let name = Value::Node(self.tree.node(Class::ID, place, &name));
        let values = self.list(values);
        let values = Value::Node(self.tree.node(Class::ExprList, place, &[values]));
        Ok(self.tree.node(Class::FuncCall, place, &[name, values]))
    }

    fn member_designator(&mut self) -> Found<NodeId> {
        let mut node = self.any_name()?;
        loop {
            let first = Value::Node(node);
            if self.accept(Kind::Period).is_some() {
                let field = Value::Node(self.any_name()?);
                let values = [first, Value::Text("."), field];
                node = self.at_place_of(node, Class::StructRef, &values)?;
            } else if self.accept(Kind::LBracket).is_some() {
                let index = Value::Node(self.expression()?);
                self.expect(Kind::RBracket)?;
                node = self.at_place_of(node, Class::ArrayRef, &[first, index])?;
            } else {
                return Ok(node);
            }
        }
    }

    fn generic_selection(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        self.expect(Kind::LParen)?;
        let value = self.assignment_expression()?;
        self.expect(Kind::Comma)?;
        let mut all = vec![self.generic_association()?];
        while self.accept(Kind::Comma).is_some() {
            all.push(self.generic_association()?);
        }
        self.expect(Kind::RParen)?;
        let values = [Value::Node(value), self.list(all)];
        Ok(self.simple(Class::GenericSelection, &token, &values))
    }

    fn generic_association(&mut self) -> Found<NodeId> {
        let token = *self.tokens.get(self.at).ok_or(Stop::NotMine)?;
        let mut node = Value::None;
        if self.accept(Kind::Default).is_none() {
            node = Value::Node(self.deeper(2, Self::type_name)?);
        }
        self.expect(Kind::Colon)?;
        let value = Value::Node(self.assignment_expression()?);
        Ok(self.simple(Class::GenericAssociation, &token, &[node, value]))
    }

    pub(super) fn identifier(&mut self) -> Found<NodeId> {
        let token = self.expect(Kind::Id)?;
        Ok(self.simple(Class::ID, &token, &[Value::Text(token.text)]))
    }

    /// A name, even if it is that of a type.
    fn any_name(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        if token.kind != Kind::Id {
            return Err(Stop::NotMine);
        }
        Ok(self.simple(Class::ID, &token, &[Value::Text(token.text)]))
    }

    pub(super) fn initializer(&mut self) -> Found<NodeId> {
        self.deeper(3, |parser| {
            let Some(brace) = parser.accept(Kind::LBrace) else {
                return parser.assignment_expression();
            };
            if parser.accept(Kind::RBrace).is_some() {
                let empty = parser.tree.empty();
                return Ok(parser.simple(Class::InitList, &brace, &[empty]));
            }
            let first = parser.initializer_item()?;
            let mut items = vec![first];
            while parser.accept(Kind::Comma).is_some() && parser.kind() != Kind::RBrace {
                items.push(parser.initializer_item()?);
            }
            parser.expect(Kind::RBrace)?;
            let items = parser.list(items);
            parser.at_place_of(first, Class::InitList, &[items])
        })
    }

    fn initializer_item(&mut self) -> Found<NodeId> {
        let mut names = Vec::new();
        loop {
            if let Some(bracket) = self.accept(Kind::LBracket) {
                let value = Value::Node(self.conditional_expression()?);
                self.expect(Kind::RBracket)?;
                names.push(self.simple(Class::ArrayDesignator, &bracket, &[value]));
            } else if self.accept(Kind::Period).is_some() {
                names.push(self.any_name()?);
            } else {
                break;
            }
        }
        if names.is_empty() {
            return self.initializer();
        }
        self.expect(Kind::Equals)?;
        let value = Value::Node(self.initializer()?);
        let names = self.list(names);
        Ok(self
            .tree
            .node(Class::NamedInitializer, None, &[names, value]))
    }
}
