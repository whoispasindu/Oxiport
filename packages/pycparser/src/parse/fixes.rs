//! What the original changes in the tree after reading: types, `_Atomic` and `case`.

use super::Parser;
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field, ListId, NodeId, Value};

impl<'s> Parser<'_, 's> {
    /// `_fix_decl_name_type`: gives a declaration its name and its type.
    pub(super) fn fix_type(&mut self, node: NodeId, types: &[NodeId]) -> Found<()> {
        let inner = self.tree.child(node, Field::Type)?;
        let inner = self.tree.innermost(inner)?;
        let name = self.tree.get(inner, Field::Declname)?;
        self.tree.set(node, Field::Name, name)?;
        let words = self.tree.list_of(node, Field::Quals)?;
        let words = self.tree.same_items(words)?;
        self.tree.set(inner, Field::Quals, Value::List(words))?;

        let mut names = Vec::new();
        for id in types {
            match self.tree.class(*id)? {
                Class::IdentifierType => {
                    let own = self.tree.list_of(*id, Field::Names)?;
                    names.extend_from_slice(self.tree.items(own)?);
                }
                Class::BitIntType => {
                    let made = self.bit_int(*id, types)?;
                    return self.tree.set(inner, Field::Type, Value::Node(made));
                }
                _ if types.len() > 1 => return Err(Stop::NotMine),
                _ => {
                    self.tree.set(inner, Field::Type, Value::Node(*id))?;
                    return self.fix_atomic(node);
                }
            }
        }
        let made = match types.first() {
            Some(first) => {
                let place = self.place_of(*first)?;
                let names = Value::List(self.tree.list(names));
                self.tree.node(Class::IdentifierType, place, &[names])
            }
            None => {
                let base = self.tree.child(node, Field::Type)?;
                if self.tree.class(base)? != Class::FuncDecl {
                    return Err(Stop::NotMine);
                }
                let place = self.place_of(node)?;
                self.implicit_int(place)
            }
        };
        self.tree.set(inner, Field::Type, Value::Node(made))
    }

    /// `_BitInt` with the `signed` or `unsigned` next to it.
    fn bit_int(&mut self, id: NodeId, types: &[NodeId]) -> Found<NodeId> {
        let mut sign = Value::None;
        for other in types.iter().filter(|other| **other != id) {
            sign = match (sign, self.tree.only_name(*other)?) {
                (Value::None, Some(name @ ("signed" | "unsigned"))) => Value::Text(name),
                _ => return Err(Stop::NotMine),
            };
        }
        let width = self.tree.get(id, Field::Width)?;
        let place = self.place_of(id)?;
        Ok(self.tree.node(Class::BitIntType, place, &[width, sign]))
    }

    /// `fix_atomic_specifiers`.
    fn fix_atomic(&mut self, node: NodeId) -> Found<()> {
        while self.fix_atomic_once(node)? {}
        let mut inner = node;
        while self.tree.class(inner)? != Class::TypeDecl {
            match self.type_of(inner)? {
                Some(next) => inner = next,
                None => return Ok(()),
            }
        }
        let words = self.tree.list_of(inner, Field::Quals)?;
        let words = self.tree.same_items(words)?;
        self.tree.set(node, Field::Quals, Value::List(words))?;
        if self.tree.get(inner, Field::Declname)? == Value::None {
            let name = self.tree.get(node, Field::Name)?;
            self.tree.set(inner, Field::Declname, name)?;
        }
        Ok(())
    }

    /// The type that a node has, if it is one that can have a type.
    fn type_of(&self, id: NodeId) -> Found<Option<NodeId>> {
        match self.tree.class(id)?.fields().contains(&Field::Type) {
            true => Ok(Some(self.tree.child(id, Field::Type)?)),
            false => Ok(None),
        }
    }

    fn is_atomic(&self, id: NodeId) -> Found<bool> {
        if self.tree.class(id)? != Class::Typename {
            return Ok(false);
        }
        let words = self.tree.list_of(id, Field::Quals)?;
        Ok(self.tree.items(words)?.contains(&Value::Text("_Atomic")))
    }

    /// Replaces the first `_Atomic(type)` by the type. Gives false if there is none.
    fn fix_atomic_once(&mut self, node: NodeId) -> Found<bool> {
        let mut before = None;
        let mut parent = node;
        let mut found = self.tree.child(node, Field::Type)?;
        while !self.is_atomic(found)? {
            let Some(next) = self.type_of(found)? else {
                return Ok(false);
            };
            before = Some(parent);
            parent = found;
            found = next;
        }
        let before = before.ok_or(Stop::NotMine)?;
        let own = self.tree.child(found, Field::Type)?;
        let is_wrong = matches!(self.tree.class(own)?, Class::ArrayDecl | Class::FuncDecl);
        if is_wrong || self.tree.class(parent)? != Class::TypeDecl {
            return Err(Stop::NotMine);
        }
        let made = self.tree.copy(own)?;
        if self.place_of(made)?.is_none() {
            let place = self.place_of(parent)?;
            self.tree.set_place(made, place)?;
        }
        let words = self.tree.list_of(parent, Field::Quals)?;
        let mut words = self.tree.items(words)?.clone();
        let more = self.tree.list_of(made, Field::Quals)?;
        words.extend_from_slice(self.tree.items(more)?);
        if !words.contains(&Value::Text("_Atomic")) {
            words.push(Value::Text("_Atomic"));
        }
        let words = Value::List(self.tree.list(words));
        self.tree.set(made, Field::Quals, words)?;
        self.tree.set(before, Field::Type, Value::Node(made))?;
        Ok(true)
    }

    fn is_case(&self, value: Value<'s>) -> Found<Option<NodeId>> {
        let Value::Node(id) = value else {
            return Ok(None);
        };
        let is_case = matches!(self.tree.class(id)?, Class::Case | Class::Default);
        Ok(is_case.then_some(id))
    }

    /// `fix_switch_cases`: puts the statements after a `case` into it.
    pub(super) fn fix_switch(&mut self, node: NodeId) -> Found<()> {
        let body = self.tree.child(node, Field::Stmt)?;
        if self.tree.class(body)? != Class::Compound {
            return Ok(());
        }
        let items = match self.tree.get(body, Field::BlockItems)? {
            Value::List(items) => self.tree.items(items)?.clone(),
            _ => Vec::new(),
        };
        let mut sorted = Vec::new();
        let mut last: Option<ListId> = None;
        for item in items {
            if let Some(mut case) = self.is_case(item)? {
                sorted.push(item);
                loop {
                    let own = self.tree.list_of(case, Field::Stmts)?;
                    last = Some(own);
                    let first = self.tree.items(own)?.first().copied();
                    let Some(next) = self.is_case(first.ok_or(Stop::NotMine)?)? else {
                        break;
                    };
                    self.tree.items_mut(own)?.pop();
                    sorted.push(Value::Node(next));
                    case = next;
                }
            } else if let Some(own) = last {
                self.tree.items_mut(own)?.push(item);
            } else {
                sorted.push(item);
            }
        }
        let place = self.place_of(body)?;
        let sorted = Value::List(self.tree.list(sorted));
        let made = self.tree.node(Class::Compound, place, &[sorted]);
        self.tree.set(node, Field::Stmt, Value::Node(made))
    }
}
