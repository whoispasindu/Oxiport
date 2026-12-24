//! Types with the names they are given to.

use pyo3::prelude::*;

use super::{DEEPEST, Node, Writer, trim_end};
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field};

impl Writer<'_> {
    /// `_generate_type`. It can leave out the name, or all but the name with its pointers, arrays and parameters.
    pub(super) fn any_type(
        &mut self,
        node: &Node<'_>,
        has_name: bool,
        has_base: bool,
    ) -> Found<()> {
        let before = self.depth;
        self.type_of_any_depth(node.clone(), has_name, has_base)?;
        self.depth = before;
        Ok(())
    }

    /// The original calls a function for each pointer and array.
    fn type_of_any_depth(
        &mut self,
        mut node: Node<'_>,
        has_name: bool,
        has_base: bool,
    ) -> Found<()> {
        let mut modifiers = Vec::new();
        while self.depth < DEEPEST {
            self.depth += 1;
            let next = match node.class {
                Class::ArrayDecl | Class::PtrDecl | Class::FuncDecl => {
                    let next = self.child(&node, Field::Type)?;
                    modifiers.push(node);
                    next
                }
                Class::Typename => {
                    self.no_attributes(&node)?;
                    modifiers.clear();
                    self.child(&node, Field::Type)?
                }
                Class::TypeDecl => return self.type_decl(&node, &modifiers, has_name, has_base),
                Class::IdentifierType => {
                    self.need(&node, Field::Names)?;
                    self.put_words(&node, Field::Names)?;
                    self.text.push(' ');
                    return Ok(());
                }
                Class::Decl => return Err(Stop::NotMine),
                _ => return self.visit(&node),
            };
            node = next;
        }
        Err(Stop::NotMine)
    }

    fn type_decl(
        &mut self,
        node: &Node<'_>,
        modifiers: &[Node<'_>],
        has_name: bool,
        has_base: bool,
    ) -> Found<()> {
        let start = self.text.len();
        if has_base {
            self.put_words_before(node, Field::Quals)?;
            self.visit(&self.child(node, Field::Type)?)?;
        }
        let name = self.optional_text(node, Field::Declname)?;
        let mut name = name.filter(|_| has_name).unwrap_or_default();
        self.no_attributes(node)?;
        let mut is_after_pointer = false;
        for modifier in modifiers {
            self.no_attributes(modifier)?;
            let is_pointer = modifier.class == Class::PtrDecl;
            if is_pointer {
                name = self.pointer(modifier, name)?;
            } else {
                if is_after_pointer {
                    name = format!("({name})");
                }
                name += &self.aside(|writer| writer.array_or_function(modifier))?;
            }
            is_after_pointer = is_pointer;
        }
        if has_base && !name.is_empty() {
            trim_end(&mut self.text, start);
            if self.text.len() > start {
                self.text.push(' ');
            }
        }
        self.text.push_str(&name);
        Ok(())
    }

    fn pointer(&mut self, node: &Node<'_>, name: String) -> Found<String> {
        let mut has_words = false;
        let words = self.aside(|writer| {
            has_words = writer.put_words(node, Field::Quals)?;
            Ok(())
        })?;
        Ok(match (!has_words, name.is_empty()) {
            (true, _) => format!("*{name}"),
            (false, true) => format!("* {words}"),
            (false, false) => format!("* {words} {name}"),
        })
    }

    fn array_or_function(&mut self, node: &Node<'_>) -> Found<()> {
        if node.class == Class::FuncDecl {
            self.text.push('(');
            if let Some(all) = self.optional(node, Field::Args)? {
                self.visit(&all)?;
            }
            self.text.push(')');
            return Ok(());
        }
        self.text.push('[');
        self.put_words_before(node, Field::DimQuals)?;
        if let Some(size) = self.optional(node, Field::Dim)? {
            self.value(&size)?;
        }
        self.text.push(']');
        Ok(())
    }

    /// `_generate_type_specifier`.
    pub(super) fn type_specifier(&mut self, node: &Node<'_>) -> Found<()> {
        if node.class == Class::Typename && self.is_atomic(node)? {
            self.text.push_str("_Atomic(");
            self.visit(node)?;
            self.text.push(')');
            return Ok(());
        }
        self.any_type(node, true, true)
    }

    fn is_atomic(&self, node: &Node<'_>) -> Found<bool> {
        self.need(node, Field::Quals)?;
        for word in self.items(node, Field::Quals)? {
            if super::text_of(&word)? == "_Atomic" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Writes a `struct`, a `union` or an `enum`.
    pub(super) fn structure(&mut self, node: &Node<'_>, keyword: &str) -> Found<()> {
        self.no_attributes(node)?;
        let start = self.text.len();
        self.text.push_str(keyword);
        self.text.push(' ');
        if let Some(name) = self.optional_text(node, Field::Name)? {
            self.text.push_str(&name);
        }
        let mut field = Field::Decls;
        if node.class == Class::Enum {
            if let Some(own) = self.optional(node, Field::UnderlyingType)? {
                trim_end(&mut self.text, start);
                self.text.push_str(" : ");
                self.visit(&own)?;
            }
            field = Field::Values;
        }
        if self.get(node, field)?.is_none() {
            return Ok(());
        }
        self.text.push('\n');
        self.put_indent(0);
        self.text.push_str("{\n");
        self.indent += 2;
        match node.class {
            Class::Enum => self.enumerators(&self.child(node, field)?)?,
            _ => self.body(node, field, 0)?,
        }
        self.indent -= 2;
        self.put_indent(0);
        self.text.push('}');
        Ok(())
    }

    fn enumerators(&mut self, list: &Node<'_>) -> Found<()> {
        if list.class != Class::EnumeratorList {
            return Err(Stop::NotMine);
        }
        let mut last_comma = None;
        for member in self.all(list, Field::Enumerators)? {
            if member.class == Class::Pragma {
                self.line(&member, 0)?;
                continue;
            }
            if member.class != Class::Enumerator {
                return Err(Stop::NotMine);
            }
            self.no_attributes(&member)?;
            self.put_indent(0);
            self.put(&member, Field::Name)?;
            if let Some(value) = self.optional(&member, Field::Value)? {
                self.text.push_str(" = ");
                self.value(&value)?;
            }
            last_comma = Some(self.text.len());
            self.text.push_str(",\n");
        }
        if let Some(at) = last_comma {
            self.text.remove(at);
        }
        Ok(())
    }
}
