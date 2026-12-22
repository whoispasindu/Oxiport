//! Number-to-words, threshold formatting, and currency conversion.

use crate::engine::{Answer, Declined, plain};
use crate::ordinals::{is_nth_suff, sub_ord};

const UNIT: [&str; 10] = [
    "", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const TEEN: [&str; 10] = [
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TEN: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const MILL: [&str; 12] = [
    " ",
    " thousand",
    " million",
    " billion",
    " trillion",
    " quadrillion",
    " quintillion",
    " sextillion",
    " septillion",
    " octillion",
    " nonillion",
    " decillion",
];

/// Formatting options for `number_to_words` and `join_words`.
pub struct Style<'a> {
    pub group: u8,
    pub comma: &'a str,
    pub andword: &'a str,
    pub zero: &'a str,
    pub one: &'a str,
    pub decimal: Option<&'a str>,
}

fn at(table: &[&'static str], index: u8) -> &'static str {
    table.get(usize::from(index)).copied().unwrap_or("")
}

fn is_sign(word: &str) -> bool {
    matches!(word, "plus" | "minus")
}

fn valid_word(text: &str, allow_empty: bool, allow_comma: bool) -> bool {
    if text.is_empty() {
        return allow_empty;
    }
    plain(text)
        && !text.starts_with(' ')
        && !text.ends_with(' ')
        && !text.contains("  ")
        && !text
            .bytes()
            .any(|b| b.is_ascii_digit() || (!allow_comma && b == b',') || b == b'\\')
}

fn valid_style(style: &Style) -> bool {
    style.group <= 3
        && valid_word(style.comma, true, true)
        && valid_word(style.andword, true, false)
        && valid_word(style.zero, false, false)
        && valid_word(style.one, false, false)
        && !is_sign(style.zero)
        && !is_sign(style.one)
        && style
            .decimal
            .is_none_or(|d| valid_word(d, false, false) && !is_sign(d))
}

fn ten_word(tens: u8, units: u8) -> String {
    if tens == 1 {
        return at(&TEEN, units).to_string();
    }
    if tens != 0 && units != 0 {
        return format!("{}-{}", at(&TEN, tens), at(&UNIT, units));
    }
    format!("{}{}", at(&TEN, tens), at(&UNIT, units))
}

fn group_from_right(digits: &str, size: usize) -> Vec<&str> {
    let len = digits.len();
    if len == 0 {
        return Vec::new();
    }
    let head = (len - 1) % size + 1;
    let mut out = Vec::new();
    if let Some(first) = digits.get(..head) {
        out.push(first);
    }
    let mut pos = head;
    while pos < len {
        if let Some(part) = digits.get(pos..pos + size) {
            out.push(part);
        }
        pos += size;
    }
    out
}

fn digit_at(group: &str, idx: usize) -> u8 {
    group
        .as_bytes()
        .get(idx)
        .copied()
        .unwrap_or(b'0')
        .wrapping_sub(b'0')
}

fn single_word<'a>(digit: u8, use_one: bool, style: &Style<'a>) -> &'a str {
    match digit {
        0 => style.zero,
        1 if use_one => style.one,
        _ => at(&UNIT, digit),
    }
}

fn group_pair(tens: u8, units: u8, style: &Style) -> String {
    if tens != 0 {
        ten_word(tens, units)
    } else if units != 0 {
        format!("{} {}", style.zero, at(&UNIT, units))
    } else {
        format!("{} {}", style.zero, style.zero)
    }
}

fn group_word(part: &str, group: u8, style: &Style) -> String {
    match part.len() {
        1 => single_word(digit_at(part, 0), group != 2, style).to_string(),
        2 => group_pair(digit_at(part, 0), digit_at(part, 1), style),
        _ => {
            let hun = single_word(digit_at(part, 0), true, style);
            let tail = group_pair(digit_at(part, 1), digit_at(part, 2), style);
            format!("{hun} {tail}")
        }
    }
}

fn block_words(part: &str, andword: &str) -> Option<(String, bool)> {
    let (h, t, u) = match part.len() {
        1 => (0, 0, digit_at(part, 0)),
        2 => (0, digit_at(part, 0), digit_at(part, 1)),
        _ => (digit_at(part, 0), digit_at(part, 1), digit_at(part, 2)),
    };
    if h == 0 && t == 0 && u == 0 {
        return None;
    }
    let mut s = String::new();
    if h != 0 {
        s.push_str(at(&UNIT, h));
        s.push_str(" hundred");
        if t != 0 || u != 0 {
            if !andword.is_empty() {
                s.push(' ');
                s.push_str(andword);
            }
            s.push(' ');
        }
    }
    if t != 0 || u != 0 {
        s.push_str(&ten_word(t, u));
    }
    Some((s, h == 0))
}

fn enword_thousands(digits: &str, style: &Style) -> Answer<Vec<String>> {
    let sig = digits.trim_start_matches('0');
    if sig.is_empty() {
        return Ok(vec![style.zero.to_string()]);
    }
    if sig == "1" {
        return Ok(vec![style.one.to_string()]);
    }
    if sig.len() > MILL.len() * 3 {
        return Err(Declined);
    }
    let groups = group_from_right(sig, 3);
    let total = groups.len();
    let mut parts: Vec<String> = Vec::new();
    for (idx, part) in groups.iter().enumerate() {
        let Some((mut s, no_hundreds)) = block_words(part, style.andword) else {
            continue;
        };
        let mindex = total - 1 - idx;
        if mindex != 0 {
            s.push_str(MILL.get(mindex).copied().unwrap_or(""));
            parts.push(s);
        } else if no_hundreds && let Some(prev) = parts.last_mut() {
            prev.push(' ');
            if !style.andword.is_empty() {
                prev.push_str(style.andword);
                prev.push(' ');
            }
            prev.push_str(&s);
        } else {
            parts.push(s);
        }
    }
    Ok(parts)
}

fn enword(digits: &str, group: u8, style: &Style) -> Answer<Vec<String>> {
    if group == 0 {
        return enword_thousands(digits, style);
    }
    Ok(group_from_right(digits, usize::from(group))
        .into_iter()
        .map(|part| group_word(part, group, style))
        .collect())
}

fn chunk_words(raw: &str, group: u8, style: &Style) -> Answer<Vec<String>> {
    let digits: String = raw
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(char::from)
        .collect();
    let digits = if digits.is_empty() { "0" } else { &digits };
    enword(digits, group, style)
}

fn split_sign(trimmed: &str) -> Option<&'static str> {
    match trimmed.as_bytes().first() {
        Some(b'+') => Some("plus"),
        Some(b'-') => Some("minus"),
        _ => None,
    }
}

