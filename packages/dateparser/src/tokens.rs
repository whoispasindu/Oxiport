//! Character-class tokenizer matching `parser.tokenizer`.

use crate::chars::Text;

/// Token class assigned by `parser.tokenizer`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// ASCII digits and `:` (type 0).
    Number,
    /// ASCII letters (type 1).
    Word,
    /// Any other character (type 2).
    Other,
}

/// A contiguous run of characters sharing a [`Kind`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Token {
    /// Characters of the token.
    pub text: Text,
    /// Classification of the token.
    pub kind: Kind,
}

/// Splits `text` into contiguous tokens of ASCII digits/colons, ASCII letters, or other characters.
pub fn tokenize(text: &[char]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut start = 0;
    let Some(&first) = text.first() else {
        return out;
    };
    let mut current = kind_of(first);
    for (i, &c) in text.iter().enumerate().skip(1) {
        let next = kind_of(c);
        if next != current {
            if let Some(slice) = text.get(start..i) {
                out.push(Token {
                    text: slice.to_vec(),
                    kind: current,
                });
            }
            start = i;
            current = next;
        }
    }
    if let Some(slice) = text.get(start..) {
        out.push(Token {
            text: slice.to_vec(),
            kind: current,
        });
    }
    out
}

fn kind_of(c: char) -> Kind {
    if c.is_ascii_digit() || c == ':' {
        Kind::Number
    } else if c.is_ascii_alphabetic() {
        Kind::Word
    } else {
        Kind::Other
    }
}

#[cfg(test)]
mod tests {
    use crate::chars::text_of;

    use super::{Kind, Token, tokenize};

    fn tok(s: &str, kind: Kind) -> Token {
        Token {
            text: text_of(s),
            kind,
        }
    }

    #[test]
    fn splits_runs_by_kind() {
        assert_eq!(tokenize(&[]), Vec::new());
        assert_eq!(
            tokenize(&text_of("June 12-14, 2021 13:45pm")),
            vec![
                tok("June", Kind::Word),
                tok(" ", Kind::Other),
                tok("12", Kind::Number),
                tok("-", Kind::Other),
                tok("14", Kind::Number),
                tok(", ", Kind::Other),
                tok("2021", Kind::Number),
                tok(" ", Kind::Other),
                tok("13:45", Kind::Number),
                tok("pm", Kind::Word),
            ]
        );
        assert_eq!(
            tokenize(&text_of("é12:34")),
            vec![tok("é", Kind::Other), tok("12:34", Kind::Number)]
        );
    }
}
