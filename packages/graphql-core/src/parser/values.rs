//! Values, arguments, directives and type references.

use super::{Absent, Field, Found, Kind, Many, NotMine, Parser};
use Field::{Flag, Text};

impl Parser<'_> {
    pub(super) fn value(&mut self, constant: bool) -> Found<Field> {
        let start = self.pos;
        let (kind, fields) = match self.kind() {
            "[" => {
                return self.nested(|p| {
                    let values = p.group("[", "]", true, |p| p.value(constant))?;
                    Ok(p.node(Kind::ListValue, start, vec![values]))
                });
            }
            "{" => {
                return self.nested(|p| {
                    let fields =
                        p.group("{", "}", true, |p| p.pair(Kind::ObjectField, constant))?;
                    Ok(p.node(Kind::ObjectValue, start, vec![fields]))
                });
            }
            "$" if !constant => return self.variable(),
            "Int" => (Kind::IntValue, vec![Text(start)]),
            "Float" => (Kind::FloatValue, vec![Text(start)]),
            "String" | "BlockString" => (
                Kind::StringValue,
                vec![Text(start), Flag(self.at("BlockString"))],
            ),
            "Name" => match self.word()? {
                "true" => (Kind::BooleanValue, vec![Flag(true)]),
                "false" => (Kind::BooleanValue, vec![Flag(false)]),
                "null" => (Kind::NullValue, vec![]),
                _ => (Kind::EnumValue, vec![Text(start)]),
            },
            _ => return Err(NotMine),
        };
        self.advance()?;
        Ok(self.node(kind, start, fields))
    }

    fn pair(&mut self, kind: Kind, constant: bool) -> Found<Field> {
        let start = self.pos;
        let name = self.name()?;
        self.require(":")?;
        let value = self.value(constant)?;
        Ok(self.node(kind, start, vec![name, value]))
    }

    pub(super) fn arguments(&mut self, kind: Kind, constant: bool) -> Found<Field> {
        self.optional("(", ")", |p| p.pair(kind, constant))
    }

    pub(super) fn directives(&mut self, constant: bool) -> Found<Field> {
        let mut items = Vec::new();
        while self.at("@") {
            let start = self.pos;
            self.advance()?;
            let name = self.name()?;
            let args = self.arguments(Kind::Argument, constant)?;
            items.push(
                self.node(Kind::Directive, start, vec![name, args])
                    .index()?,
            );
        }
        Ok(if items.is_empty() {
            Absent
        } else {
            Many(items)
        })
    }

    pub(super) fn variable(&mut self) -> Found<Field> {
        let start = self.pos;
        self.require("$")?;
        let name = self.name()?;
        Ok(self.node(Kind::Variable, start, vec![name]))
    }

    pub(super) fn default_value(&mut self) -> Found<Field> {
        if self.eat("=")? {
            self.value(true)
        } else {
            Ok(Absent)
        }
    }

    pub(super) fn named_type(&mut self) -> Found<Field> {
        let start = self.pos;
        let name = self.name()?;
        Ok(self.node(Kind::NamedType, start, vec![name]))
    }

    pub(super) fn type_ref(&mut self) -> Found<Field> {
        let start = self.pos;
        let ty = if self.eat("[")? {
            let inner = self.nested(Self::type_ref)?;
            self.require("]")?;
            self.node(Kind::ListType, start, vec![inner])
        } else {
            self.named_type()?
        };
        Ok(if self.eat("!")? {
            self.node(Kind::NonNullType, start, vec![ty])
        } else {
            ty
        })
    }
}
