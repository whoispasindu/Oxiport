//! Normalized locale dictionary and token splitter.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use pyo3::prelude::*;

use crate::chars::{Chars, Text, fold_char, string_of};
use crate::pattern::Pattern;
use crate::rule;
use crate::stop::{Step, Stop};

/// Plain dictionary data extracted from Python's `NormalizedDictionary`.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct WordData {
    /// Final `_dictionary` items in order.
    pub entries: Vec<(String, Option<String>)>,
    /// All known meanings per normalized word.
    pub meanings: Vec<(String, Vec<String>)>,
    /// Month translation tokens.
    pub months: Vec<String>,
    /// Weekday-month conflict tokens mapped to their weekday meaning.
    pub conflicts: Vec<(String, String)>,
    /// Relative expression regex fragments.
    pub relative: Vec<String>,
    /// Whether word boundaries are omitted between tokens.
    pub no_word_spacing: bool,
}

/// Normalized dictionary and tokenizer for a locale.
pub struct Words {
    entries: HashMap<String, Option<String>>,
    meanings: HashMap<String, Vec<String>>,
    months: HashSet<String>,
    conflicts: HashMap<String, String>,
    buckets: HashMap<char, Vec<Text>>,
    split_relative: Pattern,
    match_relative: Pattern,
    no_word_spacing: bool,
}

pub(crate) fn is_always_keep(token: &[char]) -> bool {
    matches!(token, ['+' | ':' | '.' | ' ' | '-' | '/'])
}

fn is_boundary(chars: &Chars, c: char) -> bool {
    !chars.is_word(c) || c == '_' || chars.is_digit(c)
}

fn is_number_token(chars: &Chars, token: &[char]) -> bool {
    !token.is_empty() && token.iter().all(|&c| chars.is_number(c))
}

fn is_ordinal_suffix(token: &[char]) -> bool {
    matches!(token, ['s', 't'] | ['n', 'd'] | ['r', 'd'] | ['t', 'h'])
}

fn should_capture(chars: &Chars, token: &[char], keep_formatting: bool) -> bool {
    keep_formatting || is_always_keep(token) || token.iter().any(|&c| chars.is_word(c) && c != '_')
}

fn build_buckets(entries: &[(String, Option<String>)]) -> Option<HashMap<char, Vec<Text>>> {
    let mut buckets: HashMap<char, Vec<Text>> = HashMap::new();
    buckets.entry('t').or_default().push(vec!['t']);
    for (word, _) in entries {
        if word.is_empty() {
            return None;
        }
        let folded: Text = word.chars().map(fold_char).collect();
        let first = *folded.first()?;
        buckets.entry(first).or_default().push(folded);
    }
    for list in buckets.values_mut() {
        list.sort_by_key(|word| Reverse(word.len()));
        list.dedup();
    }
    Some(buckets)
}

fn build_relative_patterns(
    relative: &[String],
    no_word_spacing: bool,
) -> Option<(Pattern, Pattern)> {
    let mut cleaned: Vec<String> = relative
        .iter()
        .map(|s| s.chars().filter(|&c| c != '(' && c != ')').collect())
        .collect();
    cleaned.sort_by_key(|word| Reverse(word.chars().count()));
    let group = cleaned.join("|");
    let split_src = if no_word_spacing {
        format!(r"(?!(?<=\d)\d)({group})")
    } else {
        format!(r"(?<=(?:\A|\W|_))({group})(?=(?:\Z|\W|_))")
    };
    let match_src = format!("^({group})$");
    let split_relative = Pattern::new(&split_src, true)?;
    let match_relative = Pattern::new(&match_src, true)?;
    Some((split_relative, match_relative))
}

fn split_by_numerals(chars: &Chars, text: &[char], keep_formatting: bool) -> Vec<Text> {
    let mut out = Vec::new();
    let mut last_end = 0;
    let mut i = 0;
    while let Some(&c) = text.get(i) {
        if chars.is_digit(c) {
            if let Some(piece) = text.get(last_end..i)
                && should_capture(chars, piece, keep_formatting)
            {
                out.push(piece.to_vec());
            }
            let start = i;
            i += 1;
            while text.get(i).is_some_and(|&d| chars.is_digit(d)) {
                i += 1;
            }
            if let Some(digits) = text.get(start..i)
                && should_capture(chars, digits, keep_formatting)
            {
                out.push(digits.to_vec());
            }
            last_end = i;
        } else {
            i += 1;
        }
    }
    if let Some(tail) = text.get(last_end..)
        && should_capture(chars, tail, keep_formatting)
    {
        out.push(tail.to_vec());
    }
    out
}

fn push_filtered_ordinals(chars: &Chars, splitted: &mut Vec<Text>, curr: Vec<Text>) {
    for token in curr {
        if splitted
            .last()
            .is_some_and(|prev| is_number_token(chars, prev))
            && is_ordinal_suffix(&token)
        {
            continue;
        }
        splitted.push(token);
    }
}