fn strip_ord_suffix<'a>(number: &'a str, zero: &'a str) -> (&'a str, bool) {
    let num = if is_nth_suff(number) { zero } else { number };
    let Some(split) = num.len().checked_sub(2) else {
        return (num, false);
    };
    if num.get(split..).is_some_and(is_nth_suff) {
        (num.get(..split).unwrap_or(""), true)
    } else {
        (num, false)
    }
}

fn split_chunks<'a>(num: &'a str, style: &Style) -> (Vec<&'a str>, bool) {
    let mut chunks: Vec<&str> = match (style.decimal, style.group) {
        (None, _) => vec![num],
        (Some(_), 0) => match num.split_once('.') {
            Some((a, b)) => vec![a, b],
            None => vec![num],
        },
        (Some(_), _) => num.split('.').collect(),
    };
    let finalpoint = chunks.last() == Some(&"");
    if finalpoint {
        chunks.pop();
    }
    (chunks, finalpoint)
}

/// Convert `number` into the word list returned by `number_to_words(..., wantlist=True)`.
pub fn number_to_words(number: &str, style: &Style) -> Answer<Vec<String>> {
    if !plain(number) || !valid_style(style) {
        return Err(Declined);
    }
    let trimmed = number.trim_ascii();
    if trimmed.is_empty() {
        return Err(Declined);
    }
    let sign = split_sign(trimmed);
    let (num, myord) = strip_ord_suffix(number, style.zero);
    if num.is_empty() {
        return Err(Declined);
    }
    let (chunks, finalpoint) = split_chunks(num, style);
    let loopstart = chunks.first() == Some(&"");
    let mut out = Vec::new();
    if let Some(s) = sign {
        out.push(s.to_string());
    }
    let mut first = !loopstart;
    if !loopstart && let Some(head) = chunks.first() {
        out.extend(chunk_words(head, style.group, style)?);
        if myord
            && out.len() > usize::from(sign.is_some())
            && let Some(last) = out.last_mut()
        {
            *last = sub_ord(last);
        }
        first = false;
    }
    if let Some(dec) = style.decimal {
        let rest_group = if style.group == 0 && !first {
            1
        } else {
            style.group
        };
        for chunk in chunks.iter().skip(1) {
            out.push(dec.to_string());
            out.extend(chunk_words(chunk, rest_group, style)?);
        }
        if finalpoint {
            out.push(dec.to_string());
        }
    }
    Ok(out)
}

