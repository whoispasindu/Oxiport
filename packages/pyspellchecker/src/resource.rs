//! Loading of the bundled, gzipped JSON word frequency lists.

use std::fmt;
use std::io::Read;

use flate2::read::GzDecoder;
use serde::Deserializer;
use serde::de::{DeserializeSeed, Error, MapAccess, Visitor};

/// Separates the words of [`Frequencies::words`].
pub const SEPARATOR: char = '\n';

/// Words and their counts in file order.
#[derive(Default)]
pub struct Frequencies {
    /// The words joined with [`SEPARATOR`].
    pub words: String,
    /// The count of each word.
    pub counts: Vec<u64>,
}

struct WordSeed<'a>(&'a mut String);

impl<'de> DeserializeSeed<'de> for WordSeed<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl Visitor<'_> for WordSeed<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a lowercase word")
    }

    fn visit_str<E: Error>(self, word: &str) -> Result<(), E> {
        if !word
            .chars()
            .all(|c| c != SEPARATOR && crate::is_lowercase(c))
        {
            return Err(E::custom("not a lowercase word"));
        }
        self.0.push_str(word);
        Ok(())
    }
}

struct FrequenciesVisitor;

impl<'de> Visitor<'de> for FrequenciesVisitor {
    type Value = Frequencies;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object of word counts")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut frequencies = Frequencies::default();
        while map
            .next_key_seed(WordSeed(&mut frequencies.words))?
            .is_some()
        {
            frequencies.words.push(SEPARATOR);
            frequencies.counts.push(map.next_value()?);
        }
        frequencies.words.pop();
        Ok(frequencies)
    }
}

/// Parses a gzipped JSON object of lowercase words and their counts.
///
/// Returns `None` when it is anything else.
pub fn parse(compressed: &[u8]) -> Option<Frequencies> {
    let mut json = Vec::new();
    GzDecoder::new(compressed).read_to_end(&mut json).ok()?;
    let mut deserializer = serde_json::Deserializer::from_slice(&json);
    let frequencies = deserializer.deserialize_map(FrequenciesVisitor).ok()?;
    deserializer.end().ok()?;
    Some(frequencies)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    fn parse_text(json: &str) -> Option<(String, Vec<u64>)> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(json.as_bytes()).unwrap();
        parse(&encoder.finish().unwrap()).map(|parsed| (parsed.words, parsed.counts))
    }

    #[test]
    fn parses_words_in_order() {
        let expected = Some(("b\n\u{e9}a\na".to_owned(), vec![2, 3, 1]));
        assert_eq!(parse_text(r#"{"b": 2, "\u00e9a": 3, "a": 1}"#), expected);
        assert_eq!(parse_text("{}"), Some((String::new(), vec![])));
    }

    #[test]
    fn rejects_everything_else() {
        for json in [
            r#"{"A": 1}"#,
            r#"{"a\nb": 1}"#,
            r#"{"a": -1}"#,
            r#"{"a": 1"#,
            "[]",
        ] {
            assert_eq!(parse_text(json), None, "{json}");
        }
    }
}
