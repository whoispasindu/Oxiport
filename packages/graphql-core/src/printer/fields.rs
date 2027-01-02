//! Child types and optional fields of the original node classes.

use crate::tree::Kind;

pub(super) fn sequence(key: &str) -> bool {
    matches!(
        key,
        "definitions"
            | "variable_definitions"
            | "directives"
            | "selections"
            | "arguments"
            | "values"
            | "fields"
            | "operation_types"
            | "locations"
            | "interfaces"
            | "types"
    )
}

pub(super) fn optional(kind: Kind, key: &str) -> bool {
    match key {
        "description"
        | "alias"
        | "block"
        | "default_value"
        | "directives"
        | "arguments"
        | "variable_definitions"
        | "interfaces"
        | "types" => true,
        "selection_set" => kind == Kind::Field,
        "type_condition" => kind == Kind::InlineFragment,
        "name" => kind == Kind::OperationDefinition,
        "operation_types" => kind == Kind::SchemaExtension,
        "values" => kind != Kind::ListValue,
        "fields" => kind != Kind::ObjectValue,
        _ => false,
    }
}

pub(super) fn valid(parent: Kind, key: &str, child: Kind) -> bool {
    use Kind::*;
    match key {
        "name" | "alias" | "member_name" | "argument_name" | "field_name" | "locations" => {
            child == Name
        }
        "description" => child == StringValue,
        "directives" => child == Directive,
        "variable" => child == Variable,
        "variable_definitions" => child == VariableDefinition,
        "selection_set" => child == SelectionSet,
        "selections" => matches!(child, Field | InlineFragment | FragmentSpread),
        "type_condition" | "types" | "interfaces" => child == NamedType,
        "type" if parent == OperationTypeDefinition => child == NamedType,
        "type" => matches!(child, NamedType | ListType | NonNullType),
        "operation_types" => child == OperationTypeDefinition,
        "arguments" => {
            child
                == match parent {
                    FragmentSpread => FragmentArgument,
                    FieldDefinition | DirectiveDefinition => InputValueDefinition,
                    _ => Argument,
                }
        }
        "fields" => {
            child
                == match parent {
                    ObjectValue => ObjectField,
                    InputObjectTypeDefinition | InputObjectTypeExtension => InputValueDefinition,
                    _ => FieldDefinition,
                }
        }
        "values" if parent != ListValue => child == EnumValueDefinition,
        "value" | "values" | "default_value" => matches!(
            child,
            Variable
                | StringValue
                | BooleanValue
                | IntValue
                | FloatValue
                | EnumValue
                | NullValue
                | ObjectValue
                | ListValue
        ),
        "definitions" => definition(child),
        _ => false,
    }
}

fn definition(child: Kind) -> bool {
    use Kind::*;
    matches!(
        child,
        OperationDefinition
            | FragmentDefinition
            | SchemaDefinition
            | ScalarTypeDefinition
            | ObjectTypeDefinition
            | InterfaceTypeDefinition
            | UnionTypeDefinition
            | EnumTypeDefinition
            | InputObjectTypeDefinition
            | DirectiveDefinition
            | SchemaExtension
            | ScalarTypeExtension
            | ObjectTypeExtension
            | InterfaceTypeExtension
            | UnionTypeExtension
            | EnumTypeExtension
            | InputObjectTypeExtension
            | DirectiveExtension
    )
}
