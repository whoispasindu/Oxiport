//! Date string sanitization, quarter matching, Roman year detection, and brace stripping.

use std::sync::OnceLock;

use crate::chars::{Chars, Text};
use crate::pattern::Pattern;
use crate::rule::Rule;
use crate::stop::{Step, Stop};

static CLEANER: OnceLock<Option<Cleaner>> = OnceLock::new();

/// Compiled rules for `date.py` string helpers.
pub struct Cleaner {
    skip: Rule,
    russian: Rule,
    croatian: Rule,
    period: Rule,
    on: Rule,
    roman_year: Pattern,
    copyright: Pattern,
    quarter: Pattern,
    timestamp: Pattern,
}

/// Returns the shared compiled cleaner, declining if any rule fails to compile.
pub fn cleaner() -> Step<&'static Cleaner> {
    CLEANER
        .get_or_init(Cleaner::compile)
        .as_ref()
        .ok_or(Stop::Decline)
}

/// Removes `{}()<>[]` runs from `text` (`utils.strip_braces`).
pub fn strip_braces(text: &[char]) -> Text {
    text.iter()
        .copied()
        .filter(|c| !matches!(c, '{' | '}' | '(' | ')' | '<' | '>' | '[' | ']'))
        .collect()
}

impl Cleaner {
    fn compile() -> Option<Cleaner> {
        Some(Cleaner {
            skip: Rule::new(
                "\t|\n|\r|\u{00bb}|,\\s\u{0432}\\b|\u{200e}|\u{00b7}|\u{200f}|\u{064e}|\u{064f}",
                false,
                " ",
            )?,
            russian: Rule::new("([\\W\\d])\u{0433}\\.", true, "\\1 ")?,
            croatian: Rule::new(
                r"(?<!\d)(\d+)\.\s?(\d+)\.\s?(\d+)\.( u)?",
                true,
                r"\1.\2.\3 ",
            )?,
            period: Rule::new(r"(?<=[^0-9\s])\.", false, "")?,
            on: Rule::new(r"^.*?on:\s+(.*)", false, r"\1")?,
            roman_year: Pattern::new(
                r"\bM{1,3}(?:CM|CD|D?C{0,4})(?:XC|XL|L?X{0,4})(?:IX|IV|V?I{0,4})\b",
                false,
            )?,
            copyright: Pattern::new("(?:©|\\(c\\)|\\bcopyr[iı]ght)\\s*$", true)?,
            quarter: Pattern::new(
                r"\s*(?:(?P<year>(?:19|20)\d\d)[-\s]?Q0?(?P<quarter>[1-4])|Q0?(?P<quarter2>[1-4])[-\s]?(?P<year2>(?:19|20)\d\d))\s*",
                true,
            )?,
            timestamp: Pattern::new(r"^(\d{10})(\d{3})?(\d{3})?(?![^.])", false)?,
        })
    }

    /// Normalizes punctuation, whitespace, Roman years, and look-alike characters (`sanitize_date`).
    pub fn sanitize(&self, chars: &Chars, text: &[char]) -> Step<Text> {
        let mut out = if has_skip_trigger(text) {
            self.skip.apply(chars, text.to_vec())?
        } else {
            text.to_vec()
        };
        if out.contains(&'.') && out.iter().any(|&c| chars.fold(c) == '\u{0433}') {
            out = self.russian.apply(chars, out)?;
        }
        if has_croatian_trigger(&out) {
            out = self.croatian.apply(chars, out)?;
        }
        out = sanitize_spaces(chars, out);
        if out.contains(&'.') {
            out = self.period.apply(chars, out)?;
        }
        out = self.replace_roman_years(chars, out)?;
        out = sanitize_decimal_comma(chars, out);
        if out.windows(3).any(|w| w == ['o', 'n', ':']) {
            out = self.on.apply(chars, out)?;
        }
        while out.last() == Some(&':') {
            out.pop();
        }
        out = replace_lookalikes(out);
        Ok(strip_spaces(chars, out))
    }

