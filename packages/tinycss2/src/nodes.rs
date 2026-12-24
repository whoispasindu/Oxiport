//! The classes of the library.

/// A class of `ast.py`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Space,
    Ident,
    Literal,
    Number,
    Percentage,
    Dimension,
    Function,
    Curly,
    Hash,
    Text,
    Url,
    Round,
    Square,
    AtKeyword,
    Comment,
    Range,
    Error,
    Declaration,
    Rule,
    AtRule,
}

impl Class {
    /// All of them, in the order of the enum.
    pub const ALL: [Self; 20] = [
        Self::Space,
        Self::Ident,
        Self::Literal,
        Self::Number,
        Self::Percentage,
        Self::Dimension,
        Self::Function,
        Self::Curly,
        Self::Hash,
        Self::Text,
        Self::Url,
        Self::Round,
        Self::Square,
        Self::AtKeyword,
        Self::Comment,
        Self::Range,
        Self::Error,
        Self::Declaration,
        Self::Rule,
        Self::AtRule,
    ];

    /// The name of the class in Python.
    pub fn name(self) -> &'static str {
        match self {
            Self::Space => "WhitespaceToken",
            Self::Ident => "IdentToken",
            Self::Literal => "LiteralToken",
            Self::Number => "NumberToken",
            Self::Percentage => "PercentageToken",
            Self::Dimension => "DimensionToken",
            Self::Function => "FunctionBlock",
            Self::Curly => "CurlyBracketsBlock",
            Self::Hash => "HashToken",
            Self::Text => "StringToken",
            Self::Url => "URLToken",
            Self::Round => "ParenthesesBlock",
            Self::Square => "SquareBracketsBlock",
            Self::AtKeyword => "AtKeywordToken",
            Self::Comment => "Comment",
            Self::Range => "UnicodeRangeToken",
            Self::Error => "ParseError",
            Self::Declaration => "Declaration",
            Self::Rule => "QualifiedRule",
            Self::AtRule => "AtRule",
        }
    }

    /// The attribute `type` of its objects.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Space => "whitespace",
            Self::Ident => "ident",
            Self::Literal => "literal",
            Self::Number => "number",
            Self::Percentage => "percentage",
            Self::Dimension => "dimension",
            Self::Function => "function",
            Self::Curly => "{} block",
            Self::Hash => "hash",
            Self::Text => "string",
            Self::Url => "url",
            Self::Round => "() block",
            Self::Square => "[] block",
            Self::AtKeyword => "at-keyword",
            Self::Comment => "comment",
            Self::Range => "unicode-range",
            Self::Error => "error",
            Self::Declaration => "declaration",
            Self::Rule => "qualified-rule",
            Self::AtRule => "at-rule",
        }
    }
}
