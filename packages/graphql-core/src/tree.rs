//! Nodes are stored after their children, in dataclass field order.

macro_rules! kinds {
    ($($kind:ident ($($field:literal),*)),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Kind { $($kind),* }

        impl Kind {
            pub const ALL: &'static [Self] = &[$(Self::$kind),*];

            pub fn class(self) -> &'static str {
                match self {
                    $(Self::$kind => concat!(stringify!($kind), "Node")),*
                }
            }

            pub fn fields(self) -> &'static [&'static str] {
                match self {
                    $(Self::$kind => &[$($field),*]),*
                }
            }
        }
    };
}

kinds! {
    Name("value"),
    Document("definitions"),
    OperationDefinition("selection_set", "description", "name", "variable_definitions", "directives", "operation"),
    FragmentDefinition("selection_set", "description", "name", "variable_definitions", "directives", "type_condition"),
    SelectionSet("selections"),
    Field("directives", "name", "alias", "arguments", "selection_set"),
    FragmentSpread("directives", "name", "arguments"),
    InlineFragment("directives", "selection_set", "type_condition"),
    Argument("name", "value"),
    FragmentArgument("name", "value"),
    VariableDefinition("description", "variable", "type", "default_value", "directives"),
    Variable("name"),
    IntValue("value"),
    FloatValue("value"),
    StringValue("value", "block"),
    BooleanValue("value"),
    NullValue(),
    EnumValue("value"),
    ListValue("values"),
    ObjectValue("fields"),
    ObjectField("name", "value"),
    Directive("name", "arguments"),
    NamedType("name"),
    ListType("type"),
    NonNullType("type"),
    SchemaDefinition("description", "directives", "operation_types"),
    OperationTypeDefinition("operation", "type"),
    ScalarTypeDefinition("name", "description", "directives"),
    ObjectTypeDefinition("name", "description", "directives", "interfaces", "fields"),
    InterfaceTypeDefinition("name", "description", "directives", "interfaces", "fields"),
    UnionTypeDefinition("name", "description", "directives", "types"),
    EnumTypeDefinition("name", "description", "directives", "values"),
    InputObjectTypeDefinition("name", "description", "directives", "fields"),
    FieldDefinition("name", "type", "description", "arguments", "directives"),
    InputValueDefinition("name", "type", "description", "default_value", "directives"),
    EnumValueDefinition("name", "description", "directives"),
    DirectiveDefinition("name", "locations", "description", "arguments", "directives", "repeatable"),
    SchemaExtension("directives", "operation_types"),
    DirectiveExtension("name", "directives"),
    ScalarTypeExtension("name", "directives"),
    ObjectTypeExtension("name", "directives", "interfaces", "fields"),
    InterfaceTypeExtension("name", "directives", "interfaces", "fields"),
    UnionTypeExtension("name", "directives", "types"),
    EnumTypeExtension("name", "directives", "values"),
    InputObjectTypeExtension("name", "directives", "fields"),
    TypeCoordinate("name"),
    MemberCoordinate("name", "member_name"),
    ArgumentCoordinate("name", "field_name", "argument_name"),
    DirectiveCoordinate("name"),
    DirectiveArgumentCoordinate("name", "argument_name"),
}

#[derive(Debug)]
pub enum Field {
    Absent,
    One(usize),
    Many(Vec<usize>),
    Text(usize),
    Flag(bool),
    Operation(&'static str),
}

#[derive(Debug)]
pub struct Node {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    pub fields: Vec<Field>,
}