    /// Matches a calendar quarter string (`_RE_QUARTER.fullmatch`), returning `(year, quarter)`.
    pub fn quarter(&self, chars: &Chars, text: &[char]) -> Step<Option<(String, u32)>> {
        if !text.iter().any(|&c| chars.fold(c) == 'q') {
            return Ok(None);
        }
        let Some(found) = self.quarter.full_match(chars, text)? else {
            return Ok(None);
        };
        let year_span = found.group(1).or_else(|| found.group(4));
        let quarter_span = found.group(2).or_else(|| found.group(3));
        let (Some((ys, ye)), Some((qs, _))) = (year_span, quarter_span) else {
            return Ok(None);
        };
        let Some(year_chars) = text.get(ys..ye) else {
            return Ok(None);
        };
        let Some(quarter) = text.get(qs).and_then(|c| c.to_digit(10)) else {
            return Ok(None);
        };
        Ok(Some((year_chars.iter().collect(), quarter)))
    }

    /// Finds the single short Roman numeral year (`(start, end, value)`), or `None`.
    pub fn short_roman_year(
        &self,
        chars: &Chars,
        text: &[char],
    ) -> Step<Option<(usize, usize, u32)>> {
        if !text.contains(&'M') {
            return Ok(None);
        }
        let mut found_short: Option<(usize, usize, u32)> = None;
        let mut matches = self.roman_year.matches(chars, text);
        while let Some(found) = matches.advance()? {
            if let Some(numeral) = text.get(found.start..found.end)
                && is_short_roman_year(numeral)
            {
                if found_short.is_some() {
                    return Ok(None);
                }
                if let Some(value) = roman_to_int(numeral) {
                    found_short = Some((found.start, found.end, value));
                }
            }
        }
        Ok(found_short)
    }

    /// Reports whether `text` matches `RE_SEARCH_TIMESTAMP`.
    pub fn is_timestamp(&self, chars: &Chars, text: &[char]) -> Step<bool> {
        if text.len() < 10 || !text.first().is_some_and(|&c| chars.is_digit(c)) {
            return Ok(false);
        }
        Ok(self.timestamp.match_at(chars, text, 0)?.is_some())
    }

    fn replace_roman_years(&self, chars: &Chars, text: Text) -> Step<Text> {
        if !text.contains(&'M') {
            return Ok(text);
        }
        let mut out: Option<Text> = None;
        let mut copied = 0;
        let mut matches = self.roman_year.matches(chars, &text);
        while let Some(found) = matches.advance()? {
            if let Some(digits) = self.roman_replacement(chars, &text, found.start, found.end)? {
                let buf = out.get_or_insert_with(|| Vec::with_capacity(text.len()));
                if let Some(prefix) = text.get(copied..found.start) {
                    buf.extend_from_slice(prefix);
                }
                buf.extend(digits);
                copied = found.end;
            }
        }
        let Some(mut buf) = out else {
            return Ok(text);
        };
        if let Some(tail) = text.get(copied..) {
            buf.extend_from_slice(tail);
        }
        Ok(buf)
    }

    fn roman_replacement(
        &self,
        chars: &Chars,
        text: &[char],
        start: usize,
        end: usize,
    ) -> Step<Option<Vec<char>>> {
        let Some(numeral) = text.get(start..end) else {
            return Ok(None);
        };
        let replace = numeral.len() >= 5
            || (is_short_roman_year(numeral) && self.has_copyright_before(chars, text, start)?);
        if !replace {
            return Ok(None);
        }
        Ok(roman_to_int(numeral).map(|n| n.to_string().chars().collect()))
    }

    fn has_copyright_before(&self, chars: &Chars, text: &[char], start: usize) -> Step<bool> {
        let Some(prefix) = text.get(..start) else {
            return Ok(false);
        };
        let from = start.saturating_sub(10);
        Ok(self.copyright.find(chars, prefix, from)?.is_some())
    }
}