impl Words {
    /// Builds a dictionary from plain normalized data, returning `None` if a
    /// word is empty or a relative pattern is unsupported.
    pub fn new(data: WordData) -> Option<Words> {
        let buckets = build_buckets(&data.entries)?;
        let (split_relative, match_relative) =
            build_relative_patterns(&data.relative, data.no_word_spacing)?;
        let mut entries: HashMap<String, Option<String>> = data.entries.into_iter().collect();
        entries.insert("t".to_owned(), None);
        Some(Words {
            entries,
            meanings: data.meanings.into_iter().collect(),
            months: data.months.into_iter().collect(),
            conflicts: data.conflicts.into_iter().collect(),
            buckets,
            split_relative,
            match_relative,
            no_word_spacing: data.no_word_spacing,
        })
    }

    /// Splits `text` using relative patterns, known words, and numeral runs.
    pub fn split(&self, chars: &Chars, text: &[char], keep_formatting: bool) -> Step<Vec<Text>> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let spans = rule::split(&self.split_relative, chars, text)?;
        let mut out = Vec::new();
        for (start, end) in spans {
            let Some(piece) = text.get(start..end) else {
                return Err(Stop::Decline);
            };
            if self.match_relative.match_at(chars, piece, 0)?.is_some() {
                if !piece.is_empty() {
                    out.push(piece.to_vec());
                }
            } else {
                let sub = self.split_by_known_words(chars, piece, keep_formatting);
                out.extend(sub.into_iter().filter(|tok| !tok.is_empty()));
            }
        }
        Ok(out)
    }

    /// Reports whether `tokens` are all valid for this dictionary and not only
    /// kept formatting tokens.
    pub fn are_valid(&self, chars: &Chars, tokens: &[Text]) -> Step<bool> {
        if tokens.iter().all(|tok| is_always_keep(tok)) {
            return Ok(false);
        }
        for token in tokens {
            if is_number_token(chars, token) || self.entries.contains_key(&string_of(token)) {
                continue;
            }
            if self.match_relative.match_at(chars, token, 0)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Looks up `word`, returning `None` if unknown or `Some(None)` for skip
    /// words (including `"t"`).
    pub fn lookup(&self, word: &str) -> Option<Option<&str>> {
        self.entries.get(word).map(Option::as_deref)
    }

    /// Returns all meanings of `word`, starting with its default dictionary
    /// translation, or empty if unknown or a skip word.
    pub fn meanings(&self, word: &str) -> Vec<&str> {
        let Some(Some(default)) = self.lookup(word) else {
            return Vec::new();
        };
        let mut out = vec![default];
        if let Some(list) = self.meanings.get(word) {
            for item in list {
                if item != default {
                    out.push(item.as_str());
                }
            }
        }
        out
    }

    /// Returns the weekday meaning of a weekday-month conflict token.
    pub fn conflict(&self, word: &str) -> Option<&str> {
        self.conflicts.get(word).map(String::as_str)
    }

    /// Reports whether `word` names a month and cannot also name a weekday.
    pub fn is_unambiguous_month(&self, word: &str) -> bool {
        self.months.contains(word) && !self.conflicts.contains_key(word)
    }

    fn find_known_word(&self, chars: &Chars, text: &[char], pos: usize) -> Option<(usize, usize)> {
        for i in pos..text.len() {
            if !self.no_word_spacing
                && i > pos
                && !text.get(i - 1).is_some_and(|&c| is_boundary(chars, c))
            {
                continue;
            }
            let Some(&ch) = text.get(i) else {
                break;
            };
            let Some(candidates) = self.buckets.get(&chars.fold(ch)) else {
                continue;
            };
            for word in candidates {
                let Some(end) = i.checked_add(word.len()) else {
                    continue;
                };
                let Some(slice) = text.get(i..end) else {
                    continue;
                };
                if !self.no_word_spacing
                    && let Some(&after) = text.get(end)
                    && !is_boundary(chars, after)
                {
                    continue;
                }
                if slice
                    .iter()
                    .skip(1)
                    .zip(word.iter().skip(1))
                    .all(|(&s, &w)| chars.fold(s) == w)
                {
                    return Some((i, end));
                }
            }
        }
        None
    }

    fn split_by_known_words(
        &self,
        chars: &Chars,
        text: &[char],
        keep_formatting: bool,
    ) -> Vec<Text> {
        let mut splitted = Vec::new();
        let mut pos = 0;
        let end = text.len();
        while pos < end {
            let mut curr = Vec::new();
            if let Some((start, hit_end)) = self.find_known_word(chars, text, pos) {
                if let Some(unparsed) = text.get(pos..start)
                    && !unparsed.is_empty()
                    && should_capture(chars, unparsed, keep_formatting)
                {
                    curr.extend(split_by_numerals(chars, unparsed, keep_formatting));
                }
                if let Some(known) = text.get(start..hit_end)
                    && should_capture(chars, known, keep_formatting)
                {
                    curr.push(known.to_vec());
                }
                pos = if hit_end > pos { hit_end } else { end };
            } else {
                if let Some(rest) = text.get(pos..)
                    && should_capture(chars, rest, keep_formatting)
                {
                    curr.extend(split_by_numerals(chars, rest, keep_formatting));
                }
                pos = end;
            }
            push_filtered_ordinals(chars, &mut splitted, curr);
        }
        splitted
    }
}

#[cfg(test)]
mod tests {
    use super::{WordData, Words};
    use crate::chars::{Chars, string_of, text_of};

    fn sample_data() -> WordData {
        WordData {
            entries: vec![
                ("march".to_owned(), Some("march".to_owned())),
                ("mar".to_owned(), Some("march".to_owned())),
                ("may".to_owned(), Some("may".to_owned())),
                ("st".to_owned(), None),
                ("th".to_owned(), None),
                (" ".to_owned(), Some(" ".to_owned())),
                ("-".to_owned(), Some("-".to_owned())),
                (":".to_owned(), Some(":".to_owned())),
            ],
            meanings: vec![(
                "mar".to_owned(),
                vec!["tuesday".to_owned(), "march".to_owned()],
            )],
            months: vec!["march".to_owned(), "mar".to_owned(), "may".to_owned()],
            conflicts: vec![("mar".to_owned(), "tuesday".to_owned())],
            relative: vec![r"(\d+) days ago".to_owned()],
            no_word_spacing: false,
        }
    }

    fn as_strings(tokens: Option<Vec<Vec<char>>>) -> Option<Vec<String>> {
        tokens.map(|list| list.iter().map(|t| string_of(t)).collect())
    }

    #[test]
    fn lookup_meanings_and_conflicts() {
        let words = Words::new(sample_data());
        assert!(words.is_some());
        let Some(words) = words else {
            return;
        };
        assert_eq!(words.lookup("t"), Some(None));
        assert_eq!(words.lookup("st"), Some(None));
        assert_eq!(words.lookup("march"), Some(Some("march")));
        assert_eq!(words.lookup("unknown"), None);
        assert_eq!(words.meanings("mar"), vec!["march", "tuesday"]);
        assert!(words.meanings("t").is_empty());
        assert_eq!(words.conflict("mar"), Some("tuesday"));
        assert!(words.is_unambiguous_month("may"));
        assert!(!words.is_unambiguous_month("mar"));
    }

    #[test]
    fn rejects_empty_word() {
        let mut data = sample_data();
        data.entries.push((String::new(), None));
        assert!(Words::new(data).is_none());
    }

    #[test]
    fn splits_words_ordinals_and_relative() {
        let chars = Chars::ascii();
        let words = Words::new(sample_data());
        assert!(words.is_some());
        let Some(words) = words else {
            return;
        };
        assert_eq!(
            as_strings(words.split(&chars, &text_of("21st march"), false).ok()),
            Some(vec!["21".to_owned(), " ".to_owned(), "march".to_owned()])
        );
        assert_eq!(
            as_strings(words.split(&chars, &text_of("12th"), true).ok()),
            Some(vec!["12".to_owned(), "th".to_owned()])
        );
        assert_eq!(
            as_strings(words.split(&chars, &text_of("3 days ago"), false).ok()),
            Some(vec!["3 days ago".to_owned()])
        );
        assert_eq!(
            as_strings(
                words
                    .split(&chars, &text_of("2020-01-02t12:30"), false)
                    .ok()
            ),
            Some(vec![
                "2020".to_owned(),
                "-".to_owned(),
                "01".to_owned(),
                "-".to_owned(),
                "02".to_owned(),
                "t".to_owned(),
                "12".to_owned(),
                ":".to_owned(),
                "30".to_owned(),
            ])
        );
    }

    #[test]
    fn validates_tokens_and_empty_relative() {
        let chars = Chars::ascii();
        let mut data = sample_data();
        data.relative.clear();
        let words = Words::new(data);
        assert!(words.is_some());
        let Some(words) = words else {
            return;
        };
        assert_eq!(
            as_strings(words.split(&chars, &text_of("may, 5"), false).ok()),
            Some(vec!["may".to_owned(), " ".to_owned(), "5".to_owned()])
        );
        assert_eq!(
            words.are_valid(&chars, &[text_of(" "), text_of("-")]).ok(),
            Some(false)
        );
        assert_eq!(
            words
                .are_valid(&chars, &[text_of("may"), text_of(" "), text_of("5")])
                .ok(),
            Some(true)
        );
        assert_eq!(words.are_valid(&chars, &[text_of("foo")]).ok(), Some(false));
    }
}
