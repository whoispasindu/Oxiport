//! The kinds of tokens.

/// What a token is. Kinds that the parser never tells apart share one name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// There are no more tokens.
    End,
    Id,
    /// A name that `typedef` has made a type.
    TypeId,
    Int,
    Float,
    Char,
    Text,
    Bool,
    Nullptr,
    Pragma,
    PragmaText,

    Ellipsis,
    Step,
    Arrow,
    Period,
    Equals,
    /// `+=` and the like.
    Assign,
    /// An operator that only stands between two values, with its precedence.
    Binary(u8),
    Plus,
    Minus,
    Times,
    And,
    Not,
    Question,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Colon,

    Static,
    /// `typedef`, `extern` and the like.
    Storage,
    Function,
    Qualifier,
    Atomic,
    Simple,
    Struct,
    Enum,
    Typeof,
    BitInt,
    Alignas,
    Alignof,
    Sizeof,
    Offsetof,
    VaArg,
    Generic,
    StaticAssert,
    PragmaWord,

    Break,
    Case,
    Continue,
    Default,
    Do,
    Else,
    For,
    Goto,
    If,
    Return,
    Switch,
    While,
    /// A reserved word without a use, or two colons.
    Unknown,
}

impl Kind {
    /// The kind of a name.
    pub fn of_word(word: &str, is_c23: bool) -> Self {
        match word {
            "auto" | "extern" | "register" | "typedef" | "_Thread_local" => Self::Storage,
            "static" => Self::Static,
            "inline" | "_Noreturn" => Self::Function,
            "const" | "restrict" | "volatile" => Self::Qualifier,
            "_Atomic" => Self::Atomic,
            "void" | "char" | "short" | "int" | "long" | "float" | "double" | "signed"
            | "unsigned" | "_Bool" | "_Complex" | "__int128" => Self::Simple,
            "struct" | "union" => Self::Struct,
            "enum" => Self::Enum,
            "break" => Self::Break,
            "case" => Self::Case,
            "continue" => Self::Continue,
            "default" => Self::Default,
            "do" => Self::Do,
            "else" => Self::Else,
            "for" => Self::For,
            "goto" => Self::Goto,
            "if" => Self::If,
            "return" => Self::Return,
            "switch" => Self::Switch,
            "while" => Self::While,
            "sizeof" => Self::Sizeof,
            "offsetof" => Self::Offsetof,
            "__builtin_va_arg" => Self::VaArg,
            "_Generic" => Self::Generic,
            "_Static_assert" => Self::StaticAssert,
            "_Alignof" => Self::Alignof,
            "_Alignas" => Self::Alignas,
            "_Pragma" => Self::PragmaWord,
            _ if is_c23 => Self::of_new_word(word),
            _ => Self::Id,
        }
    }

    fn of_new_word(word: &str) -> Self {
        match word {
            "alignas" => Self::Alignas,
            "alignof" => Self::Alignof,
            "bool" | "_Decimal32" | "_Decimal64" | "_Decimal128" => Self::Simple,
            "static_assert" => Self::StaticAssert,
            "thread_local" | "constexpr" => Self::Storage,
            "true" | "false" => Self::Bool,
            "nullptr" => Self::Nullptr,
            "typeof" | "typeof_unqual" => Self::Typeof,
            "_BitInt" => Self::BitInt,
            "_Imaginary" => Self::Unknown,
            _ => Self::Id,
        }
    }

    /// The longest operator at the start of `rest`, and its length.
    pub fn of_operator(rest: &[u8]) -> Option<(Self, usize)> {
        Some(match rest {
            [b'.', b'.', b'.', ..] => (Self::Ellipsis, 3),
            [b'<', b'<', b'=', ..] | [b'>', b'>', b'=', ..] => (Self::Assign, 3),
            [b'+', b'+', ..] | [b'-', b'-', ..] => (Self::Step, 2),
            [b'-', b'>', ..] => (Self::Arrow, 2),
            [b'|', b'|', ..] => (Self::Binary(0), 2),
            [b'&', b'&', ..] => (Self::Binary(1), 2),
            [b'<', b'<', ..] | [b'>', b'>', ..] => (Self::Binary(7), 2),
            [b'<', b'=', ..] | [b'>', b'=', ..] => (Self::Binary(6), 2),
            [b'=', b'=', ..] | [b'!', b'=', ..] => (Self::Binary(5), 2),
            [
                b'*' | b'/' | b'%' | b'+' | b'-' | b'&' | b'|' | b'^',
                b'=',
                ..,
            ] => (Self::Assign, 2),
            [b':', b':', ..] => (Self::Unknown, 2),
            [first, ..] => (Self::of_sign(*first)?, 1),
            [] => return None,
        })
    }

    fn of_sign(sign: u8) -> Option<Self> {
        Some(match sign {
            b'=' => Self::Equals,
            b'+' => Self::Plus,
            b'-' => Self::Minus,
            b'*' => Self::Times,
            b'/' | b'%' => Self::Binary(9),
            b'|' => Self::Binary(2),
            b'^' => Self::Binary(3),
            b'<' | b'>' => Self::Binary(6),
            b'&' => Self::And,
            b'~' | b'!' => Self::Not,
            b'?' => Self::Question,
            b'(' => Self::LParen,
            b')' => Self::RParen,
            b'[' => Self::LBracket,
            b']' => Self::RBracket,
            b'{' => Self::LBrace,
            b'}' => Self::RBrace,
            b',' => Self::Comma,
            b'.' => Self::Period,
            b';' => Self::Semi,
            b':' => Self::Colon,
            _ => return None,
        })
    }

    /// The precedence of an operator between two values.
    pub fn precedence(self) -> Option<u8> {
        match self {
            Self::Binary(precedence) => Some(precedence),
            Self::And => Some(4),
            Self::Plus | Self::Minus => Some(8),
            Self::Times => Some(9),
            _ => None,
        }
    }

    pub fn is_name(self) -> bool {
        matches!(self, Self::Id | Self::TypeId)
    }

    pub fn is_storage(self) -> bool {
        matches!(self, Self::Storage | Self::Static)
    }

    pub fn is_qualifier(self) -> bool {
        matches!(self, Self::Qualifier | Self::Atomic)
    }

    pub fn is_pragma(self) -> bool {
        matches!(self, Self::Pragma | Self::PragmaWord)
    }

    pub fn starts_declaration(self) -> bool {
        self.is_storage()
            || self.is_qualifier()
            || matches!(
                self,
                Self::Function
                    | Self::Simple
                    | Self::Typeof
                    | Self::TypeId
                    | Self::Struct
                    | Self::Enum
                    | Self::Alignas
                    | Self::BitInt
            )
    }

    pub fn starts_expression(self) -> bool {
        matches!(
            self,
            Self::Id
                | Self::LParen
                | Self::Step
                | Self::Plus
                | Self::Minus
                | Self::Times
                | Self::And
                | Self::Not
                | Self::Sizeof
                | Self::Alignof
                | Self::Generic
                | Self::Offsetof
                | Self::VaArg
                | Self::Int
                | Self::Float
                | Self::Char
                | Self::Text
                | Self::Bool
                | Self::Nullptr
        )
    }

    pub fn starts_statement(self) -> bool {
        self.starts_expression()
            || self.is_pragma()
            || matches!(
                self,
                Self::LBrace
                    | Self::If
                    | Self::Switch
                    | Self::While
                    | Self::Do
                    | Self::For
                    | Self::Goto
                    | Self::Break
                    | Self::Continue
                    | Self::Return
                    | Self::Case
                    | Self::Default
                    | Self::Semi
            )
    }
}