fn has_skip_trigger(text: &[char]) -> bool {
    let mut has_comma = false;
    let mut has_ve = false;
    for &c in text {
        match c {
            '\t' | '\n' | '\r' | '\u{00bb}' | '\u{200e}' | '\u{00b7}' | '\u{200f}' | '\u{064e}'
            | '\u{064f}' => return true,
            ',' => has_comma = true,
            '\u{0432}' => has_ve = true,
            _ => {}
        }
        if has_comma && has_ve {
            return true;
        }
    }
    false
}

fn has_croatian_trigger(text: &[char]) -> bool {
    let mut dots = 0usize;
    for &c in text {
        if c == '.' {
            dots += 1;
            if dots >= 3 {
                return true;
            }
        }
    }
    false
}

fn sanitize_spaces(chars: &Chars, text: Text) -> Text {
    let mut out = Vec::with_capacity(text.len());
    let mut in_space = false;
    for c in text {
        if c == '\u{00a0}' || chars.is_space(c) {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            out.push(c);
            in_space = false;
        }
    }
    if out.len() >= 3
        && out.first() == Some(&' ')
        && out.last() == Some(&' ')
        && !out.contains(&'\n')
        && let Some(trimmed) = out.get(1..out.len() - 1)
    {
        return trimmed.to_vec();
    }
    out
}

fn strip_spaces(chars: &Chars, text: Text) -> Text {
    let Some(start) = text.iter().position(|&c| !chars.is_space(c)) else {
        return Vec::new();
    };
    let end = text
        .iter()
        .rposition(|&c| !chars.is_space(c))
        .map_or(start, |i| i + 1);
    if start == 0 && end == text.len() {
        return text;
    }
    text.get(start..end)
        .map(<[char]>::to_vec)
        .unwrap_or_default()
}

fn is_short_roman_year(numeral: &[char]) -> bool {
    (3..5).contains(&numeral.len()) && !numeral.starts_with(&['M', 'M', 'M'])
}

fn roman_value(c: char) -> Option<i32> {
    match c {
        'M' => Some(1000),
        'D' => Some(500),
        'C' => Some(100),
        'L' => Some(50),
        'X' => Some(10),
        'V' => Some(5),
        'I' => Some(1),
        _ => None,
    }
}

fn roman_to_int(numeral: &[char]) -> Option<u32> {
    let mut total: i32 = 0;
    let mut prev: Option<i32> = None;
    for &c in numeral {
        let value = roman_value(c)?;
        if let Some(p) = prev {
            total += if p < value { -p } else { p };
        }
        prev = Some(value);
    }
    if let Some(p) = prev {
        total += p;
    }
    u32::try_from(total).ok()
}

fn sanitize_decimal_comma(chars: &Chars, mut text: Text) -> Text {
    if !text.contains(&',') || !text.contains(&':') {
        return text;
    }
    let mut year_end: Option<usize> = None;
    let mut i = 7;
    while let Some(&c) = text.get(i) {
        if c == ',' && is_time_before(chars, &text, i) {
            let digits = text.get(i + 1..).map_or(0, |tail| {
                tail.iter().take_while(|&&ch| chars.is_digit(ch)).count()
            });
            if digits >= 3 {
                let end_year = *year_end.get_or_insert_with(|| four_digits_end(chars, &text));
                let keep_comma = digits == 4
                    && !has_meridiem_after(chars, &text, i + 1 + digits)
                    && end_year > i;
                if !keep_comma && let Some(slot) = text.get_mut(i) {
                    *slot = '.';
                }
            }
        }
        i += 1;
    }
    text
}

