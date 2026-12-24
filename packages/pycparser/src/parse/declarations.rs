//! Declarations of all kinds, and functions with a body.

use super::{Declared, Parser, Specifiers};
use crate::kind::Kind;
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field, NodeId, Value};

impl<'s> Parser<'_, 's> {
    /// Reads what stands outside of functions, and adds it to `found`.
    pub(super) fn external_declaration(&mut self, found: &mut Vec<Value<'s>>) -> Found<()> {
        let kind = self.kind();
        if kind.is_pragma() {
            found.push(Value::Node(self.pragma()?));
            return Ok(());
        }
        if self.accept(Kind::Semi).is_some() {
            return Ok(());
        }
        if kind == Kind::StaticAssert {
            found.push(Value::Node(self.static_assert()?));
            return Ok(());
        }
        if !kind.starts_declaration() {
            let node = self.declarator_of(Kind::Id, true)?;
            if self.kind() != Kind::LBrace {
                return Err(Stop::NotMine);
            }
            let mut specifiers = self.no_specifiers();
            let place = self.place_of(node)?;
            specifiers.types.push(self.implicit_int(place));
            found.push(Value::Node(self.function(specifiers, node)?));
            return Ok(());
        }
        let (mut specifiers, place) = self.declaration_specifiers()?;
        if self.is_inferred(&specifiers)? || self.declarator_name()?.0 != Some(Kind::Id) {
            self.declaration_body(specifiers, found)?;
            return self.declaration_end(found);
        }
        let node = self.declarator_of(Kind::Id, true)?;
        let kind = self.kind();
        if kind == Kind::LBrace || kind.starts_declaration() {
            if specifiers.types.is_empty() {
                specifiers.types.push(self.implicit_int(place));
            }
            found.push(Value::Node(self.function(specifiers, node)?));
            return Ok(());
        }
        let first = self.with_initializer(node)?;
        let all = self.more_declarators(first, false)?;
        self.build_declarations(&mut specifiers, &all, true, found)?;
        self.declaration_end(found)
    }

    fn function(&mut self, mut specifiers: Specifiers, node: NodeId) -> Found<NodeId> {
        self.scopes.push();
        self.declare_parameters(node)?;
        let mut declarations = Value::None;
        if self.kind().starts_declaration() {
            let mut found = Vec::new();
            while self.kind().starts_declaration() {
                self.declaration(&mut found)?;
                self.pragmas(&mut found)?;
            }
            declarations = Value::List(self.tree.list(found));
        }
        if self.kind() != Kind::LBrace {
            return Err(Stop::NotMine);
        }
        let body = self.compound_statement(false)?;
        self.scopes.pop();
        if self.is_typedef(&specifiers)? {
            return Err(Stop::NotMine);
        }
        let place = self.place_of(node)?;
        let declared = Declared {
            node: Some(node),
            ..Declared::default()
        };
        let declared = self.build_declaration(&mut specifiers, declared, true, true)?;
        let values = [Value::Node(declared), declarations, Value::Node(body)];
        Ok(self.tree.node(Class::FuncDef, place, &values))
    }

    fn declare_parameters(&mut self, node: NodeId) -> Found<()> {
        if self.tree.class(node)? != Class::FuncDecl {
            return Ok(());
        }
        let Value::Node(list) = self.tree.get(node, Field::Args)? else {
            return Ok(());
        };
        for parameter in self
            .tree
            .items(self.tree.list_of(list, Field::Params)?)?
            .clone()
        {
            let Value::Node(parameter) = parameter else {
                return Err(Stop::NotMine);
            };
            if self.tree.class(parameter)? == Class::EllipsisParam {
                continue;
            }
            if let Value::Text(name) = self.tree.get(parameter, Field::Name)? {
                self.declare(name, false)?;
            }
        }
        Ok(())
    }

    /// Reads a declaration with its semicolon.
    pub(super) fn declaration(&mut self, found: &mut Vec<Value<'s>>) -> Found<()> {
        if self.kind() == Kind::StaticAssert {
            found.push(Value::Node(self.static_assert()?));
            return Ok(());
        }
        let (specifiers, _) = self.declaration_specifiers()?;
        self.declaration_body(specifiers, found)?;
        self.declaration_end(found)
    }

    fn declaration_end(&mut self, found: &mut Vec<Value<'s>>) -> Found<()> {
        self.pragmas(found)?;
        self.expect(Kind::Semi)?;
        Ok(())
    }

    fn declaration_body(
        &mut self,
        mut specifiers: Specifiers,
        found: &mut Vec<Value<'s>>,
    ) -> Found<()> {
        if self.is_inferred(&specifiers)? {
            let node = self.inferred_declaration(&mut specifiers)?;
            found.push(Value::Node(node));
            return Ok(());
        }
        let is_id_only = specifiers.types.is_empty();
        if self.starts_declarator(is_id_only) {
            let node = self.first_declarator(is_id_only)?;
            let first = self.with_initializer(node)?;
            let all = self.more_declarators(first, is_id_only)?;
            return self.build_declarations(&mut specifiers, &all, true, found);
        }
        let has_members = |class| matches!(class, Class::Struct | Class::Union | Class::Enum);
        if let [only] = specifiers.types[..]
            && has_members(self.tree.class(only)?)
        {
            let node = self.new_declaration(&specifiers, only, Declared::default(), false)?;
            found.push(Value::Node(node));
            return Ok(());
        }
        self.build_declarations(&mut specifiers, &[Declared::default()], true, found)
    }

    /// `auto name = value;` as C23 understands it.
    fn inferred_declaration(&mut self, specifiers: &mut Specifiers) -> Found<NodeId> {
        let node = self.declarator_of(Kind::Id, true)?;
        if self.tree.class(node)? != Class::TypeDecl {
            return Err(Stop::NotMine);
        }
        self.expect(Kind::Equals)?;
        let init = self.assignment_expression()?;
        let place = self.place_of(node)?;
        let inferred = self.tree.node(Class::InferredType, place, &[]);
        specifiers.types.push(inferred);
        let declared = Declared {
            node: Some(node),
            init: Some(init),
            bitsize: None,
        };
        self.build_declaration(specifiers, declared, true, true)
    }

    fn first_declarator(&mut self, is_id_only: bool) -> Found<NodeId> {
        match is_id_only {
            true => self.declarator_of(Kind::Id, true),
            false => self.declarator(),
        }
    }

    fn with_initializer(&mut self, node: NodeId) -> Found<Declared> {
        let mut init = None;
        if self.accept(Kind::Equals).is_some() {
            init = Some(self.initializer()?);
        }
        Ok(Declared {
            node: Some(node),
            init,
            bitsize: None,
        })
    }

    fn more_declarators(&mut self, first: Declared, is_id_only: bool) -> Found<Vec<Declared>> {
        let mut found = vec![first];
        while self.accept(Kind::Comma).is_some() {
            let node = self.first_declarator(is_id_only)?;
            found.push(self.with_initializer(node)?);
        }
        Ok(found)
    }

    /// Reads a member of a `struct`.
    pub(super) fn struct_declaration(&mut self, found: &mut Vec<Value<'s>>) -> Found<()> {
        let kind = self.kind();
        if kind == Kind::StaticAssert {
            found.push(Value::Node(self.static_assert()?));
            return Ok(());
        }
        if self.accept(Kind::Semi).is_some() {
            return Ok(());
        }
        if kind.is_pragma() {
            found.push(Value::Node(self.pragma()?));
            return Ok(());
        }
        let mut specifiers = self.specifier_qualifier_list()?;
        let mut all = Vec::new();
        if self.starts_declarator(false) || self.kind() == Kind::Colon {
            all.push(self.struct_declarator()?);
            while self.accept(Kind::Comma).is_some() {
                all.push(self.struct_declarator()?);
            }
        } else {
            let node = match specifiers.types[..] {
                [only] => Some(only),
                _ => None,
            };
            all.push(Declared {
                node,
                ..Declared::default()
            });
        }
        self.build_declarations(&mut specifiers, &all, false, found)?;
        self.declaration_end(found)
    }

    fn struct_declarator(&mut self) -> Found<Declared> {
        let node = match self.kind() {
            Kind::Colon => self.type_decl(Value::None, None),
            _ => self.declarator()?,
        };
        let mut bitsize = None;
        if self.accept(Kind::Colon).is_some() {
            bitsize = Some(self.conditional_expression()?);
        }
        Ok(Declared {
            node: Some(node),
            init: None,
            bitsize,
        })
    }

    fn has_storage(&self, specifiers: &Specifiers, word: &str) -> Found<bool> {
        let storage = self.tree.items(specifiers.storage)?;
        Ok(storage.contains(&Value::Text(word)))
    }

    pub(super) fn is_typedef(&self, specifiers: &Specifiers) -> Found<bool> {
        self.has_storage(specifiers, "typedef")
    }

    /// Whether the type of a variable follows from its value.
    pub(super) fn is_inferred(&self, specifiers: &Specifiers) -> Found<bool> {
        Ok(self.is_c23 && specifiers.types.is_empty() && self.has_storage(specifiers, "auto")?)
    }

    /// `_build_declarations`.
    fn build_declarations(
        &mut self,
        specifiers: &mut Specifiers,
        all: &[Declared],
        is_in_scope: bool,
        found: &mut Vec<Value<'s>>,
    ) -> Found<()> {
        for (at, declared) in all.iter().enumerate() {
            let node = self.build_declaration(specifiers, *declared, is_in_scope, at == 0)?;
            found.push(Value::Node(node));
        }
        Ok(())
    }

    pub(super) fn build_declaration(
        &mut self,
        specifiers: &mut Specifiers,
        declared: Declared,
        is_in_scope: bool,
        is_first: bool,
    ) -> Found<NodeId> {
        let node = if is_first && declared.bitsize.is_none() {
            self.with_name(specifiers, declared.node)?
        } else {
            declared.node.ok_or(Stop::NotMine)?
        };
        let is_typedef = self.is_typedef(specifiers)?;
        let made = self.new_declaration(specifiers, node, declared, is_typedef)?;
        if self.tree.class(node)?.is_declarator() {
            self.fix_type(made, &specifiers.types)?;
        }
        if is_in_scope {
            let Value::Text(name) = self.tree.get(made, Field::Name)? else {
                return Err(Stop::NotMine);
            };
            self.declare(name, is_typedef)?;
        }
        Ok(made)
    }

    /// Names the first declarator if its name was taken for a type.
    fn with_name(&mut self, specifiers: &mut Specifiers, node: Option<NodeId>) -> Found<NodeId> {
        let Some(node) = node else {
            if specifiers.types.len() < 2 {
                return Err(Stop::NotMine);
            }
            let last = specifiers.types.pop().ok_or(Stop::NotMine)?;
            let name = self.tree.only_name(last)?.ok_or(Stop::NotMine)?;
            if !self.scopes.is_type(name) {
                return Err(Stop::NotMine);
            }
            let place = self.place_of(last)?;
            let node = self.type_decl(Value::Text(name), place);
            let alignment = Value::List(specifiers.alignment);
            self.tree.set(node, Field::Align, alignment)?;
            return Ok(node);
        };
        if self.tree.class(node)?.is_declarator() {
            let inner = self.tree.innermost(node)?;
            if self.tree.get(inner, Field::Declname)? == Value::None {
                let last = specifiers.types.pop().ok_or(Stop::NotMine)?;
                let names = self.tree.list_of(last, Field::Names)?;
                let name = self.tree.items(names)?.first().copied();
                let name = name.ok_or(Stop::NotMine)?;
                self.tree.set(inner, Field::Declname, name)?;
            }
        }
        Ok(node)
    }

    fn new_declaration(
        &mut self,
        specifiers: &Specifiers,
        node: NodeId,
        declared: Declared,
        is_typedef: bool,
    ) -> Found<NodeId> {
        let place = self.place_of(node)?;
        let words = Value::List(specifiers.qualifiers);
        let storage = Value::List(specifiers.storage);
        let attributes = self.tree.empty();
        if is_typedef {
            let values = [Value::None, words, storage, Value::Node(node), attributes];
            return Ok(self.tree.node(Class::Typedef, place, &values));
        }
        let values = [
            Value::None,
            words,
            Value::List(specifiers.alignment),
            storage,
            Value::List(specifiers.functions),
            Value::Node(node),
            declared.init.into(),
            declared.bitsize.into(),
            attributes,
        ];
        Ok(self.tree.node(Class::Decl, place, &values))
    }
}
