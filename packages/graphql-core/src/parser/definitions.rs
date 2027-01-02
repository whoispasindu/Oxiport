//! Type system definitions and extensions share the same member grammar.

use super::{Absent, Field, Found, Kind, NotMine, Parser};

impl Parser<'_> {
    pub(super) fn definition(&mut self) -> Found<Field> {
        let start = self.pos;
        let desc = self.description()?;
        if self.at("{")
            || matches!(
                self.word().ok(),
                Some("query" | "mutation" | "subscription" | "fragment")
            )
        {
            return self.executable(start, desc);
        }
        let extend = self.keyword("extend")?;
        if extend && !desc.absent() {
            return Err(NotMine);
        }
        if self.keyword("schema")? {
            return self.schema(start, desc, extend);
        }
        if self.keyword("directive")? {
            return self.directive_def(start, desc, extend);
        }
        self.type_definition(start, desc, extend)
    }

    fn type_definition(&mut self, start: usize, desc: Field, extend: bool) -> Found<Field> {
        let kind = type_kind(self.word()?, extend)?;
        self.advance()?;
        let name = self.name()?;
        let object = matches!(
            kind,
            Kind::ObjectTypeDefinition
                | Kind::InterfaceTypeDefinition
                | Kind::ObjectTypeExtension
                | Kind::InterfaceTypeExtension
        );
        let interfaces = if object && self.keyword("implements")? {
            self.separated("&", Self::named_type)?
        } else {
            Absent
        };
        let directives = self.directives(true)?;
        let mut fields = vec![name];
        if !extend {
            fields.push(desc);
        }
        fields.push(directives);
        if object {
            fields.push(interfaces);
        }
        if let Some(members) = self.members(kind)? {
            fields.push(members);
        }
        if extend && fields.iter().skip(1).all(Field::absent) {
            return Err(NotMine);
        }
        Ok(self.node(kind, start, fields))
    }

    fn members(&mut self, kind: Kind) -> Found<Option<Field>> {
        use Kind::*;
        Ok(Some(match kind {
            ScalarTypeExtension | ScalarTypeDefinition => return Ok(None),
            UnionTypeExtension | UnionTypeDefinition => {
                if self.eat("=")? {
                    self.separated("|", Self::named_type)?
                } else {
                    Absent
                }
            }
            EnumTypeDefinition | EnumTypeExtension => self.optional("{", "}", Self::enum_value)?,
            InputObjectTypeExtension | InputObjectTypeDefinition => {
                self.optional("{", "}", Self::input)?
            }
            _ => self.optional("{", "}", Self::field_def)?,
        }))
    }

    fn schema(&mut self, start: usize, desc: Field, extend: bool) -> Found<Field> {
        let dirs = self.directives(true)?;
        let ops = self.optional("{", "}", |p| {
            let start = p.pos;
            let op = p.operation()?;
            p.require(":")?;
            let ty = p.named_type()?;
            Ok(p.node(Kind::OperationTypeDefinition, start, vec![op, ty]))
        })?;
        if ops.absent() && (!extend || dirs.absent()) {
            return Err(NotMine);
        }
        Ok(if extend {
            self.node(Kind::SchemaExtension, start, vec![dirs, ops])
        } else {
            self.node(Kind::SchemaDefinition, start, vec![desc, dirs, ops])
        })
    }

    fn enum_value(&mut self) -> Found<Field> {
        let start = self.pos;
        let desc = self.description()?;
        if matches!(self.word()?, "true" | "false" | "null") {
            return Err(NotMine);
        }
        let name = self.name()?;
        let dirs = self.directives(true)?;
        Ok(self.node(Kind::EnumValueDefinition, start, vec![name, desc, dirs]))
    }

    fn field_def(&mut self) -> Found<Field> {
        let start = self.pos;
        let desc = self.description()?;
        let name = self.name()?;
        let args = self.optional("(", ")", Self::input)?;
        self.require(":")?;
        let ty = self.type_ref()?;
        let dirs = self.directives(true)?;
        Ok(self.node(
            Kind::FieldDefinition,
            start,
            vec![name, ty, desc, args, dirs],
        ))
    }

    fn input(&mut self) -> Found<Field> {
        let start = self.pos;
        let desc = self.description()?;
        let name = self.name()?;
        self.require(":")?;
        let ty = self.type_ref()?;
        let default = self.default_value()?;
        let dirs = self.directives(true)?;
        Ok(self.node(
            Kind::InputValueDefinition,
            start,
            vec![name, ty, desc, default, dirs],
        ))
    }

    fn directive_def(&mut self, start: usize, desc: Field, extend: bool) -> Found<Field> {
        self.require("@")?;
        let name = self.name()?;
        if extend {
            let dirs = self.directives(true)?;
            if dirs.absent() {
                return Err(NotMine);
            }
            return Ok(self.node(Kind::DirectiveExtension, start, vec![name, dirs]));
        }
        let args = self.optional("(", ")", Self::input)?;
        let dirs = self.directives(true)?;
        let repeat = Field::Flag(self.keyword("repeatable")?);
        if !self.keyword("on")? {
            return Err(NotMine);
        }
        let locations = self.separated("|", Self::location)?;
        Ok(self.node(
            Kind::DirectiveDefinition,
            start,
            vec![name, locations, desc, args, dirs, repeat],
        ))
    }

    fn location(&mut self) -> Found<Field> {
        match self.word()? {
            "QUERY"
            | "MUTATION"
            | "SUBSCRIPTION"
            | "FIELD"
            | "FRAGMENT_DEFINITION"
            | "FRAGMENT_SPREAD"
            | "INLINE_FRAGMENT"
            | "VARIABLE_DEFINITION"
            | "FRAGMENT_VARIABLE_DEFINITION"
            | "SCHEMA"
            | "SCALAR"
            | "OBJECT"
            | "FIELD_DEFINITION"
            | "ARGUMENT_DEFINITION"
            | "INTERFACE"
            | "UNION"
            | "ENUM"
            | "ENUM_VALUE"
            | "INPUT_OBJECT"
            | "INPUT_FIELD_DEFINITION"
            | "DIRECTIVE_DEFINITION" => self.name(),
            _ => Err(NotMine),
        }
    }
}

fn type_kind(word: &str, extend: bool) -> Found<Kind> {
    use Kind::*;
    Ok(match (word, extend) {
        ("type", false) => ObjectTypeDefinition,
        ("type", true) => ObjectTypeExtension,
        ("input", false) => InputObjectTypeDefinition,
        ("input", true) => InputObjectTypeExtension,
        ("scalar", false) => ScalarTypeDefinition,
        ("scalar", true) => ScalarTypeExtension,
        ("enum", false) => EnumTypeDefinition,
        ("enum", true) => EnumTypeExtension,
        ("union", false) => UnionTypeDefinition,
        ("union", true) => UnionTypeExtension,
        ("interface", false) => InterfaceTypeDefinition,
        ("interface", true) => InterfaceTypeExtension,
        _ => return Err(NotMine),
    })
}