fn is_time_before(chars: &Chars, text: &[char], i: usize) -> bool {
    let is_digit_at = |offset: usize| {
        i.checked_sub(offset)
            .and_then(|j| text.get(j))
            .is_some_and(|&c| chars.is_digit(c))
    };
    let is_colon_at = |offset: usize| i.checked_sub(offset).and_then(|j| text.get(j)) == Some(&':');
    is_digit_at(7)
        && is_colon_at(6)
        && is_digit_at(5)
        && is_digit_at(4)
        && is_colon_at(3)
        && is_digit_at(2)
        && is_digit_at(1)
}

fn four_digits_end(chars: &Chars, text: &[char]) -> usize {
    let mut run = 0usize;
    for (i, &c) in text.iter().enumerate() {
        if chars.is_digit(c) {
            run += 1;
            if run == 4 {
                return i + 1;
            }
        } else {
            run = 0;
        }
    }
    text.len()
}

fn has_meridiem_after(chars: &Chars, text: &[char], mut j: usize) -> bool {
    while text.get(j).is_some_and(|&c| chars.is_space(c)) {
        j += 1;
    }
    let Some(&ap) = text.get(j) else {
        return false;
    };
    let ap_fold = chars.fold(ap);
    if ap_fold != 'a' && ap_fold != 'p' {
        return false;
    }
    j += 1;
    if text.get(j) == Some(&'.') {
        j += 1;
    }
    let Some(&m) = text.get(j) else {
        return false;
    };
    if chars.fold(m) != 'm' {
        return false;
    }
    let next_is_word = text.get(j + 1).is_some_and(|&c| chars.is_word(c));
    chars.is_word(m) != next_is_word
}

fn is_apostrophe(c: char) -> bool {
    matches!(
        c,
        '\u{2019}'
            | '\u{02bc}'
            | '\u{02bb}'
            | '\u{055a}'
            | '\u{a78c}'
            | '\u{2032}'
            | '\u{2035}'
            | '\u{02b9}'
            | '\u{ff07}'
    )
}

fn is_dash(c: char) -> bool {
    matches!(
        c,
        '\u{058a}'
            | '\u{05be}'
            | '\u{1400}'
            | '\u{1806}'
            | '\u{2010}'
            | '\u{2011}'
            | '\u{2012}'
            | '\u{2013}'
            | '\u{2014}'
            | '\u{2015}'
            | '\u{2053}'
            | '\u{207b}'
            | '\u{208b}'
            | '\u{2212}'
            | '\u{2e17}'
            | '\u{2e1a}'
            | '\u{2e3a}'
            | '\u{2e3b}'
            | '\u{2e40}'
            | '\u{2e5d}'
            | '\u{301c}'
            | '\u{3030}'
            | '\u{30a0}'
            | '\u{fe31}'
            | '\u{fe32}'
            | '\u{fe58}'
            | '\u{fe63}'
            | '\u{ff0d}'
            | '\u{10d6e}'
            | '\u{10ead}'
    )
}

