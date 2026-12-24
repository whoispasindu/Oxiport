//! Declarations, and several of them that share one type.

use pyo3::prelude::*;

use super::{DEEPEST, Node, Writer, text_of};
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field};

impl Writer<'_> {
    /// Writes a node that is neither a statement nor a value.
    pub(super) fn declaration(&mut self, node: &Node<'_>) -> Found<()> {
        match node.class {
            Class::Decl => self.variable(node, true)?,
            Class::Typedef => {
                self.no_attributes(node)?;
                self.put_words_before(node, Field::Storage)?;
                self.any_type(&self.child(node, Field::Type)?, true, true)?;
            }
            Class::Typename => {
                self.no_attributes(node)?;
                self.any_type(&self.child(node, Field::Type)?, true, true)?;
            }
            Class::DeclList => self.variables(&self.all(node, Field::Decls)?)?,
            Class::IdentifierType => {
                self.need(node, Field::Names)?;
                self.put_words(node, Field::Names)?;
            }
            Class::InferredType => {}
            Class::TypeOf => {
                self.put(node, Field::Op)?;
                self.text.push('(');
                self.value(&self.child(node, Field::Expr)?)?;
                self.text.push(')');
            }
            Class::BitIntType => {
                let sign = self.optional_text(node, Field::Signedness)?;
                if let Some(sign) = sign.filter(|sign| !sign.is_empty()) {
                    self.text.push_str(&sign);
                    self.text.push(' ');
                }
                self.text.push_str("_BitInt(");
                self.value(&self.child(node, Field::Width)?)?;
                self.text.push(')');
            }
            Class::Alignas => {
                self.text.push_str("_Alignas(");
                self.value(&self.child(node, Field::Alignment)?)?;
                self.text.push(')');
            }
            Class::Struct => self.structure(node, "struct")?,
            Class::Union => self.structure(node, "union")?,
            Class::Enum => self.structure(node, "enum")?,
            Class::ParamList => self.put_list(&self.all(node, Field::Params)?, Self::visit)?,
            Class::EllipsisParam => self.text.push_str("..."),
            Class::FuncDecl => self.any_type(node, true, true)?,
            Class::ArrayDecl | Class::TypeDecl | Class::PtrDecl => {
                self.any_type(node, false, true)?;
            }
            _ => return Err(Stop::NotMine),
        }
        Ok(())
    }

    /// `visit_Decl`. Later names in a list do not repeat the type.
    fn variable(&mut self, node: &Node<'_>, has_type: bool) -> Found<()> {
        if has_type {
            self.with_specifiers(node)?;
        } else {
            self.any_type(&self.child(node, Field::Type)?, true, false)?;
        }
        if let Some(size) = self.optional(node, Field::Bitsize)? {
            self.text.push_str(" : ");
            self.value(&size)?;
        }
        if let Some(value) = self.optional(node, Field::Init)? {
            self.text.push_str(" = ");
            self.value(&value)?;
        }
        Ok(())
    }

    /// `_generate_decl`.
    fn with_specifiers(&mut self, node: &Node<'_>) -> Found<()> {
        self.no_attributes(node)?;
        self.put_words_before(node, Field::Funcspec)?;
        self.put_words_before(node, Field::Storage)?;
        for alignment in self.nodes(node, Field::Align)? {
            self.visit(&alignment)?;
            self.text.push(' ');
        }
        let own = self.child(node, Field::Type)?;
        if own.class.is_declarator() {
            return self.any_type(&own, true, true);
        }
        self.put_words_before(node, Field::Quals)?;
        self.type_specifier(&own)
    }

    /// `visit_DeclList`.
    fn variables(&mut self, nodes: &[Node<'_>]) -> Found<()> {
        let (first, others) = nodes.split_first().ok_or(Stop::NotMine)?;
        self.visit(first)?;
        for node in others {
            match node.class {
                Class::Pragma => {
                    self.text.push('\n');
                    self.put_indent(0);
                    self.visit(node)?;
                }
                Class::Decl => {
                    self.text.push_str(", ");
                    self.variable(node, false)?;
                }
                _ => return Err(Stop::NotMine),
            }
        }
        if nodes.last().is_some_and(|last| last.class == Class::Pragma) {
            self.text.push('\n');
            self.put_indent(0);
        }
        Ok(())
    }

    /// `_visit_decl_group`: several names with one `struct` or the like.
    pub(super) fn group(&mut self, nodes: &[Node<'_>]) -> Found<()> {
        let (first, others) = nodes.split_first().ok_or(Stop::NotMine)?;
        if first.class != Class::Typedef {
            return self.variables(nodes);
        }
        self.visit(first)?;
        for node in others {
            self.text.push_str(", ");
            self.any_type(&self.child(node, Field::Type)?, true, false)?;
        }
        Ok(())
    }

    /// How many of the first nodes form a group.
    pub(super) fn group_length(&self, nodes: &[Node<'_>]) -> Found<usize> {
        let Some((first, others)) = nodes.split_first() else {
            return Ok(0);
        };
        let Some(own) = self.defined_type(first)? else {
            return Ok(1);
        };
        let mut length = 1;
        for node in others {
            let is_same = self.has_same_specifiers(first, node)?
                && self
                    .defined_type(node)?
                    .is_some_and(|other| other.object.is(&own.object));
            if !is_same {
                break;
            }
            length += 1;
        }
        Ok(length)
    }

    /// `_defined_type`: the `struct`, `union` or `enum` with members that a declaration has.
    fn defined_type<'py>(&self, node: &Node<'py>) -> Found<Option<Node<'py>>> {
        if !matches!(node.class, Class::Decl | Class::Typedef) {
            return Ok(None);
        }
        let mut own = self.child(node, Field::Type)?;
        let mut levels = 0;
        while own.class.is_declarator() {
            levels += 1;
            if levels > DEEPEST {
                return Err(Stop::NotMine);
            }
            own = self.child(&own, Field::Type)?;
        }
        let field = match own.class {
            Class::Struct | Class::Union => Field::Decls,
            Class::Enum => Field::Values,
            _ => return Ok(None),
        };
        let is_empty = self.get(&own, field)?.is_none();
        Ok((!is_empty).then_some(own))
    }

    fn has_same_specifiers(&self, left: &Node<'_>, right: &Node<'_>) -> Found<bool> {
        if left.class != right.class {
            return Ok(false);
        }
        let fields: &[Field] = match left.class {
            Class::Decl => &[Field::Quals, Field::Align, Field::Storage, Field::Funcspec],
            _ => &[Field::Quals, Field::Storage],
        };
        for field in fields {
            if !self.is_same_list(left, right, *field)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether an attribute of two nodes has equal lists. Two nodes in them are only equal if they are the same.
    fn is_same_list(&self, left: &Node<'_>, right: &Node<'_>, field: Field) -> Found<bool> {
        if self.get(left, field)?.is_none() != self.get(right, field)?.is_none() {
            return Ok(false);
        }
        let (left, right) = (self.items(left, field)?, self.items(right, field)?);
        if left.len() != right.len() {
            return Ok(false);
        }
        for (one, other) in left.iter().zip(&right) {
            let is_same = one.is(other)
                || match field {
                    Field::Align => {
                        self.known(one.clone())?;
                        self.known(other.clone())?;
                        false
                    }
                    _ => text_of(one)? == text_of(other)?,
                };
            if !is_same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
