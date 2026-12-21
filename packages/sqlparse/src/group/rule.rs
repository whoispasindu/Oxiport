//! What the general ways of grouping look for.

use crate::kind::Kind;
use crate::tree::{Class, Id, Tree};
use crate::word::Word;

/// How to group tokens joined by a token in the middle.
pub struct Rule {
    /// The class of the group.
    pub class: Class,
    /// Whether a token can be the one in the middle.
    pub middle: fn(&Tree<'_>, Id) -> bool,
    /// Whether the token before it fits.
    pub before: fn(&Tree<'_>, Id) -> bool,
    /// Whether the token after it fits.
    pub after: fn(&Tree<'_>, Option<Id>) -> bool,
    /// Which tokens to group.
    pub span: Span,
    /// Whether to add to a group that is already there.
    pub extend: bool,
    /// Whether to look inside other groups.
    pub recurse: bool,
}

/// Which tokens to group, seen from the one in the middle.
pub enum Span {
    /// From the token before to the token after.
    All,
    /// From the middle to the token after.
    FromMiddle,
    /// From the token before to the middle.
    ToMiddle,
    /// From the token before to the index that the function returns. It may also change the token in the middle.
    Custom(fn(&mut Tree<'_>, Id, usize, Option<usize>) -> Option<usize>),
}

/// Whether a token opens a group of the given class.
pub fn opens(tree: &Tree<'_>, id: Id, class: Class) -> bool {
    match class {
        Class::SquareBrackets => tree.is_mark(id, "["),
        Class::Parenthesis => tree.is_mark(id, "("),
        Class::Case => tree.is_keyword(id, Word::Case),
        Class::If => tree.is_keyword(id, Word::If),
        Class::For => tree.is_keyword(id, Word::For) || tree.is_keyword(id, Word::Foreach),
        Class::Begin => tree.is_keyword(id, Word::Begin),
        _ => false,
    }
}

/// Whether a token closes a group of the given class.
pub fn closes(tree: &Tree<'_>, id: Id, class: Class) -> bool {
    match class {
        Class::SquareBrackets => tree.is_mark(id, "]"),
        Class::Parenthesis => tree.is_mark(id, ")"),
        Class::Case | Class::Begin => tree.is_keyword(id, Word::End),
        Class::If => tree.is_keyword(id, Word::EndIf),
        Class::For => tree.is_keyword(id, Word::EndLoop),
        _ => false,
    }
}

fn is_plain_name(tree: &Tree<'_>, id: Id) -> bool {
    matches!(tree.node(id).kind, Kind::Name | Kind::Symbol)
}

fn is_null(tree: &Tree<'_>, id: Id) -> bool {
    let node = tree.node(id);
    node.kind.is_keyword() && node.word == Word::Null
}

fn anything(_: &Tree<'_>, _: Id) -> bool {
    true
}

const BASE: Rule = Rule {
    class: Class::Identifier,
    middle: anything,
    before: anything,
    after: |_, id| id.is_some(),
    span: Span::All,
    extend: true,
    recurse: true,
};

/// `schema.table`
pub const PERIOD: Rule = Rule {
    middle: |tree, id| match tree.node(id).kind {
        Kind::Punctuation => tree.value(id) == ".",
        Kind::Operator => matches!(tree.value(id), "->" | "->>"),
        _ => false,
    },
    before: |tree, id| {
        is_plain_name(tree, id)
            || matches!(
                tree.node(id).class,
                Class::SquareBrackets | Class::Identifier
            )
    },
    after: |_, _| true,
    span: Span::Custom(|tree, list, middle, next| {
        let fits = |id: &Id| {
            let node = tree.node(*id);
            matches!(
                node.kind,
                Kind::Name | Kind::Symbol | Kind::Wildcard | Kind::Single
            ) || matches!(node.class, Class::SquareBrackets | Class::Function)
        };
        let after = next.and_then(|index| tree.child(list, index));
        after.filter(fits).map_or(Some(middle), |_| next)
    }),
    ..BASE
};

/// `name[1]`
pub const ARRAYS: Rule = Rule {
    middle: |tree, id| tree.node(id).class == Class::SquareBrackets,
    before: |tree, id| {
        use Class::{Function, Identifier, SquareBrackets};
        is_plain_name(tree, id)
            || matches!(tree.node(id).class, SquareBrackets | Identifier | Function)
    },
    after: |_, _| true,
    span: Span::ToMiddle,
    recurse: false,
    ..BASE
};

/// `value::type`
pub const TYPECASTS: Rule = Rule {
    middle: |tree, id| tree.is_mark(id, "::"),
    ..BASE
};

/// `time AT TIME ZONE 'UTC'`
pub const TIME_ZONE_CASTS: Rule = Rule {
    middle: |tree, id| tree.node(id).kind == Kind::TzCast,
    after: |tree, id| {
        id.is_some_and(|id| tree.is_keyword(id, Word::As) || tree.node(id).kind == Kind::Single)
    },
    ..BASE
};

/// `DATE '2026-01-01'`
pub const TYPED_LITERALS: Rule = Rule {
    class: Class::TypedLiteral,
    middle: |tree, id| tree.node(id).kind == Kind::Builtin || tree.is_keyword(id, Word::Timestamp),
    after: |tree, id| id.is_some_and(|id| tree.node(id).kind == Kind::Single),
    span: Span::FromMiddle,
    extend: false,
    ..BASE
};

/// `INTERVAL '1' DAY`
pub const LONGER_TYPED_LITERALS: Rule = Rule {
    class: Class::TypedLiteral,
    middle: |tree, id| tree.node(id).class == Class::TypedLiteral,
    after: |tree, id| {
        use Word::{Day, Hour, Minute, Month, Second, Year};
        id.map(|id| tree.node(id)).is_some_and(|node| {
            node.kind == Kind::Keyword
                && matches!(node.word, Day | Hour | Minute | Month | Second | Year)
        })
    },
    span: Span::FromMiddle,
    ..BASE
};

/// `a + b`
pub const OPERATORS: Rule = Rule {
    class: Class::Operation,
    middle: |tree, id| matches!(tree.node(id).kind, Kind::Operator | Kind::Wildcard),
    before: is_operand,
    after: |tree, id| id.is_some_and(|id| is_operand(tree, id)),
    span: Span::Custom(|tree, list, middle, next| {
        let operator = tree.child(list, middle)?;
        tree.change(operator, |node| node.kind = Kind::Operator);
        next
    }),
    extend: false,
    ..BASE
};

fn is_operand(tree: &Tree<'_>, id: Id) -> bool {
    use Class::{Function, Identifier, Operation, Parenthesis, SquareBrackets, TypedLiteral};
    use Word::{CurrentDate, CurrentTime, CurrentTimestamp};
    let node = tree.node(id);
    node.kind.is_operand()
        || matches!(
            node.class,
            SquareBrackets | Parenthesis | Function | Identifier | Operation | TypedLiteral
        )
        || node.kind == Kind::Keyword
            && matches!(node.word, CurrentDate | CurrentTime | CurrentTimestamp)
}

/// `a = b`
pub const COMPARISONS: Rule = Rule {
    class: Class::Comparison,
    middle: |tree, id| tree.node(id).kind == Kind::Comparison,
    before: is_comparable,
    after: |tree, id| id.is_some_and(|id| is_comparable(tree, id)),
    extend: false,
    ..BASE
};

fn is_comparable(tree: &Tree<'_>, id: Id) -> bool {
    use Class::{Function, Identifier, Operation, Parenthesis, TypedLiteral};
    let node = tree.node(id);
    node.kind.is_operand()
        || is_null(tree, id)
        || matches!(
            node.class,
            Parenthesis | Function | Identifier | Operation | TypedLiteral
        )
}

/// `name AS alias`
pub const ALIASES: Rule = Rule {
    middle: |tree, id| tree.node(id).kind.is_keyword() && tree.node(id).word == Word::As,
    before: |tree, id| is_null(tree, id) || !tree.node(id).kind.is_keyword(),
    after: |tree, id| {
        id.is_some_and(|id| !matches!(tree.node(id).kind, Kind::Dml | Kind::Ddl | Kind::Cte))
    },
    ..BASE
};

/// `name := value;`
pub const ASSIGNMENTS: Rule = Rule {
    class: Class::Assignment,
    middle: |tree, id| tree.node(id).kind == Kind::Assignment && tree.value(id) == ":=",
    before: |tree, id| tree.node(id).kind != Kind::Keyword,
    after: |tree, id| id.is_some_and(|id| tree.node(id).kind != Kind::Keyword),
    span: Span::Custom(|tree, list, _, next| {
        let end = tree.find(list, next? + 1, |tree, id| tree.is_mark(id, ";"));
        end.or(next)
    }),
    ..BASE
};

/// `a, b, c`
pub const IDENTIFIER_LISTS: Rule = Rule {
    class: Class::IdentifierList,
    middle: |tree, id| tree.is_mark(id, ","),
    before: is_listed,
    after: |tree, id| id.is_some_and(|id| is_listed(tree, id)),
    ..BASE
};

fn is_listed(tree: &Tree<'_>, id: Id) -> bool {
    use Class::{Case, Comparison, Function, Identifier, IdentifierList, Operation};
    let node = tree.node(id);
    node.kind.is_operand()
        || matches!(node.kind, Kind::Keyword | Kind::Comment | Kind::Wildcard)
        || matches!(
            node.class,
            Function | Case | Identifier | Comparison | IdentifierList | Operation
        )
}