fn replace_lookalikes(text: Text) -> Text {
    if !text.iter().any(|&c| is_apostrophe(c) || is_dash(c)) {
        return text;
    }
    text.into_iter()
        .map(|c| {
            if is_apostrophe(c) {
                '\''
            } else if is_dash(c) {
                '-'
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chars::{string_of, text_of};

    fn san(s: &str) -> Option<String> {
        let chars = Chars::ascii();
        let c = cleaner().ok()?;
        let out = c.sanitize(&chars, &text_of(s)).ok()?;
        Some(string_of(&out))
    }

    #[test]
    fn sanitize_basic_rules() {
        assert_eq!(san("  foo\t\nbar  "), Some("foo bar".to_owned()));
        assert_eq!(san("Jan. 5, 2020:"), Some("Jan 5, 2020".to_owned()));
        assert_eq!(san("Posted on: 2020-01-01"), Some("2020-01-01".to_owned()));
        assert_eq!(san("12. 3. 2020. u"), Some("12.3.2020".to_owned()));
        assert_eq!(
            san("12.3.2020. u 10:00"),
            Some("12.3.2020 10:00".to_owned())
        );
        assert_eq!(
            san("2020\u{2013}01\u{2014}05"),
            Some("2020-01-05".to_owned())
        );
        assert_eq!(san("it\u{2019}s"), Some("it's".to_owned()));
        assert_eq!(san(" 2020: "), Some("2020".to_owned()));
        assert_eq!(san("2020: "), Some("2020:".to_owned()));
        assert_eq!(san("a.."), Some("a".to_owned()));
        assert_eq!(san("1.."), Some("1.".to_owned()));
        assert_eq!(san("on: 1st on: 2nd"), Some("1st on: 2nd".to_owned()));
    }

    #[test]
    fn sanitize_decimal_comma_cases() {
        assert_eq!(
            san("Tue Jan 5 10:00:00,2021"),
            Some("Tue Jan 5 10:00:00,2021".to_owned())
        );
        assert_eq!(
            san("2021-01-05 10:00:00,1234"),
            Some("2021-01-05 10:00:00.1234".to_owned())
        );
        assert_eq!(san("10:00:00,1234 pm"), Some("10:00:00.1234 pm".to_owned()));
        assert_eq!(san("10:00:00,123"), Some("10:00:00.123".to_owned()));
        assert_eq!(
            san("10:00:00,2024ampm"),
            Some("10:00:00,2024ampm".to_owned())
        );
        assert_eq!(
            san("10:00:00,2024 a.m."),
            Some("10:00:00.2024 am".to_owned())
        );
    }

    #[test]
    fn roman_years() {
        let chars = Chars::ascii();
        let Ok(c) = cleaner() else {
            return;
        };
        assert_eq!(san("MMXXIV"), Some("2024".to_owned()));
        assert_eq!(san("MMX"), Some("MMX".to_owned()));
        assert_eq!(san("(c) MMX"), Some("(c) 2010".to_owned()));
        assert_eq!(san("copyright MMX"), Some("copyright 2010".to_owned()));
        assert_eq!(san("xcopyright MMX"), Some("xcopyright MMX".to_owned()));
        assert_eq!(
            c.short_roman_year(&chars, &text_of("April MMX")).ok(),
            Some(Some((6, 9, 2010)))
        );
        assert_eq!(
            c.short_roman_year(&chars, &text_of("MMX and MMXI")).ok(),
            Some(None)
        );
        assert_eq!(c.short_roman_year(&chars, &text_of("MD")).ok(), Some(None));
        assert_eq!(c.short_roman_year(&chars, &text_of("MMM")).ok(), Some(None));
    }

    #[test]
    fn quarter_and_timestamp() {
        let chars = Chars::ascii();
        let Ok(c) = cleaner() else {
            return;
        };
        assert_eq!(
            c.quarter(&chars, &text_of(" 2024-Q2 ")).ok(),
            Some(Some(("2024".to_owned(), 2)))
        );
        assert_eq!(
            c.quarter(&chars, &text_of("q04 1999")).ok(),
            Some(Some(("1999".to_owned(), 4)))
        );
        assert_eq!(c.quarter(&chars, &text_of("Q5 2024")).ok(), Some(None));
        assert_eq!(
            c.is_timestamp(&chars, &text_of("1700000000")).ok(),
            Some(true)
        );
        assert_eq!(
            c.is_timestamp(&chars, &text_of("1700000000123")).ok(),
            Some(true)
        );
        assert_eq!(
            c.is_timestamp(&chars, &text_of("1700000000.5")).ok(),
            Some(true)
        );
        assert_eq!(
            c.is_timestamp(&chars, &text_of("17000000001")).ok(),
            Some(false)
        );
        assert_eq!(
            c.is_timestamp(&chars, &text_of("1700000000\n")).ok(),
            Some(false)
        );
        assert_eq!(string_of(&strip_braces(&text_of("a(b)[c]{d}<e>"))), "abcde");
    }
}
