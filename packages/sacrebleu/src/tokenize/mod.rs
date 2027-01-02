//! Tokenizers implemented in Rust.

pub mod tercom;
pub mod western;

pub use tercom::{TerTokOpts, tokenize_tercom};
pub use western::{tokenize_13a, tokenize_re};

/// Which tokenizer a BLEU instance uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    None,
    Char,
    Re,
    T13a,
    Python,
}

/// Which tokenizer configuration a TER instance uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerTok {
    Rust(TerTokOpts),
    Asian(TerTokOpts),
    Custom,
}

impl TerTok {
    /// Returns the Rust options when `TercomTokenizer` runs without `asian_support`.
    pub fn rust_opts(self) -> Option<TerTokOpts> {
        match self {
            Self::Rust(opts) => Some(opts),
            Self::Asian(_) | Self::Custom => None,
        }
    }
}

/// Separates every character with a space, matching `TokenizerChar`.
pub fn tokenize_char(line: &str) -> String {
    let mut out = String::with_capacity(line.len().saturating_mul(2));
    let mut chars = line.chars();
    if let Some(first) = chars.next() {
        out.push(first);
        for c in chars {
            out.push(' ');
            out.push(c);
        }
    }
    out
}

/// Applies one of the built-in BLEU tokenizers to an already right-stripped line.
pub fn apply_bleu(kind: TokKind, line: &str) -> String {
    match kind {
        TokKind::None => line.to_owned(),
        TokKind::Char => tokenize_char(line),
        TokKind::Re => tokenize_re(line),
        TokKind::T13a => tokenize_13a(line),
        TokKind::Python => line.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_chars() {
        assert_eq!(tokenize_char(""), "");
        assert_eq!(tokenize_char("a"), "a");
        assert_eq!(tokenize_char("a b"), "a   b");
        assert_eq!(tokenize_char("日本語"), "日 本 語");
    }
}