/// How many groups of three digits the original replaces, if it counts them for this number.
pub fn mill_count(number: &str, style: &Style) -> Option<usize> {
    if style.group != 0 {
        return None;
    }
    let (num, _) = strip_ord_suffix(number, style.zero);
    let (chunks, _) = split_chunks(num, style);
    let mut digits = chunks.first()?.bytes().filter(u8::is_ascii_digit);
    let first = digits.find(|&digit| digit != b'0')?;
    let length = 1 + digits.count();
    (length > 1 || first != b'1').then_some(length / 3)
}

/// Join the word list from `number_to_words` into the `wantlist=False` string.
pub fn join_words(parts: &[String], style: &Style) -> String {
    let (sign, rest) = match parts.first().map(String::as_str) {
        Some(s) if is_sign(s) => (Some(s), parts.get(1..).unwrap_or(&[])),
        _ => (None, parts),
    };
    let mut out = String::new();
    if let Some(s) = sign {
        out.push_str(s);
        if !rest.is_empty() {
            out.push(' ');
        }
    }
    if style.group != 0 {
        out.push_str(&rest.join(&format!("{} ", style.comma)));
        return out;
    }
    let Some((first_item, tail)) = rest.split_first() else {
        return out;
    };
    out.push_str(first_item);
    let mut first = style.decimal.is_none_or(|d| !first_item.ends_with(d));
    for nc in tail {
        if style.decimal == Some(nc.as_str()) {
            first = false;
        } else if first {
            out.push_str(style.comma);
        }
        out.push(' ');
        out.push_str(nc);
    }
    out
}

/// Format an over-threshold number with thousands separators.
pub fn threshold(number: &str, comma: &str) -> String {
    if comma.is_empty() {
        return number.to_string();
    }
    let (int_part, frac_part) = match number.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (number, None),
    };
    let (sign, digits) = match int_part.as_bytes().first() {
        Some(b'+') => ("+", int_part.get(1..).unwrap_or("")),
        Some(b'-') => ("-", int_part.get(1..).unwrap_or("")),
        _ => ("", int_part),
    };
    let mut out = String::from(sign);
    out.push_str(&group_from_right(digits, 3).join(comma));
    if let Some(frac) = frac_part {
        out.push('.');
        out.push_str(frac);
    }
    out
}

fn parse_currency(number: &str) -> Answer<(bool, u64, u8)> {
    let (neg, body) = match number.as_bytes().first() {
        Some(b'-') => (true, number.get(1..).unwrap_or("")),
        Some(b'+') => (false, number.get(1..).unwrap_or("")),
        _ => (false, number),
    };
    let (int_part, frac_part) = body.split_once('.').unwrap_or((body, ""));
    let total_digits = int_part.len() + frac_part.len();
    if total_digits == 0
        || total_digits > 15
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(Declined);
    }
    let mut whole: u64 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().map_err(|_| Declined)?
    };
    let mut fb = frac_part.bytes();
    let d1 = fb.next().unwrap_or(b'0').wrapping_sub(b'0');
    let d2 = fb.next().unwrap_or(b'0').wrapping_sub(b'0');
    let d3 = fb.next().unwrap_or(b'0').wrapping_sub(b'0');
    let mut cents = d1 * 10 + d2;
    if d3 >= 5 {
        cents += 1;
        if cents == 100 {
            cents = 0;
            whole = whole.checked_add(1).ok_or(Declined)?;
        }
    }
    if neg && whole == 0 && cents == 0 {
        return Err(Declined);
    }
    Ok((neg, whole, cents))
}

/// Convert a decimal amount string into check-style words with cents as `XX/100`.
///
/// The second value is the [`mill_count`] of the whole amount.
pub fn currency(number: &str, andword: &str) -> Answer<(String, Option<usize>)> {
    let style = Style {
        group: 0,
        comma: ",",
        andword,
        zero: "zero",
        one: "one",
        decimal: Some("point"),
    };
    if !plain(number) || !valid_style(&style) {
        return Err(Declined);
    }
    let (neg, whole, cents) = parse_currency(number)?;
    let whole_str = if neg {
        format!("-{whole}")
    } else {
        whole.to_string()
    };
    let words = join_words(&number_to_words(&whole_str, &style)?, &style);
    let text = format!("{words} and {cents:02}/100");
    Ok((text, mill_count(&whole_str, &style)))
}
