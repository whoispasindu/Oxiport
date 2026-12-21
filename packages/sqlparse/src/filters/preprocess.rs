//! Changes to single tokens, before statements are split.

use crate::chars::is_space;
use crate::kind::Kind;
use crate::lex::Token;
use crate::stop::Stop;
use crate::tree::MOST_ADDED;

/// How to write a word.
#[derive(Clone, Copy, Debug)]
pub enum Case {
    Upper,
    Lower,
    Capitalize,
}

impl Case {
    fn write(self, value: &str, out: &mut String) {
        let start = out.len();
        out.push_str(value);
        let Some(word) = out.get_mut(start..) else {
            return;
        };
        match self {
            Self::Upper => word.make_ascii_uppercase(),
            Self::Lower => word.make_ascii_lowercase(),
            Self::Capitalize => {
                word.make_ascii_lowercase();
                if let Some(first) = word.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
            }
        }
    }
}

/// `keyword_case`, `identifier_case`, `truncate_strings` and `truncate_char`.
#[derive(Default)]
pub struct Preprocess {
    pub keywords: Option<Case>,
    pub names: Option<Case>,
    pub longest_string: Option<(usize, String)>,
}

impl Preprocess {
    /// Whether there is nothing to do.
    pub fn is_empty(&self) -> bool {
        self.keywords.is_none() && self.names.is_none() && self.longest_string.is_none()
    }

    /// Change the tokens of a text. The new tokens point to the new text.
    pub fn apply(&self, text: &str, tokens: &mut [Token]) -> Result<String, Stop> {
        let mut out = String::with_capacity(text.len());
        for token in tokens {
            let value = text.get(token.start..token.end).unwrap_or_default();
            token.start = out.len();
            self.write(token.kind, value, &mut out)?;
            if out.len() > text.len() + MOST_ADDED {
                return Err(Stop::Decline);
            }
            token.end = out.len();
        }
        Ok(out)
    }

    fn write(&self, kind: Kind, value: &str, out: &mut String) -> Result<(), Stop> {
        match (kind, self.keywords, self.names, &self.longest_string) {
            (_, Some(case), _, _) if kind.is_keyword() => case.write(value, out),
            (Kind::Name | Kind::Symbol, _, Some(case), _)
                if !value.trim_start_matches(is_space).starts_with('"') =>
            {
                if !value.is_ascii() {
                    return Err(Stop::Decline);
                }
                case.write(value, out);
            }
            (Kind::Single, _, _, Some((width, end))) => truncate(value, *width, end, out),
            _ => out.push_str(value),
        }
        Ok(())
    }
}

fn truncate(value: &str, width: usize, end: &str, out: &mut String) {
    let quote = if value.starts_with("''") { "''" } else { "'" };
    let inner = value
        .get(quote.len()..value.len().saturating_sub(quote.len()))
        .unwrap_or_default();
    match inner.char_indices().nth(width) {
        Some((cut, _)) => {
            let inner = inner.get(..cut).unwrap_or_default();
            out.extend([quote, inner, end, quote]);
        }
        None => out.push_str(value),
    }
}
