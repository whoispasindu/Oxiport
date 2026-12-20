//! Indefinite articles (`a`/`an`) and zero-quantified `no`.

use crate::engine::{Answer, Count, Declined, Engine, plain};
use crate::recase::partition_word;
use crate::word::starts_any;

const ABBREV_BLOCKED_VOWEL_PREFIXES: &[&str] = &[
    "F", "FL", "FR", "H", "L", "M", "MN", "N", "R", "RH", "S", "SC", "SH", "SK", "SL", "SM", "SN",
    "SP", "ST", "SV", "SW", "X", "XYL",
];

const AN_PREFIXES: &[&str] = &["euler", "heir", "honest", "honor", "honou", "mpeg"];
const A_PREFIXES: &[&str] = &["eu", "ew", "ukr", "unabomber", "unanimous", "us"];
const A_WORD_PREFIXES: &[&str] = &["once", "one", "onetime"];
const Y_CONS_PREFIXES: &[&str] = &[
    "bl", "bo", "br", "cle", "cla", "fere", "gg", "pi", "po", "ps", "rou", "tt",
];

fn word_boundary(lower: &str, pos: usize) -> bool {
    lower
        .as_bytes()
        .get(pos)
        .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'))
}

fn is_ordinal(lower: &str, letters: &[u8]) -> bool {
    lower
        .as_bytes()
        .first()
        .is_some_and(|c| letters.contains(c))
        && starts_any(lower.get(1..).unwrap_or(""), &["th", "-th"])
}

fn is_a_abbrev(word: &str) -> bool {
    let b = word.as_bytes();
    let Some(&[first, second]) = b.first_chunk::<2>() else {
        return false;
    };
    if !b"FHLMNRSX".contains(&first) || !second.is_ascii_uppercase() {
        return false;
    }
    if starts_any(word, &["FJO", "RYE", "RYO", "SQU"])
        || (b.len() >= 3 && b"HLMNS".contains(&first) && second == b'Y')
    {
        return false;
    }
    !ABBREV_BLOCKED_VOWEL_PREFIXES.iter().any(|&prefix| {
        word.strip_prefix(prefix)
            .and_then(|rest| rest.as_bytes().first())
            .is_some_and(|c| b"AEIOU".contains(c))
    })
}

fn is_u_consonant(word: &str, lower: &str) -> bool {
    let lb = lower.as_bytes();
    starts_any(lower, A_PREFIXES)
        || A_WORD_PREFIXES
            .iter()
            .any(|&p| lower.starts_with(p) && word_boundary(lower, p.len()))
        || (lower.starts_with("uni")
            && (lower.get(3..5) == Some("mo") || lb.get(3).is_some_and(|c| !b"nmd".contains(c))))
        || lb.first_chunk::<3>().is_some_and(|&[a, b, c]| {
            a == b'u' && b"bcfghjkqrst".contains(&b) && b"aeiou".contains(&c)
        })
        || starts_any(word, &["UN", "UK"])
}

fn choose_article(word: &str) -> &'static str {
    let lower = word.to_ascii_lowercase();
    let lb = lower.as_bytes();
    if is_ordinal(&lower, b"bcdgjkpqtuvwyz") {
        return "a";
    }
    if is_ordinal(&lower, b"aefhilmnorsx") {
        return "an";
    }
    if starts_any(&lower, AN_PREFIXES) || (lower.starts_with("hour") && !lower.starts_with("houri"))
    {
        return "an";
    }
    if let &[ch] = lb {
        if b"aefhilmnorsx".contains(&ch) {
            return "an";
        }
        if b"bcdgjkpqtuvwyz".contains(&ch) {
            return "a";
        }
    }
    if is_a_abbrev(word) {
        return "an";
    }
    if let Some(&[first, second]) = lb.first_chunk::<2>()
        && matches!(second, b'.' | b'-')
    {
        if b"aefhilmnorsx".contains(&first) {
            return "an";
        }
        if first.is_ascii_lowercase() {
            return "a";
        }
    }
    if lb.first().is_some_and(|c| !b"aeiouy".contains(c)) || is_u_consonant(word, &lower) {
        return "a";
    }
    if lb.first().is_some_and(|c| b"aeiou".contains(c))
        || lower
            .strip_prefix('y')
            .is_some_and(|rest| starts_any(rest, Y_CONS_PREFIXES))
    {
        return "an";
    }
    "a"
}

impl Engine {
    /// Returns `text` preceded by its indefinite article (or `shown` if count is not one).
    pub fn article(&self, text: &str, count: Count, shown: &str) -> Answer<String> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, trimmed, post) = partition_word(text)?;
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        if (trimmed.eq_ignore_ascii_case("a") || trimmed.eq_ignore_ascii_case("an"))
            && !post.is_empty()
        {
            return Err(Declined);
        }
        let word = ["a ", "an "]
            .into_iter()
            .find_map(|p| {
                trimmed
                    .get(..p.len())
                    .filter(|s| s.eq_ignore_ascii_case(p))
                    .and_then(|_| trimmed.get(p.len()..))
                    .map(|rest| rest.trim_start_matches(' '))
            })
            .unwrap_or(trimmed);
        let result = self.indef_article(word, count, shown);
        Ok(format!("{pre}{result}{post}"))
    }

    fn indef_article(&self, word: &str, count: Count, shown: &str) -> String {
        if self.resolve_count(count) != Count::One {
            return format!("{shown} {word}");
        }
        if let Some(value) = self.ud_match(word, &self.articles) {
            return format!("{value} {word}");
        }
        format!("{} {word}", choose_article(word))
    }

    /// Returns `no` (for zero) or `shown` followed by the appropriately pluralized `text`.
    pub fn no(&self, text: &str, count: Count, zero: bool, shown: &str) -> Answer<String> {
        if !plain(text) {
            return Err(Declined);
        }
        let (pre, word, post) = partition_word(text)?;
        let (prefix, eff_count) = if zero {
            (
                "no",
                if self.modes.zero {
                    Count::One
                } else {
                    Count::Many
                },
            )
        } else {
            (shown, count)
        };
        let plural = self.plural(word, eff_count, zero)?;
        Ok(format!("{pre}{prefix} {plural}{post}"))
    }
}
