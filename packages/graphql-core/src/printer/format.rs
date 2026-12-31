//! The document reducer, with child buffers consumed once by their parent.

use super::Tree;
use super::buffer::{Buffer, args, block, cat, collection, join, text};
use super::quote::quoted;
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::strip::block_string;
use crate::tree::{Field, Kind, Node};

pub(super) fn document(mut tree: Tree, depth: usize) -> Found<String> {
    let mut buffers = Vec::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        tree.watch.step()?;
        let mut printer = Printer {
            node,
            buffers: &mut buffers,
            strings: &tree.strings,
            watch: &mut tree.watch,
        };
        let result = printer.reduce()?;
        buffers.push(result);
    }
    buffers.pop().ok_or(NotMine)?.render(depth, &mut tree.watch)
}

struct Printer<'a> {
    node: &'a Node,
    buffers: &'a mut Vec<Buffer>,
    strings: &'a [String],
    watch: &'a mut Watch,
}

impl<'a> Printer<'a> {
    fn field(&self, key: &str) -> Option<&'a Field> {
        self.node
            .kind
            .fields()
            .iter()
            .zip(&self.node.fields)
            .find_map(|(name, value)| (*name == key).then_some(value))
    }

    fn one(&mut self, key: &str) -> Buffer {
        match self.field(key) {
            Some(Field::One(index)) => self
                .buffers
                .get_mut(*index)
                .map(std::mem::take)
                .unwrap_or_default(),
            Some(Field::Operation(value)) => text(value),
            _ => Buffer::default(),
        }
    }

    fn list(&mut self, key: &str) -> Found<Vec<Buffer>> {
        let Some(Field::Many(indices)) = self.field(key) else {
            return Ok(Vec::new());
        };
        let mut items = Vec::with_capacity(indices.len());
        for index in indices {
            self.watch.step()?;
            items.push(std::mem::take(self.buffers.get_mut(*index).ok_or(NotMine)?));
        }
        Ok(items)
    }

    fn flag(&self, key: &str) -> bool {
        matches!(self.field(key), Some(Field::Flag(true)))
    }

    fn dirs(&mut self) -> Found<Buffer> {
        Ok(join(self.list("directives")?, " "))
    }

    fn description(&mut self) -> Buffer {
        self.one("description").wrap("", "\n")
    }

    fn literal(&mut self) -> Found<Buffer> {
        let Some(Field::Text(i)) = self.field("value") else {
            return Err(NotMine);
        };
        let value = self.strings.get(*i).ok_or(NotMine)?;
        if self.node.kind != Kind::StringValue {
            return Ok(text(value));
        }
        let block = self.flag("block");
        let value = if block {
            block_string(value, false, self.watch)?
        } else {
            quoted(value, self.watch)?
        };
        Ok(Buffer::new(value, block))
    }

    fn reduce(&mut self) -> Found<Buffer> {
        use Kind::*;
        Ok(match self.node.kind {
            Name | IntValue | FloatValue | EnumValue | StringValue => self.literal()?,
            NullValue => text("null"),
            BooleanValue => text(if self.flag("value") { "true" } else { "false" }),
            ListValue => collection(self.list("values")?, true),
            ObjectValue => collection(self.list("fields")?, false),
            Variable => cat([text("$"), self.one("name")]),
            NamedType | TypeCoordinate => self.one("name"),
            ListType => cat([text("["), self.one("type"), text("]")]),
            NonNullType => cat([self.one("type"), text("!")]),
            Directive => cat([
                text("@"),
                self.one("name"),
                join(self.list("arguments")?, ", ").wrap("(", ")"),
            ]),
            ObjectField | Argument | FragmentArgument => {
                cat([self.one("name"), text(": "), self.one("value")])
            }
            Document => join(self.list("definitions")?, "\n\n"),
            SelectionSet => self.selection_set()?,
            OperationDefinition => self.operation()?,
            FragmentDefinition => self.fragment()?,
            Field | FragmentSpread => self.selection()?,
            InlineFragment => join(
                [
                    text("..."),
                    self.one("type_condition").wrap("on ", ""),
                    self.dirs()?,
                    self.one("selection_set"),
                ],
                " ",
            ),
            OperationTypeDefinition => cat([self.one("operation"), text(": "), self.one("type")]),
            VariableDefinition | InputValueDefinition | FieldDefinition => self.definition()?,
            DirectiveDefinition => self.directive()?,
            DirectiveCoordinate
            | DirectiveArgumentCoordinate
            | MemberCoordinate
            | ArgumentCoordinate => self.coordinate(),
            other => self.schema(other)?,
        })
    }

    fn selection_set(&mut self) -> Found<Buffer> {
        let items = self.list("selections")?;
        Ok(if items.is_empty() {
            text("{}")
        } else {
            block(items)
        })
    }

    fn operation(&mut self) -> Found<Buffer> {
        let vars = args(self.list("variable_definitions")?, None, false);
        let op = self.one("operation");
        let query = matches!(self.field("operation"), Some(Field::Operation("query")));
        let name = cat([self.one("name"), vars]);
        let prefix = cat([self.description(), join([op, name, self.dirs()?], " ")]);
        let set = self.one("selection_set");
        Ok(if query && prefix.length == 5 {
            set
        } else {
            cat([prefix, text(" "), set])
        })
    }

    fn fragment(&mut self) -> Found<Buffer> {
        Ok(cat([
            self.description(),
            text("fragment "),
            self.one("name"),
            join(self.list("variable_definitions")?, ", ").wrap("(", ")"),
            text(" on "),
            self.one("type_condition"),
            text(" "),
            self.dirs()?.wrap("", " "),
            self.one("selection_set"),
        ]))
    }

    fn selection(&mut self) -> Found<Buffer> {
        let start = if self.node.kind == Kind::Field {
            self.one("alias").wrap("", ": ")
        } else {
            text("...")
        };
        let prefix = cat([start, self.one("name")]);
        let args = args(self.list("arguments")?, Some(prefix.length), true);
        Ok(cat([
            prefix,
            args,
            self.dirs()?.wrap(" ", ""),
            self.one("selection_set").wrap(" ", ""),
        ]))
    }

    fn definition(&mut self) -> Found<Buffer> {
        Ok(cat([
            self.description(),
            self.one("name"),
            self.one("variable"),
            args(self.list("arguments")?, None, true),
            text(": "),
            self.one("type"),
            self.one("default_value").wrap(" = ", ""),
            self.dirs()?.wrap(" ", ""),
        ]))
    }

    fn directive(&mut self) -> Found<Buffer> {
        Ok(cat([
            self.description(),
            text("directive @"),
            self.one("name"),
            args(self.list("arguments")?, None, true),
            self.dirs()?.wrap(" ", ""),
            text(if self.flag("repeatable") {
                " repeatable"
            } else {
                ""
            }),
            text(" on "),
            join(self.list("locations")?, " | "),
        ]))
    }

    fn coordinate(&mut self) -> Buffer {
        let directive = matches!(
            self.node.kind,
            Kind::DirectiveCoordinate | Kind::DirectiveArgumentCoordinate
        );
        cat([
            text(if directive { "@" } else { "" }),
            self.one("name"),
            self.one("member_name").wrap(".", ""),
            self.one("field_name").wrap(".", ""),
            self.one("argument_name").wrap("(", ":)"),
        ])
    }

    fn schema(&mut self, kind: Kind) -> Found<Buffer> {
        use Kind::*;
        let keyword = match kind {
            SchemaDefinition => "schema",
            SchemaExtension => "extend schema",
            ScalarTypeDefinition => "scalar",
            ScalarTypeExtension => "extend scalar",
            ObjectTypeDefinition => "type",
            ObjectTypeExtension => "extend type",
            InterfaceTypeDefinition => "interface",
            InterfaceTypeExtension => "extend interface",
            UnionTypeDefinition => "union",
            UnionTypeExtension => "extend union",
            EnumTypeDefinition => "enum",
            EnumTypeExtension => "extend enum",
            EnumValueDefinition => "",
            InputObjectTypeDefinition => "input",
            InputObjectTypeExtension => "extend input",
            DirectiveExtension => {
                return Ok(join(
                    [
                        cat([text("extend directive @"), self.one("name")]),
                        self.dirs()?,
                    ],
                    " ",
                ));
            }
            _ => return Err(NotMine),
        };
        let body = join(
            [
                text(keyword),
                self.one("name"),
                join(self.list("interfaces")?, " & ").wrap("implements ", ""),
                self.dirs()?,
                join(self.list("types")?, " | ").wrap("= ", ""),
                block(self.list("fields")?),
                block(self.list("values")?),
                block(self.list("operation_types")?),
            ],
            " ",
        );
        Ok(cat([self.description(), body]))
    }
}
