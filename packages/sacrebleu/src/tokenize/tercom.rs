//! Port of `TercomTokenizer` without `asian_support`.

use std::borrow::Cow;

use crate::space::collapse_spaces;
use crate::tokenize::western::{
    pass_digit_dash, pass_non_digit_punct, pass_punct, pass_punct_non_digit,
};

/// Options of a `TercomTokenizer` handled in Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerTokOpts {
    pub normalized: bool,
    pub no_punct: bool,
    pub case_sensitive: bool,
}

fn normalize_general_and_western(sent: &str) -> String {
    let mut buf = Cow::Borrowed(sent);
    if buf.contains("\n-") {
        buf = Cow::Owned(buf.replace("\n-", ""));
    }
    if buf.contains('\n') {
        buf = Cow::Owned(buf.replace('\n', " "));
    }
    if buf.contains('&') {
        for (entity, repl) in [
            ("&quot;", "\""),
            ("&amp;", "&"),
            ("&lt;", "<"),
            ("&gt;", ">"),
        ] {
            if buf.contains(entity) {
                buf = Cow::Owned(buf.replace(entity, repl));
            }
        }
    }
    let mut padded = String::with_capacity(buf.len().saturating_add(2));
    padded.push(' ');
    padded.push_str(&buf);
    padded.push(' ');
    let mut step = pass_punct(&padded);
    if step.contains("'s ") {
        step = step.replace("'s ", " 's ");
    }
    if let Some(prefix) = step.strip_suffix("'s") {
        step = format!("{prefix} 's");
    }
    let step = pass_non_digit_punct(&step);
    let step = pass_punct_non_digit(&step);
    pass_digit_dash(&step)
}

fn remove_punct(sent: &str) -> String {
    let mut out = String::with_capacity(sent.len());
    let mut start = 0;
    for (i, b) in sent.bytes().enumerate() {
        if matches!(
            b,
            b'.' | b',' | b'?' | b':' | b';' | b'!' | b'"' | b'(' | b')'
        ) {
            if let Some(chunk) = sent.get(start..i) {
                out.push_str(chunk);
            }
            start = i + 1;
        }
    }
    if let Some(tail) = sent.get(start..) {
        out.push_str(tail);
    }
    out
}

/// Tokenizes one sentence as `TercomTokenizer` when `asian_support` is false.
/// Non-ASCII text must already be lowercased when `case_sensitive` is false.
pub fn tokenize_tercom(sent: &str, opts: TerTokOpts) -> String {
    if sent.is_empty() {
        return String::new();
    }
    let mut buf = if !opts.case_sensitive && sent.is_ascii() {
        Cow::Owned(sent.to_ascii_lowercase())
    } else {
        Cow::Borrowed(sent)
    };
    if opts.normalized {
        buf = Cow::Owned(normalize_general_and_western(&buf));
    }
    if opts.no_punct {
        buf = Cow::Owned(remove_punct(&buf));
    }
    collapse_spaces(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_tercom_cases() {
        let base = TerTokOpts {
            normalized: false,
            no_punct: false,
            case_sensitive: false,
        };
        assert_eq!(tokenize_tercom("A B C D.", base), "a b c d.");
        assert_eq!(tokenize_tercom("", base), "");

        let no_punct = TerTokOpts {
            no_punct: true,
            ..base
        };
        assert_eq!(tokenize_tercom("A ; B ) C : D.", no_punct), "a b c d");

        let norm = TerTokOpts {
            normalized: true,
            ..base
        };
        assert_eq!(tokenize_tercom("a b (c) d.", norm), "a b ( c ) d .");
        assert_eq!(tokenize_tercom("Jim's car.", norm), "jim 's car .");
        assert_eq!(tokenize_tercom("4.2", norm), "4.2");

        let both = TerTokOpts {
            normalized: true,
            no_punct: true,
            case_sensitive: false,
        };
        let once = tokenize_tercom("Jim's. car", both);
        assert_eq!(once, "jim's car");
        assert_eq!(tokenize_tercom(&once, both), "jim 's car");
    }
}
