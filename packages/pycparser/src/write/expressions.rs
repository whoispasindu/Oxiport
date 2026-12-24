//! Values and operators.

use super::{Node, Writer};
use crate::stop::{Found, Stop};
use crate::tree::{Class, Field};

/// `precedence_map`.
fn precedence(operator: &str) -> Found<u8> {
    Ok(match operator {
        "||" => 0,
        "&&" => 1,
        "|" => 2,
        "^" => 3,
        "&" => 4,
        "==" | "!=" => 5,
        ">" | ">=" | "<" | "<=" => 6,
        ">>" | "<<" => 7,
        "+" | "-" => 8,
        "*" | "/" | "%" => 9,
        _ => return Err(Stop::NotMine),
    })
}

fn is_simple(node: &Node<'_>) -> bool {
    matches!(
        node.class,
        Class::Constant
            | Class::ID
            | Class::ArrayRef
            | Class::StructRef
            | Class::FuncCall
            | Class::GenericSelection
    )
}

impl Writer<'_> {
    /// Writes a node if it is a value. Gives false if it is not.
    pub(super) fn expression(&mut self, node: &Node<'_>) -> Found<bool> {
        match node.class {
            Class::Constant => self.put(node, Field::Value)?,
            Class::ID => self.put(node, Field::Name)?,
            Class::ArrayRef => {
                self.operand(&self.child(node, Field::Name)?)?;
                self.text.push('[');
                self.full(&self.child(node, Field::Subscript)?)?;
                self.text.push(']');
            }
            Class::StructRef => {
                self.operand(&self.child(node, Field::Name)?)?;
                self.put(node, Field::Type)?;
                self.visit(&self.child(node, Field::Member)?)?;
            }
            Class::FuncCall => {
                self.operand(&self.child(node, Field::Name)?)?;
                self.text.push('(');
                if let Some(values) = self.optional(node, Field::Args)? {
                    self.visit(&values)?;
                }
                self.text.push(')');
            }
            Class::UnaryOp => self.unary(node)?,
            Class::BinaryOp => self.binary(node)?,
            Class::Assignment => {
                self.value(&self.child(node, Field::Lvalue)?)?;
                self.text.push(' ');
                self.put(node, Field::Op)?;
                self.text.push(' ');
                let value = self.child(node, Field::Rvalue)?;
                self.in_parens(value.class == Class::Assignment, &value)?;
            }
            Class::TernaryOp => {
                self.in_parens(true, &self.child(node, Field::Cond)?)?;
                self.text.push_str(" ? ");
                self.in_parens(true, &self.child(node, Field::Iftrue)?)?;
                self.text.push_str(" : ");
                self.in_parens(true, &self.child(node, Field::Iffalse)?)?;
            }
            Class::Cast => {
                self.text.push('(');
                self.any_type(&self.child(node, Field::ToType)?, false, true)?;
                self.text.push_str(") ");
                self.operand(&self.child(node, Field::Expr)?)?;
            }
            Class::ExprList | Class::InitList => {
                self.put_list(&self.all(node, Field::Exprs)?, Self::value)?;
            }
            Class::CompoundLiteral => {
                self.text.push('(');
                self.put_words_before(node, Field::Storage)?;
                self.visit(&self.child(node, Field::Type)?)?;
                self.text.push_str("){");
                self.visit(&self.child(node, Field::Init)?)?;
                self.text.push('}');
            }
            Class::NamedInitializer => self.named_initializer(node)?,
            Class::ArrayDesignator => {
                self.text.push('[');
                self.value(&self.child(node, Field::Expr)?)?;
                self.text.push(']');
            }
            Class::GenericSelection => {
                self.text.push_str("_Generic(");
                self.value(&self.child(node, Field::Expr)?)?;
                self.text.push_str(", ");
                self.put_list(&self.all(node, Field::Associations)?, Self::visit)?;
                self.text.push(')');
            }
            Class::GenericAssociation => {
                match self.optional(node, Field::Type)? {
                    Some(own) => self.visit(&own)?,
                    None => self.text.push_str("default"),
                }
                self.text.push_str(": ");
                self.value(&self.child(node, Field::Expr)?)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// `_visit_expr`: a value where a comma would mean something else.
    pub(super) fn value(&mut self, node: &Node<'_>) -> Found<()> {
        let (open, close) = match node.class {
            Class::InitList => ('{', '}'),
            Class::ExprList | Class::Compound => ('(', ')'),
            _ => return self.visit(node),
        };
        self.text.push(open);
        self.visit(node)?;
        self.text.push(close);
        Ok(())
    }

    /// `_visit_expr` with `allow_comma`.
    pub(super) fn full(&mut self, node: &Node<'_>) -> Found<()> {
        match node.class {
            Class::ExprList => self.visit(node),
            _ => self.value(node),
        }
    }

    fn in_parens(&mut self, is_needed: bool, node: &Node<'_>) -> Found<()> {
        if !is_needed {
            return self.value(node);
        }
        self.text.push('(');
        self.value(node)?;
        self.text.push(')');
        Ok(())
    }

    /// `_parenthesize_unless_simple`.
    fn operand(&mut self, node: &Node<'_>) -> Found<()> {
        self.in_parens(!is_simple(node), node)
    }

    fn unary(&mut self, node: &Node<'_>) -> Found<()> {
        let operator = self.optional_text(node, Field::Op)?;
        let value = self.child(node, Field::Expr)?;
        match operator.as_deref().ok_or(Stop::NotMine)? {
            "sizeof" => {
                self.text.push_str("sizeof(");
                self.full(&value)?;
                self.text.push(')');
            }
            operator @ ("p++" | "p--") => {
                self.operand(&value)?;
                self.text.push_str(operator.trim_start_matches('p'));
            }
            operator => {
                self.text.push_str(operator);
                self.operand(&value)?;
            }
        }
        Ok(())
    }

    fn binary(&mut self, node: &Node<'_>) -> Found<()> {
        let operator = self.optional_text(node, Field::Op)?.ok_or(Stop::NotMine)?;
        let left = self.child(node, Field::Left)?;
        let is_needed = self.needs_parens(&left, &operator, false)?;
        self.in_parens(is_needed, &left)?;
        for part in [" ", &operator, " "] {
            self.text.push_str(part);
        }
        let right = self.child(node, Field::Right)?;
        let is_needed = self.needs_parens(&right, &operator, true)?;
        self.in_parens(is_needed, &right)
    }

    /// Whether one side of an operator needs parentheses.
    fn needs_parens(&self, side: &Node<'_>, operator: &str, is_right: bool) -> Found<bool> {
        if is_simple(side) {
            return Ok(false);
        }
        Ok(match side.class {
            Class::UnaryOp if self.is_short => false,
            Class::BinaryOp if self.is_short => {
                let own = self.optional_text(side, Field::Op)?;
                let own = precedence(&own.ok_or(Stop::NotMine)?)?;
                own < precedence(operator)? + u8::from(is_right)
            }
            _ => true,
        })
    }

    fn named_initializer(&mut self, node: &Node<'_>) -> Found<()> {
        for name in self.all(node, Field::Name)? {
            if name.class == Class::ID {
                self.text.push('.');
            }
            self.visit(&name)?;
        }
        self.text.push_str(" = ");
        self.value(&self.child(node, Field::Expr)?)
    }
}
