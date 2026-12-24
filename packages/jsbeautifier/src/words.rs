//! The words and operators of `javascript/tokenizer.py`.

/// Words which always start on a new line.
pub fn is_line_starter(word: &str) -> bool {
    matches!(
        word,
        "continue"
            | "try"
            | "throw"
            | "return"
            | "var"
            | "let"
            | "const"
            | "if"
            | "switch"
            | "case"
            | "default"
            | "for"
            | "while"
            | "break"
            | "function"
            | "import"
            | "export"
    )
}

/// `reserved_word_pattern`, whose `$` also accepts one `\n` at the end.
pub fn is_reserved(word: &str) -> bool {
    let word = word.strip_suffix('\n').unwrap_or(word);
    is_line_starter(word)
        || matches!(
            word,
            "do" | "in"
                | "of"
                | "else"
                | "get"
                | "set"
                | "new"
                | "catch"
                | "finally"
                | "typeof"
                | "yield"
                | "async"
                | "await"
                | "from"
                | "as"
                | "class"
                | "extends"
        )
}

pub fn is_positionable(operator: &str) -> bool {
    matches!(
        operator,
        ">>>"
            | "==="
            | "!=="
            | "&&="
            | "??="
            | "||="
            | "<<"
            | "&&"
            | ">="
            | "**"
            | "!="
            | "=="
            | "<="
            | ">>"
            | "||"
            | "??"
            | "|>"
            | "<"
            | "/"
            | "-"
            | "+"
            | ">"
            | ":"
            | "&"
            | "%"
            | "?"
            | "^"
            | "|"
            | "*"
    )
}

/// The alternatives of `punct_pattern` after `?.`, in their order.
pub const PUNCTUATION: &[&str] = &[
    ">>>=", "...", ">>=", "<<=", "===", ">>>", "!==", "**=", "&&=", "??=", "||=", "=>", "^=", "::",
    "/=", "<<", "<=", "==", "&&", "-=", ">=", ">>", "!=", "--", "+=", "**", "||", "??", "++", "%=",
    "&=", "*=", "|=", "|>", "=", "!", "?", ">", "<", ":", "/", "^", "-", "+", "*", "&", "%", "~",
    "|",
];
