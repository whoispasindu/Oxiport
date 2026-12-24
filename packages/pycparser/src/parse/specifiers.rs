//! What stands before the names in a declaration.

use super::{Parser, Specifiers};
use crate::kind::Kind;
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field, NodeId, PlaceId, Value};

/// Specifiers, and the place of the first one.
type Placed = (Option<Specifiers>, Option<PlaceId>);

impl<'s> Parser<'_, 's> {
    pub(super) fn no_specifiers(&mut self) -> Specifiers {
        Specifiers {
            qualifiers: self.tree.list(Vec::new()),
            storage: self.tree.list(Vec::new()),
            functions: self.tree.list(Vec::new()),
            alignment: self.tree.list(Vec::new()),
            types: Vec::new(),
        }
    }

    pub(super) fn declaration_specifiers(&mut self) -> Found<(Specifiers, Option<PlaceId>)> {
        let (found, place) = self.specifiers(true)?;
        Ok((found.ok_or(Stop::NotMine)?, place))
    }

    pub(super) fn specifier_qualifier_list(&mut self) -> Found<Specifiers> {
        let found = self.specifiers(false)?.0.ok_or(Stop::NotMine)?;
        if found.types.is_empty() && self.tree.items(found.alignment)?.is_empty() {
            return Err(Stop::NotMine);
        }
        Ok(found)
    }

    fn specifiers(&mut self, is_declaration: bool) -> Found<Placed> {
        let mut found: Option<Specifiers> = None;
        let mut first = None;
        loop {
            let kind = self.kind();
            let has_type = found.as_ref().is_some_and(|found| !found.types.is_empty());
            if kind == Kind::End || kind == Kind::TypeId && has_type {
                break;
            }
            if first.is_none() {
                let token = self.tokens.get(self.at).ok_or(Stop::NotMine)?;
                first = self.place(token);
            }
            let is_word = kind.is_qualifier()
                || is_declaration && (kind.is_storage() || kind == Kind::Function);
            let is_atomic = kind == Kind::Atomic && self.kind_after(1) == Kind::LParen;
            let node = if is_atomic {
                Some(self.atomic_specifier()?)
            } else if is_word {
                None
            } else if let Some(node) = self.type_or_alignment(kind)? {
                Some(node)
            } else {
                break;
            };
            let all = match &mut found {
                Some(all) => all,
                None => found.insert(self.no_specifiers()),
            };
            if let Some(node) = node {
                match kind {
                    Kind::Alignas => {
                        let alignment = self.tree.items_mut(all.alignment)?;
                        alignment.push(Value::Node(node));
                    }
                    _ => all.types.push(node),
                }
                continue;
            }
            let list = match kind {
                Kind::Function => all.functions,
                Kind::Qualifier | Kind::Atomic => all.qualifiers,
                _ => all.storage,
            };
            let word = Value::Text(self.take()?.text);
            self.tree.items_mut(list)?.push(word);
        }
        Ok((found, first))
    }

    fn type_or_alignment(&mut self, kind: Kind) -> Found<Option<NodeId>> {
        Ok(Some(match kind {
            Kind::Alignas => self.alignment_specifier()?,
            Kind::Typeof => self.typeof_specifier()?,
            Kind::BitInt => {
                let token = self.take()?;
                self.expect(Kind::LParen)?;
                let width = self.conditional_expression()?;
                self.expect(Kind::RParen)?;
                let place = self.place(&token);
                let values = [Value::Node(width), Value::None];
                self.tree.node(Class::BitIntType, place, &values)
            }
            Kind::Simple | Kind::TypeId => {
                let token = self.take()?;
                let place = self.place(&token);
                let names = self.tree.list(vec![Value::Text(token.text)]);
                self.tree
                    .node(Class::IdentifierType, place, &[Value::List(names)])
            }
            Kind::Struct => self.deeper(6, Self::struct_specifier)?,
            Kind::Enum => self.enum_specifier()?,
            _ => return Ok(None),
        }))
    }

    pub(super) fn qualifier_list(&mut self) -> Found<Vec<Value<'s>>> {
        let mut found = Vec::new();
        while self.kind().is_qualifier() {
            found.push(Value::Text(self.take()?.text));
        }
        Ok(found)
    }

    fn alignment_specifier(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        self.expect(Kind::LParen)?;
        let node = if self.kind().starts_declaration() {
            self.deeper(4, Self::type_name)?
        } else {
            self.conditional_expression()?
        };
        self.expect(Kind::RParen)?;
        let place = self.place(&token);
        Ok(self.tree.node(Class::Alignas, place, &[Value::Node(node)]))
    }

    fn atomic_specifier(&mut self) -> Found<NodeId> {
        self.expect(Kind::Atomic)?;
        self.expect(Kind::LParen)?;
        let node = self.deeper(4, Self::type_name)?;
        self.expect(Kind::RParen)?;
        let qualifiers = self.tree.list_of(node, Field::Quals)?;
        let qualifiers = self.tree.items_mut(qualifiers)?;
        qualifiers.push(Value::Text("_Atomic"));
        Ok(node)
    }

    fn typeof_specifier(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        self.expect(Kind::LParen)?;
        let node = if self.kind().starts_declaration() {
            self.deeper(4, Self::type_name)?
        } else {
            self.expression()?
        };
        self.expect(Kind::RParen)?;
        let place = self.place(&token);
        let values = [Value::Text(token.text), Value::Node(node)];
        Ok(self.tree.node(Class::TypeOf, place, &values))
    }

    fn struct_specifier(&mut self) -> Found<NodeId> {
        let class = match self.take()?.text {
            "struct" => Class::Struct,
            _ => Class::Union,
        };
        let attributes = self.tree.empty();
        let mut name = Value::None;
        let mut token = None;
        if self.kind().is_name() {
            let found = self.take()?;
            name = Value::Text(found.text);
            token = Some(found);
        }
        let brace = self.accept(Kind::LBrace);
        let token = token.or(brace).ok_or(Stop::NotMine)?;
        let mut members = Value::None;
        if brace.is_some() {
            let mut found = Vec::new();
            while !matches!(self.kind(), Kind::RBrace | Kind::End) {
                self.struct_declaration(&mut found)?;
            }
            self.expect(Kind::RBrace)?;
            members = Value::List(self.tree.list(found));
        }
        let place = self.place(&token);
        Ok(self.tree.node(class, place, &[name, members, attributes]))
    }

    fn enum_specifier(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        let attributes = self.tree.empty();
        let mut name = Value::None;
        if self.kind().is_name() {
            name = Value::Text(self.take()?.text);
        }
        let mut underlying = Value::None;
        if self.kind() == Kind::Colon && self.kind_after(1).starts_declaration() {
            underlying = Value::Node(self.enum_type()?);
        }
        let mut members = Value::None;
        if name == Value::None || self.kind() == Kind::LBrace {
            self.expect(Kind::LBrace)?;
            members = Value::Node(self.enumerators()?);
            self.expect(Kind::RBrace)?;
        }
        let place = self.place(&token);
        let values = [name, members, underlying, attributes];
        Ok(self.tree.node(Class::Enum, place, &values))
    }

    fn enum_type(&mut self) -> Found<NodeId> {
        let colon = self.expect(Kind::Colon)?;
        if !self.is_c23 {
            return Err(Stop::NotMine);
        }
        let mut specifiers = self.deeper(3, Self::specifier_qualifier_list)?;
        let place = match specifiers.types.first() {
            Some(first) => self.place_of(*first)?,
            None => self.place(&colon),
        };
        self.build_type_name(&mut specifiers, None, place)
    }

    fn enumerators(&mut self) -> Found<NodeId> {
        let mut members = Vec::new();
        self.pragmas(&mut members)?;
        let first = self.enumerator()?;
        members.push(Value::Node(first));
        loop {
            self.pragmas(&mut members)?;
            if self.accept(Kind::Comma).is_none() {
                break;
            }
            self.pragmas(&mut members)?;
            if self.kind() == Kind::RBrace {
                break;
            }
            members.push(Value::Node(self.enumerator()?));
        }
        let place = self.place_of(first)?;
        let members = Value::List(self.tree.list(members));
        Ok(self.tree.node(Class::EnumeratorList, place, &[members]))
    }

    fn enumerator(&mut self) -> Found<NodeId> {
        let token = self.expect(Kind::Id)?;
        let attributes = self.tree.empty();
        let mut value = Value::None;
        if self.accept(Kind::Equals).is_some() {
            value = Value::Node(self.conditional_expression()?);
        }
        let place = self.place(&token);
        let values = [Value::Text(token.text), value, attributes];
        let node = self.tree.node(Class::Enumerator, place, &values);
        self.declare(token.text, false)?;
        Ok(node)
    }

    /// Adds a name to the scope.
    pub(super) fn declare(&mut self, name: &'s str, is_type: bool) -> Found<()> {
        match self.scopes.add(name, is_type) {
            true => Ok(()),
            false => Err(Stop::NotMine),
        }
    }
}
