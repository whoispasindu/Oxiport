//! Keywords of one or more words that have a rule of their own, such as `LEFT OUTER JOIN`.

use super::source::Source;
use crate::chars::{is_decimal, is_space, is_word};
use crate::kind::Kind;

const LONGEST: usize = 15;

/// A word in upper case. Anything that is too long or not ASCII becomes empty.
struct Upper([u8; LONGEST], usize);

impl Upper {
    fn new(word: &str) -> Self {
        let mut upper = [0; LONGEST];
        match upper.get_mut(..word.len()) {
            Some(space) if word.is_ascii() => {
                space.copy_from_slice(word.as_bytes());
                space.make_ascii_uppercase();
                Self(upper, word.len())
            }
            _ => Self(upper, 0),
        }
    }

    fn as_str(&self) -> &str {
        let word = self.0.get(..self.1).unwrap_or_default();
        std::str::from_utf8(word).unwrap_or_default()
    }
}

/// The phrase that starts with `word`, which ends at `end`.
pub fn phrase(source: Source<'_>, word: &str, end: usize) -> Option<(usize, Kind)> {
    let first = Upper::new(word);
    let next = |wanted: &[&str]| follow(source, end, wanted);
    let keyword = |end: Option<usize>| end.map(|end| (end, Kind::Keyword));
    match first.as_str() {
        "JOIN" => keyword(Some(end)),
        "LEFT" | "RIGHT" | "FULL" => {
            let middle = next(&["INNER", "OUTER", "STRAIGHT"]).unwrap_or(end);
            keyword(follow(source, middle, &["JOIN"]))
        }
        "INNER" | "OUTER" | "STRAIGHT" | "CROSS" | "NATURAL" => keyword(next(&["JOIN"])),
        "END" => {
            let long = next(&["IF", "LOOP", "WHILE", "FOR", "CASE"]);
            keyword(long.or(Some(end)))
        }
        "IF" => keyword(follow(source, next(&["NOT"]).unwrap_or(end), &["EXISTS"])),
        "NOT" => keyword(next(&["NULL"])).or_else(|| comparison(source, end)),
        "LIKE" | "ILIKE" | "RLIKE" => Some((end, Kind::Comparison)),
        "REGEXP" => Some((next(&["BINARY"]).unwrap_or(end), Kind::Comparison)),
        "ASC" | "DESC" => {
            let long = next(&["NULLS"]).and_then(|end| follow(source, end, &["FIRST", "LAST"]));
            Some((long.unwrap_or(end), Kind::Order))
        }
        "NULLS" => next(&["FIRST", "LAST"]).map(|end| (end, Kind::Order)),
        "UNION" => keyword(next(&["ALL"])),
        "CREATE" => {
            let long = next(&["OR"]).and_then(|end| follow(source, end, &["REPLACE"]));
            Some((long.unwrap_or(end), Kind::Ddl))
        }
        "DOUBLE" => next(&["PRECISION"]).map(|end| (end, Kind::Builtin)),
        "GROUP" | "ORDER" => keyword(next(&["BY"])),
        "PRIMARY" => keyword(next(&["KEY"])),
        "HANDLER" => keyword(next(&["FOR"])),
        "GO" => keyword(go_count(source, end)),
        "LATERAL" => keyword(next(&["VIEW"]).and_then(|end| {
            let functions = [
                "EXPLODE",
                "INLINE",
                "PARSE_URL_TUPLE",
                "POSEXPLODE",
                "STACK",
            ];
            follow(source, end, &functions)
        })),
        "AT" => time_zone(source, end),
        "WITH" if source.byte(end) == Some(b'\'') => time_zone(source, end + 1),
        _ => None,
    }
}

/// The end of the next word if it is one of the wanted ones.
fn follow(source: Source<'_>, end: usize, wanted: &[&str]) -> Option<usize> {
    let start = source.run(end, is_space);
    let end = (start > end).then(|| source.run(start, is_word))?;
    let word = source.slice(start, end);
    wanted
        .iter()
        .any(|wanted| wanted.eq_ignore_ascii_case(word))
        .then_some(end)
}

fn comparison(source: Source<'_>, end: usize) -> Option<(usize, Kind)> {
    let end = follow(source, end, &["LIKE", "ILIKE", "RLIKE"]).or_else(|| {
        let end = follow(source, end, &["REGEXP"])?;
        Some(follow(source, end, &["BINARY"]).unwrap_or(end))
    });
    end.map(|end| (end, Kind::Comparison))
}

fn go_count(source: Source<'_>, end: usize) -> Option<usize> {
    let start = source.at(end).filter(|&ch| is_space(ch))?.len_utf8() + end;
    let end = source.run(start, is_decimal);
    (end > start && !source.at(end).is_some_and(is_word)).then_some(end)
}

fn time_zone(source: Source<'_>, end: usize) -> Option<(usize, Kind)> {
    let end = follow(source, end, &["TIME"])?;
    let end = follow(source, end, &["ZONE"])?;
    let quote = source.run(end, is_space);
    if quote == end || source.byte(quote) != Some(b'\'') {
        return None;
    }
    let length = source.rest(quote + 1).find('\'')?;
    (length > 0).then_some((quote + length + 2, Kind::TzCast))
}
