//! Locale simplification, applicability check, and translation.

use pyo3::prelude::*;

use crate::chars::{Chars, Text, lower, string_of, text_of};
use crate::rule::Rule;
use crate::stop::{MAX_TEXT, Step, Stop};
use crate::words::{WordData, Words, is_always_keep};

const MAX_TRANSLATIONS: usize = 16;
const SPACE_TOKEN: &[char] = &[' '];

/// Plain locale data extracted from Python's `Locale`.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct LanguageData {
    /// Locale shortname, e.g. `"en"` or `"fr-CA"`.
    pub shortname: String,
    /// Locale default date order, if defined.
    pub date_order: Option<String>,
    /// Normalized dictionary data for this locale.
    pub words: WordData,
    /// Simplification `(pattern, replacement)` pairs with boundaries applied.
    pub simplifications: Vec<(String, String)>,
    /// Relative translation `(pattern, replacement)` pairs in order.
    pub relative: Vec<(String, String)>,
    /// Whether Russian compound ordinal processing applies.
    pub russian: bool,
    /// Whether Arabic and Persian yeh/kaf variants are unified.
    pub translates_letters: bool,
    /// Every character that occurs in this data.
    pub letters: String,
}

/// Compiled locale for fast applicability checks and translation.
pub struct Language {
    /// Locale default date order, if defined.
    pub date_order: Option<String>,
    /// Locale shortname.
    pub shortname: String,
    words: Words,
    simplifications: Vec<Rule>,
    relative: Vec<Rule>,
    russian: bool,
    translates_letters: bool,
}

fn reject_newlines(text: &[char]) -> Step<()> {
    if text.contains(&'\n') || text.contains(&'\r') {
        return Err(Stop::Decline);
    }
    Ok(())
}

fn translate_letters(text: &mut [char]) {
    for ch in text {
        match *ch {
            'ی' => *ch = 'ي',
            'ک' => *ch = 'ك',
            _ => {}
        }
    }
}

fn needs_lower(text: &[char]) -> bool {
    text.iter().any(|&c| {
        if c.is_ascii() {
            c.is_ascii_uppercase()
        } else {
            let mut low = c.to_lowercase();
            low.next() != Some(c) || low.next().is_some()
        }
    })
}

fn scan_russian_pair(chars: &Chars, text: &[char], start: usize) -> Option<(usize, usize, usize)> {
    if start > 0 && text.get(start - 1).is_some_and(|&c| chars.is_word(c)) {
        return None;
    }
    let mut d1_end = start;
    while text.get(d1_end).is_some_and(|&c| chars.is_digit(c)) {
        d1_end += 1;
    }
    if d1_end == start {
        return None;
    }
    let mut sp_end = d1_end;
    while text.get(sp_end).is_some_and(|&c| chars.is_space(c)) {
        sp_end += 1;
    }
    if sp_end == d1_end {
        return None;
    }
    let mut d2_end = sp_end;
    while text.get(d2_end).is_some_and(|&c| chars.is_digit(c)) {
        d2_end += 1;
    }
    if d2_end == sp_end || text.get(d2_end).is_some_and(|&c| chars.is_word(c)) {
        return None;
    }
    Some((d1_end, sp_end, d2_end))
}

fn try_russian_pair(chars: &Chars, first: &[char], second: &[char]) -> Option<[char; 2]> {
    let tens = match first {
        ['2', '0'] => '2',
        ['3', '0'] => '3',
        _ => return None,
    };
    let &[raw] = second else {
        return None;
    };
    if raw == '0' {
        return None;
    }
    let ones = if raw.is_ascii() {
        raw
    } else {
        let converted = chars.ascii_digits(&[raw]);
        let &[digit] = converted.as_slice() else {
            return None;
        };
        digit
    };
    match (tens, ones) {
        ('2', '0'..='9') => Some(['2', ones]),
        ('3', '0' | '1') => Some(['3', ones]),
        _ => None,
    }
}

