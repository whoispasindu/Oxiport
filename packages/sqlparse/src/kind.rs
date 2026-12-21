//! The token types of `oxiport_sqlparse.tokens`.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

macro_rules! kinds {
    ($($name:ident $path:literal)*) => {
        /// A token type. `Group` stands for the `None` that groups have.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind { Group, $($name),* }

        const NAMED: &[(Kind, &str)] = &[$((Kind::$name, $path)),*];
    };
}

kinds! {
    Whitespace "Whitespace"
    Newline "Newline"
    Error "Error"
    Text "Text"
    Literal "Literal"
    Str "String"
    Single "String.Single"
    Symbol "String.Symbol"
    Number "Number"
    Integer "Number.Integer"
    Float "Number.Float"
    Hexadecimal "Number.Hexadecimal"
    Punctuation "Punctuation"
    Operator "Operator"
    Comparison "Operator.Comparison"
    Wildcard "Wildcard"
    Comment "Comment"
    LineComment "Comment.Single"
    LineHint "Comment.Single.Hint"
    BlockComment "Comment.Multiline"
    BlockHint "Comment.Multiline.Hint"
    Assignment "Assignment"
    Keyword "Keyword"
    Dml "Keyword.DML"
    Ddl "Keyword.DDL"
    Cte "Keyword.CTE"
    Dcl "Keyword.DCL"
    Order "Keyword.Order"
    TzCast "Keyword.TZCast"
    Name "Name"
    Placeholder "Name.Placeholder"
    Builtin "Name.Builtin"
    Command "Command"
}

impl Kind {
    /// Whether this is `Keyword` or below it.
    pub fn is_keyword(self) -> bool {
        use Kind::{Cte, Dcl, Ddl, Dml, Keyword, Order, TzCast};
        matches!(self, Keyword | Dml | Ddl | Cte | Dcl | Order | TzCast)
    }

    /// Whether this is `Whitespace` or below it.
    pub fn is_space(self) -> bool {
        matches!(self, Self::Whitespace | Self::Newline)
    }

    /// Whether this is `Comment` or below it.
    pub fn is_comment(self) -> bool {
        use Kind::{BlockComment, BlockHint, Comment, LineComment, LineHint};
        matches!(
            self,
            Comment | LineComment | LineHint | BlockComment | BlockHint
        )
    }

    /// Whether this is a comment that gives the database a hint.
    pub fn is_hint(self) -> bool {
        matches!(self, Self::LineHint | Self::BlockHint)
    }

    /// Whether this is `Name` or below it.
    pub fn is_name(self) -> bool {
        matches!(self, Self::Name | Self::Placeholder | Self::Builtin)
    }

    /// Whether this is `Number` or below it.
    pub fn is_number(self) -> bool {
        use Kind::{Float, Hexadecimal, Integer, Number};
        matches!(self, Number | Integer | Float | Hexadecimal)
    }

    /// Whether this is an operand: a plain number, a string or a name.
    pub fn is_operand(self) -> bool {
        use Kind::{Float, Integer, Name, Number, Placeholder, Single, Str, Symbol};
        matches!(
            self,
            Number | Integer | Float | Str | Single | Symbol | Name | Placeholder
        )
    }

    /// Find the kind of a Python token type, or None for one that users made.
    pub fn from_py(object: &Bound<'_, PyAny>) -> PyResult<Option<Self>> {
        let found = table(object.py())?.iter().position(|kind| kind.is(object));
        Ok(found
            .and_then(|index| NAMED.get(index))
            .map(|(kind, _)| *kind))
    }

    /// The Python token type.
    pub fn to_py<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let index = (self as usize).checked_sub(1);
        let table = table(py)?;
        let object = index.and_then(|index| table.get(index));
        Ok(object.map_or_else(|| py.None().into_bound(py), |kind| kind.bind(py).clone()))
    }
}

fn table(py: Python<'_>) -> PyResult<&'static [Py<PyAny>]> {
    static TABLE: PyOnceLock<Vec<Py<PyAny>>> = PyOnceLock::new();
    let table = TABLE.get_or_try_init(py, || {
        let tokens = py.import("oxiport_sqlparse.tokens")?;
        let find = |path: &str| {
            path.split('.')
                .try_fold(tokens.clone().into_any(), |object, name| {
                    object.getattr(name)
                })
        };
        NAMED
            .iter()
            .map(|(_, path)| Ok(find(path)?.unbind()))
            .collect::<PyResult<_>>()
    })?;
    Ok(table)
}
