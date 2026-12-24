//! Statements, functions and whole files.

use super::{Node, Writer};
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field};

/// What ends the line after a node.
fn ending(class: Class) -> &'static str {
    match class {
        Class::Decl
        | Class::Assignment
        | Class::Cast
        | Class::UnaryOp
        | Class::BinaryOp
        | Class::TernaryOp
        | Class::FuncCall
        | Class::ArrayRef
        | Class::StructRef
        | Class::Constant
        | Class::ID
        | Class::Typedef
        | Class::ExprList
        | Class::CompoundLiteral
        | Class::GenericSelection
        | Class::StaticAssert => ";\n",
        Class::Compound | Class::If => "",
        _ => "\n",
    }
}

impl Writer<'_> {
    /// Writes a node if it is a statement. Gives false if it is not.
    pub(super) fn statement(&mut self, node: &Node<'_>) -> Found<bool> {
        match node.class {
            Class::FileAST => self.file(node)?,
            Class::FuncDef => self.function(node)?,
            Class::Compound => {
                self.put_indent(0);
                self.text.push_str("{\n");
                self.indent += 2;
                self.body(node, Field::BlockItems, 0)?;
                self.indent -= 2;
                self.put_indent(0);
                self.text.push_str("}\n");
            }
            Class::Pragma => self.pragma(node)?,
            Class::EmptyStatement => self.text.push(';'),
            Class::Break => self.text.push_str("break;"),
            Class::Continue => self.text.push_str("continue;"),
            Class::Goto => {
                self.text.push_str("goto ");
                self.put(node, Field::Name)?;
                self.text.push(';');
            }
            Class::Return => {
                self.text.push_str("return");
                self.part(node, Field::Expr, " ")?;
                self.text.push(';');
            }
            Class::If => {
                self.text.push_str("if (");
                self.part(node, Field::Cond, "")?;
                self.text.push_str(")\n");
                self.line(&self.child(node, Field::Iftrue)?, 2)?;
                if let Some(other) = self.optional(node, Field::Iffalse)? {
                    self.put_indent(0);
                    self.text.push_str("else\n");
                    self.line(&other, 2)?;
                }
            }
            Class::For => {
                self.text.push_str("for (");
                self.part(node, Field::Init, "")?;
                self.text.push(';');
                self.part(node, Field::Cond, " ")?;
                self.text.push(';');
                self.part(node, Field::Next, " ")?;
                self.text.push_str(")\n");
                self.line(&self.child(node, Field::Stmt)?, 2)?;
            }
            Class::While => {
                self.text.push_str("while (");
                self.part(node, Field::Cond, "")?;
                self.text.push_str(")\n");
                self.line(&self.child(node, Field::Stmt)?, 2)?;
            }
            Class::DoWhile => {
                self.text.push_str("do\n");
                self.line(&self.child(node, Field::Stmt)?, 2)?;
                self.put_indent(0);
                self.text.push_str("while (");
                self.part(node, Field::Cond, "")?;
                self.text.push_str(");");
            }
            Class::Switch => {
                self.text.push_str("switch (");
                self.full(&self.child(node, Field::Cond)?)?;
                self.text.push_str(")\n");
                self.line(&self.child(node, Field::Stmt)?, 2)?;
            }
            Class::Case => {
                self.no_attributes(node)?;
                self.text.push_str("case ");
                self.value(&self.child(node, Field::Expr)?)?;
                self.text.push_str(":\n");
                self.body(node, Field::Stmts, 2)?;
            }
            Class::Default => {
                self.no_attributes(node)?;
                self.text.push_str("default:\n");
                self.body(node, Field::Stmts, 2)?;
            }
            Class::Label => {
                self.no_attributes(node)?;
                self.put(node, Field::Name)?;
                self.text.push_str(":\n");
                self.line(&self.child(node, Field::Stmt)?, 0)?;
            }
            Class::StaticAssert => {
                self.text.push_str("_Static_assert(");
                self.value(&self.child(node, Field::Cond)?)?;
                if let Some(message) = self.optional(node, Field::Message)? {
                    self.text.push_str(", ");
                    self.visit(&message)?;
                }
                self.text.push(')');
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Writes a value that does not have to be there.
    fn part(&mut self, node: &Node<'_>, field: Field, before: &str) -> Found<()> {
        if let Some(value) = self.optional(node, field)? {
            self.text.push_str(before);
            self.full(&value)?;
        }
        Ok(())
    }

    fn file(&mut self, node: &Node<'_>) -> Found<()> {
        let nodes = self.all(node, Field::Ext)?;
        if self.depth == 1 {
            self.depth_of_functions = 2;
        }
        let mut rest = nodes.as_slice();
        while let Some(first) = rest.first() {
            let (group, others) = rest.split_at(self.group_length(rest)?);
            if group.len() > 1 {
                self.group(group)?;
            } else {
                self.visit(first)?;
            }
            self.text.push_str(match first.class {
                Class::FuncDef => "",
                Class::Pragma => "\n",
                _ => ";\n",
            });
            rest = others;
        }
        Ok(())
    }

    /// Sets the level back to 0, which changes what the original writes around a function in an odd place.
    fn function(&mut self, node: &Node<'_>) -> Found<()> {
        if self.depth > self.depth_of_functions {
            return Err(Stop::NotMine);
        }
        self.visit(&self.child(node, Field::Decl)?)?;
        self.text.push('\n');
        self.indent = 0;
        let body = self.child(node, Field::Body)?;
        let body = self.aside(|writer| writer.visit(&body))?;
        for parameter in self.nodes(node, Field::ParamDecls)? {
            self.line(&parameter, 0)?;
        }
        self.text.push_str(&body);
        self.text.push('\n');
        Ok(())
    }

    fn pragma(&mut self, node: &Node<'_>) -> Found<()> {
        let own = self.get(node, Field::String)?;
        if let Ok(text) = self.known(own) {
            if text.class != Class::Constant {
                return Err(Stop::NotMine);
            }
            self.text.push_str("_Pragma(");
            self.visit(&text)?;
            self.text.push(')');
            return Ok(());
        }
        self.text.push_str("#pragma");
        let text = self.optional_text(node, Field::String)?;
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.text.push(' ');
            self.text.push_str(&text);
        }
        Ok(())
    }

    /// `_generate_body`: all statements or members of a list, each on its own line.
    pub(super) fn body(&mut self, node: &Node<'_>, field: Field, extra: i64) -> Found<()> {
        let nodes = self.nodes(node, field)?;
        let mut rest = nodes.as_slice();
        while let Some(first) = rest.first() {
            let (group, others) = rest.split_at(self.group_length(rest)?);
            if group.len() > 1 {
                self.put_indent(extra);
                self.group(group)?;
                self.text.push_str(";\n");
            } else {
                self.line(first, extra)?;
            }
            rest = others;
        }
        Ok(())
    }

    /// `_generate_stmt`: a node on a line of its own.
    pub(super) fn line(&mut self, node: &Node<'_>, extra: i64) -> Found<()> {
        if node.class != Class::Compound {
            self.put_indent(extra);
        }
        self.visit(node)?;
        self.text.push_str(ending(node.class));
        Ok(())
    }
}