fn process_russian_compound_ordinals(chars: &Chars, text: &[char]) -> Text {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while let Some(&c) = text.get(i) {
        if chars.is_digit(c)
            && let Some((d1_end, sp_end, d2_end)) = scan_russian_pair(chars, text, i)
            && let Some(first) = text.get(i..d1_end)
            && let Some(second) = text.get(sp_end..d2_end)
        {
            if let Some(pair) = try_russian_pair(chars, first, second) {
                out.extend_from_slice(&pair);
            } else if let Some(raw) = text.get(i..d2_end) {
                out.extend_from_slice(raw);
            }
            i = d2_end;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn is_alpha_word(chars: &Chars, token: &[char]) -> bool {
    !token.is_empty() && token.iter().all(|&c| chars.is_alpha(c))
}

fn pick_alternative<'a>(
    ambiguous: &[(usize, Vec<&'a str>)],
    alternative: usize,
) -> Option<Vec<(usize, &'a str)>> {
    let mut rem = alternative;
    let mut chosen = Vec::with_capacity(ambiguous.len());
    for (idx, choices) in ambiguous.iter().rev() {
        let len = choices.len();
        if len == 0 {
            return None;
        }
        let pick = rem % len;
        rem /= len;
        let choice = choices.get(pick).copied()?;
        chosen.push((*idx, choice));
    }
    (rem == 0).then_some(chosen)
}

fn is_punctuation(c: char) -> bool {
    matches!(
        c,
        '(' | ')' | '"' | '\'' | '{' | '}' | '[' | ']' | ',' | '.' | '،'
    )
}

fn strip_punctuation(token: &[char]) -> &[char] {
    let start = token
        .iter()
        .position(|&c| !is_punctuation(c))
        .unwrap_or(token.len());
    let rest = token.get(start..).unwrap_or(&[]);
    let end = rest
        .iter()
        .rposition(|&c| !is_punctuation(c))
        .map_or(0, |idx| idx + 1);
    rest.get(..end).unwrap_or(&[])
}

fn is_freshness_word(word: &[char]) -> bool {
    matches!(
        word,
        ['c', 'e', 'n', 't', 'u', 'r', 'y']
            | ['d', 'e', 'c', 'a', 'd', 'e']
            | ['f', 'o', 'r', 't', 'n', 'i', 'g', 'h', 't']
            | ['d', 'a', 'y']
            | ['w', 'e', 'e', 'k']
            | ['m', 'o', 'n', 't', 'h']
            | ['y', 'e', 'a', 'r']
            | ['h', 'o', 'u', 'r']
            | ['m', 'i', 'n', 'u', 't', 'e']
            | ['s', 'e', 'c', 'o', 'n', 'd']
    )
}

fn clear_future_words(tokens: &mut [Text]) {
    let Some(in_pos) = tokens.iter().position(|tok| tok.as_slice() == ['i', 'n']) else {
        return;
    };
    let has_freshness = tokens
        .iter()
        .filter(|tok| !tok.is_empty())
        .any(|tok| is_freshness_word(strip_punctuation(tok)));
    if !has_freshness && let Some(slot) = tokens.get_mut(in_pos) {
        slot.clear();
    }
}

fn collapse_skip_spaces(tokens: &[Text]) -> Vec<&[char]> {
    let mut filtered = Vec::with_capacity(tokens.len());
    let mut trailing_spaces = 0usize;
    let mut i = 0;
    while let Some(token) = tokens.get(i) {
        if token.is_empty() {
            let mut next_spaces = 0usize;
            let mut j = i + 1;
            while tokens
                .get(j)
                .is_some_and(|tok| tok.as_slice() == SPACE_TOKEN)
            {
                next_spaces += 1;
                j += 1;
            }
            if trailing_spaces > 0 && next_spaces > 0 {
                if next_spaces > trailing_spaces {
                    filtered.resize(
                        filtered.len() + (next_spaces - trailing_spaces),
                        SPACE_TOKEN,
                    );
                    trailing_spaces = next_spaces;
                }
                i += next_spaces + 1;
                continue;
            }
            i += 1;
            continue;
        }
        if token.as_slice() == SPACE_TOKEN {
            trailing_spaces += 1;
        } else {
            trailing_spaces = 0;
        }
        filtered.push(token.as_slice());
        i += 1;
    }
    filtered
}

fn join_tokens(tokens: &[&[char]], keep_formatting: bool) -> Text {
    let Some((&first, rest)) = tokens.split_first() else {
        return Vec::new();
    };
    let total: usize = tokens.iter().map(|tok| tok.len()).sum();
    let extra = if keep_formatting { 0 } else { rest.len() };
    let mut out = Vec::with_capacity(total.saturating_add(extra));
    out.extend_from_slice(first);
    let mut prev = first;
    for &curr in rest {
        if !keep_formatting && !is_always_keep(prev) && !is_always_keep(curr) {
            out.push(' ');
        }
        out.extend_from_slice(curr);
        prev = curr;
    }
    out
}

impl Language {
    /// Compiles a locale from plain data, returning `None` if any pattern or
    /// dictionary entry is unsupported.
    pub fn new(data: LanguageData) -> Option<Language> {
        let words = Words::new(data.words)?;
        let mut simplifications = Vec::with_capacity(data.simplifications.len());
        for (source, replacement) in data.simplifications {
            simplifications.push(Rule::new(&source, true, &replacement)?);
        }
        let mut relative = Vec::with_capacity(data.relative.len());
        for (source, replacement) in data.relative {
            relative.push(Rule::new(&source, true, &replacement)?);
        }
        Some(Language {
            date_order: data.date_order,
            shortname: data.shortname,
            words,
            simplifications,
            relative,
            russian: data.russian,
            translates_letters: data.translates_letters,
        })
    }

    /// Numerals, normalization, `_simplify`; the input of `dictionary.split`.
    pub fn simplify(&self, chars: &Chars, text: &[char]) -> Step<Text> {
        reject_newlines(text)?;
        let digits = chars.ascii_digits(text);
        let normalized = chars.normalize(&digits);
        if normalized.len() > MAX_TEXT {
            return Err(Stop::Decline);
        }
        let mut out = lower(&normalized);
        if self.translates_letters {
            translate_letters(&mut out);
        }
        for rule in &self.simplifications {
            out = rule.apply(chars, out)?;
            if needs_lower(&out) {
                out = lower(&out);
            }
        }
        if self.russian {
            out = process_russian_compound_ordinals(chars, &out);
        }
        reject_newlines(&out)?;
        Ok(out)
    }

    /// Reports whether this locale can translate `text`.
    pub fn is_applicable(&self, chars: &Chars, text: &[char]) -> Step<bool> {
        self.knows(chars, &self.split(chars, text, false)?)
    }

    /// Splits and translates `text`.
    pub fn translate(
        &self,
        chars: &Chars,
        text: &[char],
        keep_formatting: bool,
        alternative: usize,
    ) -> Step<Option<Text>> {
        let words = self.split(chars, text, keep_formatting)?;
        self.translate_words(chars, words, keep_formatting, alternative)
    }

    /// Splits `text` into the words that `translate_words` takes.
    pub fn split(&self, chars: &Chars, text: &[char], keep_formatting: bool) -> Step<Vec<Text>> {
        let simplified = self.simplify(chars, text)?;
        self.words.split(chars, &simplified, keep_formatting)
    }

    /// Reports whether this locale knows all of `words`, the result of `split`.
    pub fn knows(&self, chars: &Chars, words: &[Text]) -> Step<bool> {
        self.words.are_valid(chars, words)
    }

    /// `_translate` with ignore_surrounding_text False, from the result of `split`. `None`: no such
    /// combination of meanings.
    pub fn translate_words(
        &self,
        chars: &Chars,
        mut tokens: Vec<Text>,
        keep_formatting: bool,
        alternative: usize,
    ) -> Step<Option<Text>> {
        if alternative >= MAX_TRANSLATIONS {
            return Ok(None);
        }
        let ambiguous = self.translate_tokens(chars, &mut tokens, keep_formatting)?;
        if alternative > 0 {
            let Some(chosen) = pick_alternative(&ambiguous, alternative) else {
                return Ok(None);
            };
            for (idx, meaning) in chosen {
                if let Some(slot) = tokens.get_mut(idx) {
                    *slot = text_of(meaning);
                }
            }
        }
        clear_future_words(&mut tokens);
        let filtered = collapse_skip_spaces(&tokens);
        Ok(Some(join_tokens(&filtered, keep_formatting)))
    }

    fn apply_relative(&self, chars: &Chars, word: &[char]) -> Step<Option<Text>> {
        for rel in &self.relative {
            if let Some(replaced) = rel.replace(chars, word)? {
                return Ok(Some(replaced));
            }
        }
        Ok(None)
    }

    fn translate_tokens(
        &self,
        chars: &Chars,
        tokens: &mut [Text],
        keep_formatting: bool,
    ) -> Step<Vec<(usize, Vec<&str>)>> {
        let has_unambiguous_month = tokens
            .iter()
            .any(|tok| self.words.is_unambiguous_month(&string_of(&lower(tok))));
        let mut ambiguous = Vec::new();
        for (i, token) in tokens.iter_mut().enumerate() {
            let word = lower(token);
            if let Some(replaced) = self.apply_relative(chars, &word)? {
                *token = replaced;
                continue;
            }
            let word_str = string_of(&word);
            if has_unambiguous_month && let Some(conflict) = self.words.conflict(&word_str) {
                *token = text_of(conflict);
            } else if let Some(entry) = self.words.lookup(&word_str) {
                *token = match entry {
                    Some(val) if !val.is_empty() => text_of(val),
                    _ if keep_formatting && !is_alpha_word(chars, &word) => word,
                    _ => Vec::new(),
                };
                let meanings = self.words.meanings(&word_str);
                if meanings.len() > 1 {
                    ambiguous.push((i, meanings));
                }
            }
        }
        Ok(ambiguous)
    }
}

#[cfg(test)]
mod tests {
    use super::{Language, LanguageData, process_russian_compound_ordinals, translate_letters};
    use crate::chars::{Chars, string_of, text_of};
    use crate::stop::Stop;
    use crate::words::WordData;

    fn sample_language() -> LanguageData {
        LanguageData {
            shortname: "en".to_owned(),
            date_order: Some("MDY".to_owned()),
            words: WordData {
                entries: vec![
                    ("mar".to_owned(), Some("march".to_owned())),
                    ("may".to_owned(), Some("may".to_owned())),
                    ("mo".to_owned(), Some("month".to_owned())),
                    ("in".to_owned(), Some("in".to_owned())),
                    ("day".to_owned(), Some("day".to_owned())),
                    ("of".to_owned(), None),
                    (",".to_owned(), None),
                    (" ".to_owned(), Some(" ".to_owned())),
                    ("-".to_owned(), Some("-".to_owned())),
                    (":".to_owned(), Some(":".to_owned())),
                ],
                meanings: vec![
                    (
                        "mar".to_owned(),
                        vec!["tuesday".to_owned(), "march".to_owned()],
                    ),
                    (
                        "mo".to_owned(),
                        vec!["monday".to_owned(), "month".to_owned()],
                    ),
                ],
                months: vec!["mar".to_owned(), "may".to_owned()],
                conflicts: vec![("mar".to_owned(), "tuesday".to_owned())],
                relative: vec![r"(\d+) days ago".to_owned()],
                no_word_spacing: false,
            },
            simplifications: vec![(
                r"(?<=\A|\W|_)noon(?=\Z|\W|_)".to_owned(),
                "12:00".to_owned(),
            )],
            relative: vec![(
                r"^(?:(?P<n>\d+) days ago)$".to_owned(),
                r"\1 day ago".to_owned(),
            )],
            russian: false,
            letters: String::new(),
            translates_letters: false,
        }
    }

    #[test]
    fn declines_newlines_and_translates_letters() {
        let chars = Chars::ascii();
        let lang = Language::new(sample_language());
        assert!(lang.is_some());
        let Some(lang) = lang else {
            return;
        };
        assert!(matches!(
            lang.simplify(&chars, &text_of("may\n5")),
            Err(Stop::Decline)
        ));
        assert!(matches!(
            lang.translate(&chars, &text_of("may\r5"), false, 0),
            Err(Stop::Decline)
        ));
        let mut letters = text_of("یک");
        translate_letters(&mut letters);
        assert_eq!(string_of(&letters), "يك");
    }

    #[test]
    fn simplifies_and_translates_with_alternatives_and_conflicts() {
        let chars = Chars::ascii();
        let lang = Language::new(sample_language());
        assert!(lang.is_some());
        let Some(lang) = lang else {
            return;
        };
        assert_eq!(
            lang.translate(&chars, &text_of("5 of may noon"), false, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("5 may 12:00".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("5 of may,  noon"), true, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("5 may,  12:00".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("mar 5 may"), false, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("tuesday 5 may".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("mar mo"), false, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("march month".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("mar mo"), false, 1)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("march monday".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("mar mo"), false, 2)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("tuesday month".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("mar mo"), false, 4).ok(),
            Some(None)
        );
    }

    #[test]
    fn handles_future_words_relative_and_russian_pairs() {
        let chars = Chars::ascii();
        let lang = Language::new(sample_language());
        assert!(lang.is_some());
        let Some(lang) = lang else {
            return;
        };
        assert_eq!(
            lang.translate(&chars, &text_of("in may"), false, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some(" may".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("in 2 day"), false, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("in 2 day".to_owned())
        );
        assert_eq!(
            lang.translate(&chars, &text_of("3 days ago"), false, 0)
                .ok()
                .flatten()
                .map(|t| string_of(&t)),
            Some("3 day ago".to_owned())
        );
        assert_eq!(
            string_of(&process_russian_compound_ordinals(
                &chars,
                &text_of("20 1 30 1 10 20 1 30 2")
            )),
            "21 31 10 20 1 30 2"
        );
    }
}
