//! Validate all tokens before calling a form, keeping only text and graphics operations.

use crate::content::tokens::{self, ArrayItem, NumberKind};
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::text::matrix::Num;
use std::collections::HashSet;

#[derive(Debug)]
pub enum Value<'a> {
    Number(f64),
    Name(&'a str),
    Bytes(Vec<u8>),
    Array(Vec<Value<'a>>),
    Other,
}

pub struct Limits {
    pub budget: usize,
    pub array: usize,
    pub dictionary: usize,
}

pub struct Operation<'a> {
    pub op: &'a [u8],
    pub args: Vec<Value<'a>>,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    limits: Limits,
    watch: Watch,
}

impl<'a> Reader<'a> {
    fn skip(&mut self) -> Option<u8> {
        self.pos = tokens::skip_pdf_ws(self.data, self.pos);
        self.data.get(self.pos).copied()
    }

    fn charge(&mut self) -> Found<()> {
        self.watch.step()?;
        self.limits.budget = self.limits.budget.checked_sub(1).ok_or(NotMine)?;
        if self.limits.budget == 0 {
            return Err(NotMine);
        }
        Ok(())
    }

    fn array(&mut self, depth: usize) -> Found<Value<'a>> {
        self.pos += 1;
        let mut items = Vec::new();
        while self.skip().ok_or(NotMine)? != b']' {
            self.charge()?;
            if items.len().saturating_add(1) >= self.limits.array {
                return Err(NotMine);
            }
            items.push(self.value(depth + 1)?);
        }
        self.pos += 1;
        Ok(Value::Array(items))
    }

    fn dictionary(&mut self, depth: usize) -> Found<Value<'a>> {
        self.pos += 2;
        let mut names = HashSet::new();
        while self.skip().ok_or(NotMine)? != b'>' {
            self.charge()?;
            self.charge()?;
            let (name, end) = tokens::scan_simple_name(self.data, self.pos).ok_or(NotMine)?;
            if !names.insert(name) || names.len() >= self.limits.dictionary {
                return Err(NotMine);
            }
            self.pos = end;
            self.skip().ok_or(NotMine)?;
            self.value(depth + 1)?;
        }
        if !self
            .data
            .get(self.pos..)
            .is_some_and(|d| d.starts_with(b">>"))
        {
            return Err(NotMine);
        }
        self.pos += 2;
        if self.skip() == Some(b's')
            && self
                .data
                .get(self.pos..)
                .is_some_and(|d| d.starts_with(b"stream"))
        {
            return Err(NotMine);
        }
        Ok(Value::Other)
    }

    fn value(&mut self, depth: usize) -> Found<Value<'a>> {
        let rest = self.data.get(self.pos..).ok_or(NotMine)?;
        if rest.starts_with(b"[") || rest.starts_with(b"<<") {
            if depth >= 8 {
                return Err(NotMine);
            }
            return if rest.starts_with(b"[") {
                self.array(depth)
            } else {
                self.dictionary(depth)
            };
        }
        if depth > 0 {
            for token in [b"true".as_slice(), b"false", b"null"] {
                if rest.starts_with(token) {
                    self.pos += token.len();
                    return Ok(Value::Other);
                }
            }
        }
        let (item, end) = tokens::scan_array_item(self.data, self.pos, true).ok_or(NotMine)?;
        self.pos = end;
        Ok(match item {
            ArrayItem::Name(name) => Value::Name(name),
            ArrayItem::RawString(data) => Value::Bytes(data),
            ArrayItem::Number(NumberKind::Float(v)) => Value::Number(v),
            ArrayItem::Number(NumberKind::IntSmall(v)) => {
                Value::Number(Num::Int(v).as_exact_f64()?)
            }
            ArrayItem::Number(NumberKind::IntBig(_)) => return Err(NotMine),
        })
    }

    fn operations(&mut self) -> Found<Vec<Operation<'a>>> {
        let mut ops = Vec::new();
        let mut args = Vec::new();
        while self.skip().is_some() {
            self.charge()?;
            if let Some((op, end)) = tokens::scan_operator(self.data, self.pos) {
                self.pos = end;
                if op == b"Do" && !matches!(args.as_slice(), [] | [Value::Name(_)]) {
                    return Err(NotMine);
                }
                if matches!(
                    op,
                    b"BT"
                        | b"ET"
                        | b"q"
                        | b"Q"
                        | b"cm"
                        | b"Tz"
                        | b"Tc"
                        | b"Tw"
                        | b"TL"
                        | b"Tf"
                        | b"Td"
                        | b"TD"
                        | b"Tm"
                        | b"T*"
                        | b"Tj"
                        | b"TJ"
                        | b"'"
                        | b"\""
                        | b"Do"
                ) {
                    ops.push(Operation {
                        op,
                        args: std::mem::take(&mut args),
                    });
                } else {
                    args.clear();
                }
            } else {
                args.push(self.value(0)?);
            }
        }
        Ok(ops)
    }
}

pub fn read(data: &[u8], limits: Limits) -> Found<Vec<Operation<'_>>> {
    Reader {
        data,
        pos: 0,
        limits,
        watch: Watch::default(),
    }
    .operations()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(data: &[u8], budget: usize) -> Found<Vec<Operation<'_>>> {
        read(
            data,
            Limits {
                budget,
                array: 5,
                dictionary: 5,
            },
        )
    }
    #[test]
    fn skips_marked_content_and_trailing_operands() {
        let result = parse(
            b"/P <</A [true false null <</B 0>>]>> BDC true (x) Tj [<41> -2] TJ 1",
            40,
        );
        assert!(matches!(
            result.as_deref(),
            Ok([Operation { op: b"Tj", .. }, Operation { op: b"TJ", .. }])
        ));
    }
    #[test]
    fn checks_limits_and_bad_tokens_before_forms() {
        for data in [
            b"/X Do /Bad#20 gs".as_slice(),
            b"/X Do BI",
            b"%x",
            b"(abc",
            b"<</A 1/A 2>>",
            b"[1 2 3 4 5]",
            b"[[[[[[[[[]]]]]]]]]",
        ] {
            assert!(parse(data, 100).is_err());
        }
        assert!(parse(b"[<</A 0>>] TJ", 5).is_err());
        assert!(parse(b"[<</A 0>>] TJ", 6).is_ok());
    }
}
