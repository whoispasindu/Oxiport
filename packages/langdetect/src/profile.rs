//! Reads a language profile of the usual shape. Anything else is left to Python's `json`.

use std::borrow::Cow;
use std::str::Chars;

/// The largest whole number that a `float` holds exactly.
const EXACT: i64 = 1 << 53;

/// What a profile file holds.
pub struct Profile<'a> {
    pub name: Cow<'a, str>,
    pub n_words: Vec<i64>,
    pub freq: Vec<(Cow<'a, str>, i64)>,
}

/// What is left of the text to read.
struct Reader<'a>(&'a str);

impl<'a> Reader<'a> {
    fn skip_space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t', '\n', '\r']);
    }

    fn eat(&mut self, mark: char) -> bool {
        self.skip_space();
        let rest = self.0.strip_prefix(mark);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    fn expect(&mut self, mark: char) -> Option<()> {
        self.eat(mark).then_some(())
    }

    fn string(&mut self) -> Option<Cow<'a, str>> {
        self.expect('"')?;
        let end = self.0.find(|c: char| c == '"' || c == '\\' || c < ' ')?;
        let (plain, rest) = self.0.split_at_checked(end)?;
        if let Some(rest) = rest.strip_prefix('"') {
            self.0 = rest;
            return Some(Cow::Borrowed(plain));
        }
        let mut text = plain.to_owned();
        let mut rest = rest.chars();
        loop {
            match rest.next()? {
                '"' => break,
                '\\' => text.push(escape(&mut rest)?),
                c if c < ' ' => return None,
                c => text.push(c),
            }
        }
        self.0 = rest.as_str();
        Some(Cow::Owned(text))
    }

    fn integer(&mut self) -> Option<i64> {
        self.skip_space();
        let sign = usize::from(self.0.starts_with('-'));
        let digits = self.0.get(sign..)?;
        let count = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        let (number, rest) = self.0.split_at_checked(sign + count)?;
        let is_padded = count > 1 && digits.starts_with('0');
        if is_padded || rest.starts_with(['.', 'e', 'E']) {
            return None;
        }
        self.0 = rest;
        number.parse().ok().filter(|n| (-EXACT..=EXACT).contains(n))
    }

    /// The items between two marks, separated by commas.
    fn list(
        &mut self,
        open: char,
        close: char,
        mut item: impl FnMut(&mut Self) -> Option<()>,
    ) -> Option<()> {
        self.expect(open)?;
        if self.eat(close) {
            return Some(());
        }
        loop {
            item(self)?;
            if !self.eat(',') {
                return self.expect(close);
            }
        }
    }
}

fn hex(rest: &mut Chars<'_>) -> Option<u32> {
    (0..4).try_fold(0, |value, _| Some(value * 16 + rest.next()?.to_digit(16)?))
}

/// The character after a backslash. Half a surrogate pair on its own is left to Python.
fn escape(rest: &mut Chars<'_>) -> Option<char> {
    Some(match rest.next()? {
        c @ ('"' | '\\' | '/') => c,
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'u' => {
            let first = hex(rest)?;
            if !(0xD800..0xDC00).contains(&first) {
                return char::from_u32(first);
            }
            if rest.next()? != '\\' || rest.next()? != 'u' {
                return None;
            }
            let second = hex(rest)?.checked_sub(0xDC00).filter(|n| *n < 0x400)?;
            char::from_u32(0x10000 + ((first - 0xD800) << 10) + second)?
        }
        _ => return None,
    })
}

/// The profile in `text`, if it has exactly the keys `freq`, `n_words` and `name`.
pub fn parse(text: &str) -> Option<Profile<'_>> {
    let mut reader = Reader(text);
    let (mut name, mut n_words, mut freq) = (None, None, None);
    reader.list('{', '}', |reader| {
        let key = reader.string()?;
        reader.expect(':')?;
        match key.as_ref() {
            "name" if name.is_none() => name = Some(reader.string()?),
            "n_words" if n_words.is_none() => {
                let mut counts = Vec::new();
                reader.list('[', ']', |reader| {
                    counts.push(reader.integer()?);
                    Some(())
                })?;
                n_words = Some(counts);
            }
            "freq" if freq.is_none() => {
                let mut words = Vec::new();
                reader.list('{', '}', |reader| {
                    let word = reader.string()?;
                    reader.expect(':')?;
                    words.push((word, reader.integer()?));
                    Some(())
                })?;
                freq = Some(words);
            }
            _ => return None,
        }
        Some(())
    })?;
    reader.skip_space();
    reader.0.is_empty().then_some(())?;
    Some(Profile {
        name: name?,
        n_words: n_words?,
        freq: freq?,
    })
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_the_usual_shape_only() {
        let read = parse(r#" {"freq":{"a\u00e9\ud83d\ude00":3},"n_words":[1,2,3],"name":"x"} "#);
        let read = read.map(|p| (p.name.into_owned(), p.n_words, p.freq.len()));
        assert_eq!(read, Some(("x".to_owned(), vec![1, 2, 3], 1)));
        for text in [
            r#"{"freq":{},"n_words":[],"name":"x","more":1}"#,
            r#"{"freq":{"a":1.5},"n_words":[],"name":"x"}"#,
            r#"{"freq":{"a":01},"n_words":[],"name":"x"}"#,
            r#"{"freq":{},"n_words":[],"name":"\ud800"}"#,
            r#"{"freq":{},"n_words":[1,],"name":"x"}"#,
            r#"{"freq":{},"n_words":[]}"#,
            r#"{"freq":{},"n_words":[],"name":"x"}x"#,
        ] {
            assert!(parse(text).is_none(), "{text}");
        }
    }
}
