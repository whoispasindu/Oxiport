//! Names with their pointers, arrays and parameters, and the same without a name.

use super::{Declared, Parser, Specifiers};
use crate::kind::Kind;
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field, NodeId, PlaceId, Value};

impl<'s> Parser<'_, 's> {
    pub(super) fn starts_declarator(&mut self, is_id_only: bool) -> bool {
        match self.kind() {
            Kind::Times | Kind::LParen | Kind::Id => true,
            Kind::TypeId => !is_id_only,
            _ => false,
        }
    }

    /// The kind of the name in a declarator, and whether there is a parenthesis before it.
    pub(super) fn declarator_name(&mut self) -> Found<(Option<Kind>, bool)> {
        let start = self.at;
        let found = self.scan_declarator_name();
        self.at = start;
        found
    }

    fn scan_declarator_name(&mut self) -> Found<(Option<Kind>, bool)> {
        while self.accept(Kind::Times).is_some() {
            self.qualifier_list()?;
        }
        let kind = self.kind();
        if kind.is_name() {
            self.at += 1;
            return Ok((Some(kind), false));
        }
        if kind != Kind::LParen {
            return Ok((None, false));
        }
        self.at += 1;
        let (name, _) = self.deeper(1, Self::scan_declarator_name)?;
        let mut open = 1;
        while open > 0 {
            match self.kind() {
                Kind::End => return Ok((None, true)),
                Kind::LParen => open += 1,
                Kind::RParen => open -= 1,
                _ => {}
            }
            self.at += 1;
        }
        Ok((name, true))
    }

    pub(super) fn declarator(&mut self) -> Found<NodeId> {
        let kind = self.declarator_name()?.0.ok_or(Stop::NotMine)?;
        self.declarator_of(kind, true)
    }

    /// The declarator of a parameter, and whether it has a name.
    pub(super) fn parameter_declarator(&mut self) -> Found<(Option<NodeId>, bool)> {
        match self.declarator_name()? {
            (None, _) | (Some(Kind::TypeId), true) => Ok((self.abstract_declarator()?, false)),
            (Some(kind), _) => {
                let node = self.declarator_of(kind, kind == Kind::Id)?;
                Ok((Some(node), true))
            }
        }
    }

    /// A declarator with a name of this kind.
    pub(super) fn declarator_of(&mut self, kind: Kind, allows_paren: bool) -> Found<NodeId> {
        self.deeper(2, |parser| {
            let pointer = parser.pointer()?;
            let direct = parser.direct_declarator(kind, allows_paren)?;
            match pointer {
                Some(pointer) => parser.modify(direct, pointer),
                None => Ok(direct),
            }
        })
    }

    fn direct_declarator(&mut self, kind: Kind, allows_paren: bool) -> Found<NodeId> {
        let node = if allows_paren && self.accept(Kind::LParen).is_some() {
            let node = self.declarator_of(kind, true)?;
            self.expect(Kind::RParen)?;
            node
        } else {
            let token = self.expect(kind)?;
            let place = self.place(&token);
            self.type_decl(Value::Text(token.text), place)
        };
        self.declarator_suffixes(node)
    }

    /// The innermost part of a declarator, which gets its type later.
    pub(super) fn type_decl(&mut self, name: Value<'s>, place: Option<PlaceId>) -> NodeId {
        let attributes = self.tree.empty();
        let values = [name, Value::None, Value::None, Value::None, attributes];
        self.tree.node(Class::TypeDecl, place, &values)
    }

    fn no_name(&mut self) -> NodeId {
        self.type_decl(Value::None, None)
    }

    fn declarator_suffixes(&mut self, mut node: NodeId) -> Found<NodeId> {
        loop {
            let suffix = match self.kind() {
                Kind::LBracket => {
                    let place = self.place_of(node)?;
                    self.array(Value::None, Some(place))?
                }
                Kind::LParen => self.parameters(node)?,
                _ => return Ok(node),
            };
            node = self.modify(node, suffix)?;
        }
    }

    /// `_type_modify_decl`: puts a pointer, an array or parameters before the innermost part.
    fn modify(&mut self, node: NodeId, modifier: NodeId) -> Found<NodeId> {
        let mut last = modifier;
        while let Value::Node(next) = self.tree.get(last, Field::Type)? {
            self.watch.step()?;
            last = next;
        }
        if self.tree.class(node)? == Class::TypeDecl {
            self.tree.set(last, Field::Type, Value::Node(node))?;
            return Ok(modifier);
        }
        let mut tail = node;
        let inner = loop {
            let next = self.tree.child(tail, Field::Type)?;
            if self.tree.class(next)? == Class::TypeDecl {
                break next;
            }
            self.watch.step()?;
            tail = next;
        };
        self.tree.set(last, Field::Type, Value::Node(inner))?;
        self.tree.set(tail, Field::Type, Value::Node(modifier))?;
        Ok(node)
    }

    /// The part of an array between brackets. Without a place it gets that of the bracket.
    fn array(&mut self, base: Value<'s>, place: Option<Option<PlaceId>>) -> Found<NodeId> {
        let bracket = self.expect(Kind::LBracket)?;
        let place = match place.flatten() {
            Some(place) => Some(place),
            None => self.place(&bracket),
        };
        let mut words = Vec::new();
        let mut has_static = self.accept(Kind::Static).is_some();
        if has_static {
            words.push(Value::Text("static"));
        }
        words.append(&mut self.qualifier_list()?);
        if !has_static && !words.is_empty() && self.accept(Kind::Static).is_some() {
            words.push(Value::Text("static"));
            has_static = true;
        }
        let size = self.array_size(has_static)?;
        self.expect(Kind::RBracket)?;
        let words = Value::List(self.tree.list(words));
        let attributes = self.tree.empty();
        let values = [base, size, words, attributes];
        Ok(self.tree.node(Class::ArrayDecl, place, &values))
    }

    fn array_size(&mut self, is_needed: bool) -> Found<Value<'s>> {
        if is_needed {
            return Ok(Value::Node(self.assignment_expression()?));
        }
        if let Some(star) = self.accept(Kind::Times) {
            let place = self.place(&star);
            let values = [Value::Text(star.text)];
            return Ok(Value::Node(self.tree.node(Class::ID, place, &values)));
        }
        if self.kind().starts_expression() {
            return Ok(Value::Node(self.assignment_expression()?));
        }
        Ok(Value::None)
    }

    /// The part of a function between parentheses.
    fn parameters(&mut self, base: NodeId) -> Found<NodeId> {
        self.expect(Kind::LParen)?;
        let mut found = Value::None;
        if self.accept(Kind::RParen).is_none() {
            let kind = self.kind();
            let list = if kind.starts_declaration() || kind == Kind::Ellipsis {
                self.deeper(6, Self::parameter_list)?
            } else {
                self.identifier_list()?
            };
            found = Value::Node(list);
            self.expect(Kind::RParen)?;
        }
        let place = self.place_of(base)?;
        let attributes = self.tree.empty();
        let values = [found, Value::None, attributes];
        Ok(self.tree.node(Class::FuncDecl, place, &values))
    }

    fn pointer(&mut self) -> Found<Option<NodeId>> {
        let mut found = None;
        while let Some(star) = self.accept(Kind::Times) {
            let words = self.qualifier_list()?;
            let words = Value::List(self.tree.list(words));
            let place = self.place(&star);
            let values = [words, found.into(), self.tree.empty()];
            found = Some(self.tree.node(Class::PtrDecl, place, &values));
        }
        Ok(found)
    }

    fn identifier_list(&mut self) -> Found<NodeId> {
        let first = self.identifier()?;
        let mut names = vec![first];
        while self.accept(Kind::Comma).is_some() {
            names.push(self.identifier()?);
        }
        let place = self.place_of(first)?;
        let names = self.list(names);
        Ok(self.tree.node(Class::ParamList, place, &[names]))
    }

    fn parameter_list(&mut self) -> Found<NodeId> {
        if let Some(dots) = self.accept(Kind::Ellipsis) {
            if !self.is_c23 {
                return Err(Stop::NotMine);
            }
            let place = self.place(&dots);
            let dots = self.tree.node(Class::EllipsisParam, place, &[]);
            let list = self.list([dots]);
            return Ok(self.tree.node(Class::ParamList, place, &[list]));
        }
        let first = self.parameter()?;
        let mut found = vec![first];
        while self.accept(Kind::Comma).is_some() {
            if let Some(dots) = self.accept(Kind::Ellipsis) {
                let place = self.place(&dots);
                found.push(self.tree.node(Class::EllipsisParam, place, &[]));
                break;
            }
            found.push(self.parameter()?);
        }
        let place = self.place_of(first)?;
        let found = self.list(found);
        Ok(self.tree.node(Class::ParamList, place, &[found]))
    }

    fn parameter(&mut self) -> Found<NodeId> {
        let (mut specifiers, place) = self.declaration_specifiers()?;
        if self.is_inferred(&specifiers)? || self.is_typedef(&specifiers)? {
            return Err(Stop::NotMine);
        }
        if specifiers.types.is_empty() {
            specifiers.types.push(self.implicit_int(place));
        }
        let (node, is_named) = if self.starts_declarator(false) {
            self.parameter_declarator()?
        } else {
            (self.abstract_declarator()?, false)
        };
        let is_named = is_named || {
            match (specifiers.types.len(), specifiers.types.last()) {
                (2.., Some(last)) => {
                    let name = self.tree.only_name(*last)?;
                    name.is_some_and(|name| self.scopes.is_type(name))
                }
                _ => false,
            }
        };
        if !is_named {
            return self.build_type_name(&mut specifiers, node, place);
        }
        let declared = Declared {
            node,
            ..Declared::default()
        };
        self.build_declaration(&mut specifiers, declared, false, true)
    }

    pub(super) fn type_name(&mut self) -> Found<NodeId> {
        let mut specifiers = self.specifier_qualifier_list()?;
        let node = self.abstract_declarator()?;
        let place = match node.or(specifiers.types.first().copied()) {
            Some(node) => self.place_of(node)?,
            None => None,
        };
        self.build_type_name(&mut specifiers, node, place)
    }

    /// Pointers, arrays and parameters without a name.
    fn abstract_declarator(&mut self) -> Found<Option<NodeId>> {
        let pointer = self.pointer()?;
        let is_direct = matches!(self.kind(), Kind::LParen | Kind::LBracket);
        let direct = match is_direct {
            true => Some(self.deeper(2, Self::direct_abstract_declarator)?),
            false => None,
        };
        let Some(pointer) = pointer else {
            return Ok(direct);
        };
        let direct = match direct {
            Some(direct) => direct,
            None => self.no_name(),
        };
        Ok(Some(self.modify(direct, pointer)?))
    }

    fn direct_abstract_declarator(&mut self) -> Found<NodeId> {
        let node = if let Some(paren) = self.accept(Kind::LParen) {
            let kind = self.kind();
            if kind.starts_declaration() || matches!(kind, Kind::RParen | Kind::Ellipsis) {
                let mut found = Value::None;
                if kind != Kind::RParen {
                    found = Value::Node(self.deeper(6, Self::parameter_list)?);
                }
                self.expect(Kind::RParen)?;
                let base = Value::Node(self.no_name());
                let place = self.place(&paren);
                let values = [found, base, self.tree.empty()];
                self.tree.node(Class::FuncDecl, place, &values)
            } else {
                let node = self.abstract_declarator()?.ok_or(Stop::NotMine)?;
                self.expect(Kind::RParen)?;
                node
            }
        } else {
            let base = Value::Node(self.no_name());
            self.array(base, None)?
        };
        self.declarator_suffixes(node)
    }

    /// `_build_type_name`.
    pub(super) fn build_type_name(
        &mut self,
        specifiers: &mut Specifiers,
        node: Option<NodeId>,
        place: Option<PlaceId>,
    ) -> Found<NodeId> {
        let words = self.tree.same_items(specifiers.qualifiers)?;
        let node = match node {
            Some(node) => node,
            None => self.no_name(),
        };
        let attributes = self.tree.empty();
        let values = [
            Value::None,
            Value::List(words),
            Value::None,
            Value::Node(node),
            attributes,
        ];
        let made = self.tree.node(Class::Typename, place, &values);
        self.fix_type(made, &specifiers.types)?;
        Ok(made)
    }
}
