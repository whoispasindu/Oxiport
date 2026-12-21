//! Parsing a JSON5 document into an intermediate tree without holding the GIL.

use pyo3::prelude::*;

use crate::cursor::{Cursor, Stop};
use crate::depth;
use crate::number::{self, Number};
use crate::space;
use crate::strings::{self, Str};

/// A parsed JSON5 value, borrowing slices from the input text where possible.
#[derive(Debug)]
pub enum Node<'a> {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A decimal, hexadecimal, or floating-point constant literal.
    Number(Number<'a>),
    /// A quoted string literal.
    Str(Str<'a>),
    /// An array of values.
    Array(Vec<Node<'a>>),
    /// An object of key-value pairs in source order.
    Object(Vec<(Str<'a>, Node<'a>)>),
}

/// Options that affect syntax while reading a document.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Rules {
    /// Reject raw `\r` and `\n` inside string literals.
    pub strict: bool,
    /// Require only whitespace and comments after the value.
    pub consume_trailing: bool,
}

/// Parse one JSON5 document from `cur`.
pub fn document<'a>(cur: &mut Cursor<'a>, rules: &Rules) -> Result<Node<'a>, Stop> {
    space::skip_space(cur)?;
    let root = value(cur, rules, depth::used())?;
    if rules.consume_trailing {
        space::skip_space(cur)?;
        if cur.peek().is_some() {
            return cur.fail();
        }
    }
    Ok(root)
}

fn value<'a>(cur: &mut Cursor<'a>, rules: &Rules, depth: usize) -> Result<Node<'a>, Stop> {
    if depth > depth::LIMIT {
        return Err(Stop::TooDeep);
    }
    match cur.peek() {
        Some('n') => word(cur, "null", Node::Null),
        Some('t') => word(cur, "true", Node::Bool(true)),
        Some('f') => word(cur, "false", Node::Bool(false)),
        Some('{') => object(cur, rules, depth),
        Some('[') => array(cur, rules, depth),
        Some('\'' | '"') => Ok(Node::Str(strings::string(cur, rules.strict)?)),
        Some('0'..='9' | '-' | '+' | '.' | 'I' | 'N') => Ok(Node::Number(number::number(cur)?)),
        _ => cur.fail(),
    }
}

fn word<'a>(cur: &mut Cursor<'a>, literal: &str, node: Node<'a>) -> Result<Node<'a>, Stop> {
    if cur.eat_word(literal) {
        Ok(node)
    } else {
        cur.fail()
    }
}

fn array<'a>(cur: &mut Cursor<'a>, rules: &Rules, depth: usize) -> Result<Node<'a>, Stop> {
    cur.next();
    space::skip_space(cur)?;
    let mut items = Vec::new();
    if cur.peek() == Some(']') {
        cur.next();
        return Ok(Node::Array(items));
    }
    loop {
        items.push(value(cur, rules, depth + 1)?);
        space::skip_space(cur)?;
        match cur.peek() {
            Some(']') => {
                cur.next();
                return Ok(Node::Array(items));
            }
            Some(',') => {
                cur.next();
                space::skip_space(cur)?;
                if cur.peek() == Some(']') {
                    cur.next();
                    return Ok(Node::Array(items));
                }
            }
            _ => return cur.fail(),
        }
    }
}

fn object<'a>(cur: &mut Cursor<'a>, rules: &Rules, depth: usize) -> Result<Node<'a>, Stop> {
    cur.next();
    space::skip_space(cur)?;
    let mut entries = Vec::new();
    if cur.peek() == Some('}') {
        cur.next();
        return Ok(Node::Object(entries));
    }
    loop {
        entries.push(member(cur, rules, depth + 1)?);
        space::skip_space(cur)?;
        match cur.peek() {
            Some('}') => {
                cur.next();
                return Ok(Node::Object(entries));
            }
            Some(',') => {
                cur.next();
                space::skip_space(cur)?;
                if cur.peek() == Some('}') {
                    cur.next();
                    return Ok(Node::Object(entries));
                }
            }
            _ => return cur.fail(),
        }
    }
}

fn member<'a>(
    cur: &mut Cursor<'a>,
    rules: &Rules,
    depth: usize,
) -> Result<(Str<'a>, Node<'a>), Stop> {
    let key = match cur.peek() {
        Some('\'' | '"') => strings::string(cur, rules.strict)?,
        _ => strings::identifier(cur)?,
    };
    space::skip_space(cur)?;
    if !cur.eat(':') {
        return Err(Stop::Syntax);
    }
    space::skip_space(cur)?;
    let val = value(cur, rules, depth)?;
    Ok((key, val))
}
