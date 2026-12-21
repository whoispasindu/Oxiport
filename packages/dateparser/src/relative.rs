//! Relative date parsing matching `freshness_date_parser`.

use crate::chars::{Chars, Text};
use crate::directive::{Clock, clock};
use crate::moment::{Moment, days_in_month};
use crate::options::{DatesFrom, Field, Options, Parts, Prefer};
use crate::resolve::Reading;
use crate::stop::{Step, Stop};

const MAX_QUANTITY: i64 = 1_000_000;
const UNIT_COUNT: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Century = 0,
    Decade = 1,
    Fortnight = 2,
    Year = 3,
    Month = 4,
    Week = 5,
    Day = 6,
    Hour = 7,
    Minute = 8,
    Second = 9,
}

const UNITS: [(&str, Unit); UNIT_COUNT] = [
    ("century", Unit::Century),
    ("decade", Unit::Decade),
    ("fortnight", Unit::Fortnight),
    ("year", Unit::Year),
    ("month", Unit::Month),
    ("week", Unit::Week),
    ("day", Unit::Day),
    ("hour", Unit::Hour),
    ("minute", Unit::Minute),
    ("second", Unit::Second),
];

const SKIP_WORDS: [&str; 15] = [
    "century",
    "decade",
    "fortnight",
    "year",
    "month",
    "week",
    "day",
    "hour",
    "minute",
    "second",
    "ago",
    "in",
    "am",
    "pm",
    ":",
];

/// Parsed relative date shift that depends only on the input text.
pub struct Shift {
    units: [Option<(i64, bool)>; UNIT_COUNT],
    day: Option<u32>,
    time: Option<Clock>,
    has_in: bool,
    has_ago: bool,
}

struct QuantityMatch {
    end: usize,
    value: i64,
    explicit_sign: bool,
    unit: Unit,
}

/// Everything that depends on the text only. `None`: not a relative date.
pub fn read_shift(chars: &Chars, text: &[char], _options: &Options) -> Step<Option<Shift>> {
    let (day, body) = take_day_of_month(chars, text);
    let (matches, stripped) = scan_quantities(chars, body)?;
    if has_glued_quantity(chars, &stripped) || !are_all_words_units(chars, body) {
        return Ok(None);
    }
    if matches.is_empty() {
        return Ok(None);
    }
    let mut units = [None; UNIT_COUNT];
    for item in matches {
        if let Some(slot) = units.get_mut(item.unit as usize) {
            *slot = Some((item.value, item.explicit_sign));
        }
    }
    let time_text = remove_in_ago(chars, &stripped);
    let time = clock(chars, &time_text);
    Ok(Some(Shift {
        units,
        day,
        time,
        has_in: contains_word(chars, body, "in"),
        has_ago: contains_word(chars, body, "ago"),
    }))
}

impl Shift {
    /// Applies the parsed shift relative to `now` under `options`.
    pub fn apply(&self, now: Moment, options: &Options) -> Step<Option<Reading>> {
        let going_forward =
            self.has_in || (options.dates_from == DatesFrom::Future && !self.has_ago);
        let adj = self.adjusted(going_forward)?;
        let Some(mut moment) = apply_delta(now, &adj)? else {
            return Err(Stop::Decline);
        };
        let mut period = self.initial_period(options.time_as_period);
        let mut parts = self.initial_parts();
        if let Some(day) = self.day {
            if period != "month" || day == 0 || day > days_in_month(moment.year, moment.month) {
                return Ok(None);
            }
            moment.day = day;
            period = "day";
            parts = parts.with(Field::Day);
        }
        if period == "year" {
            moment.month = preferred_month(options.month_of_year, moment.month);
        }
        if period == "year" || period == "month" {
            moment.day = preferred_day(options.day_of_month, moment);
        }
        if let Some(t) = self.time {
            let old = moment;
            moment.hour = t.hour;
            moment.minute = t.minute;
            moment.second = t.second;
            moment.micro = t.micro;
            if options.time_as_period && old != moment {
                period = "time";
            }
            parts = parts.with_time();
        }
        Ok(Some(Reading {
            moment,
            period,
            parts,
        }))
    }

    fn unit_value(&self, unit: Unit) -> Option<(i64, bool)> {
        self.units.get(unit as usize).copied().flatten()
    }

    fn has_any(&self, units: &[Unit]) -> bool {
        units.iter().any(|&u| self.unit_value(u).is_some())
    }

    fn adjusted(&self, going_forward: bool) -> Step<[i64; UNIT_COUNT]> {
        let mut out = [0i64; UNIT_COUNT];
        for (slot, entry) in out.iter_mut().zip(self.units.iter()) {
            if let Some((value, explicit_sign)) = *entry {
                *slot = if explicit_sign || going_forward {
                    value
                } else {
                    value.checked_neg().ok_or(Stop::Decline)?
                };
            }
        }
        Ok(out)
    }

    fn initial_period(&self, time_as_period: bool) -> &'static str {
        if time_as_period && self.has_any(&[Unit::Hour, Unit::Minute, Unit::Second]) {
            return "time";
        }
        if self.unit_value(Unit::Day).is_some() {
            return "day";
        }
        if self.has_any(&[Unit::Week, Unit::Fortnight]) {
            return "week";
        }
        if self.unit_value(Unit::Month).is_some() {
            return "month";
        }
        if self.has_any(&[Unit::Year, Unit::Decade, Unit::Century]) {
            return "year";
        }
        "day"
    }

    fn initial_parts(&self) -> Parts {
        let parts = Parts::default().with(Field::Year);
        if self.has_any(&[Unit::Second, Unit::Minute, Unit::Hour]) {
            return parts.with(Field::Month).with(Field::Day).with_time();
        }
        if self.has_any(&[Unit::Day, Unit::Week, Unit::Fortnight]) {
            return parts.with(Field::Month).with(Field::Day);
        }
        if self.unit_value(Unit::Month).is_some() {
            return parts.with(Field::Month);
        }
        parts
    }
}

fn apply_delta(now: Moment, adj: &[i64; UNIT_COUNT]) -> Step<Option<Moment>> {
    let get = |u: Unit| adj.get(u as usize).copied().unwrap_or(0);
    let years = get(Unit::Year)
        .checked_add(get(Unit::Decade).checked_mul(10).ok_or(Stop::Decline)?)
        .and_then(|v| v.checked_add(get(Unit::Century).checked_mul(100)?))
        .ok_or(Stop::Decline)?;
    let months = years
        .checked_mul(12)
        .and_then(|v| v.checked_add(get(Unit::Month)))
        .ok_or(Stop::Decline)?;
    let Some(after_months) = now.add_months(months) else {
        return Ok(None);
    };
    let days = get(Unit::Day)
        .checked_add(get(Unit::Week).checked_mul(7).ok_or(Stop::Decline)?)
        .and_then(|v| v.checked_add(get(Unit::Fortnight).checked_mul(14)?))
        .ok_or(Stop::Decline)?;
    let total_seconds = days
        .checked_mul(86_400)
        .and_then(|v| v.checked_add(get(Unit::Hour).checked_mul(3_600)?))
        .and_then(|v| v.checked_add(get(Unit::Minute).checked_mul(60)?))
        .and_then(|v| v.checked_add(get(Unit::Second)))
        .ok_or(Stop::Decline)?;
    Ok(after_months.add_seconds(total_seconds))
}

fn preferred_month(prefer: Prefer, current: u32) -> u32 {
    match prefer {
        Prefer::First => 1,
        Prefer::Last => 12,
        Prefer::Current => current,
    }
}

fn preferred_day(prefer: Prefer, moment: Moment) -> u32 {
    match prefer {
        Prefer::First => 1,
        Prefer::Last => days_in_month(moment.year, moment.month),
        Prefer::Current => moment.day,
    }
}

fn take_day_of_month<'a>(chars: &Chars, text: &'a [char]) -> (Option<u32>, &'a [char]) {
    let mut i = skip_spaces(chars, text, 0);
    let digit_start = i;
    while i < text.len() && i - digit_start < 2 && text.get(i).is_some_and(|&c| chars.is_digit(c)) {
        i += 1;
    }
    let digit_end = i;
    if digit_end == digit_start {
        return (None, text);
    }
    let after_digits = skip_spaces(chars, text, i);
    if after_digits == i {
        return (None, text);
    }
    let mut look = after_digits;
    if starts_with_exact(text, look, "in") {
        let after_in = skip_spaces(chars, text, look + 2);
        if after_in > look + 2 {
            look = after_in;
        }
    }
    let count_start = look;
    while text.get(look).is_some_and(|&c| chars.is_digit(c)) {
        look += 1;
    }
    if look == count_start {
        return (None, text);
    }
    let after_count = skip_spaces(chars, text, look);
    if after_count == look || !starts_with_exact(text, after_count, "month") {
        return (None, text);
    }
    if !is_right_boundary(chars, text, after_count + 5) {
        return (None, text);
    }
    let Some(digits_slice) = text.get(digit_start..digit_end) else {
        return (None, text);
    };
    let ascii = chars.ascii_digits(digits_slice);
    let Some(day) = parse_ascii_u32(&ascii) else {
        return (None, text);
    };
    let rest = text.get(after_digits..).unwrap_or(text);
    (Some(day), rest)
}

fn scan_quantities(chars: &Chars, text: &[char]) -> Step<(Vec<QuantityMatch>, Text)> {
    let mut matches = Vec::new();
    let mut stripped = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if let Some(item) = match_quantity(chars, text, i)? {
            i = item.end;
            matches.push(item);
        } else {
            if let Some(&c) = text.get(i) {
                stripped.push(c);
            }
            i += 1;
        }
    }
    Ok((matches, stripped))
}

fn match_quantity(chars: &Chars, text: &[char], start: usize) -> Step<Option<QuantityMatch>> {
    if start > 0
        && let Some(&prev) = text.get(start - 1)
        && (chars.is_digit(prev) || matches!(prev, '/' | '.' | ':'))
    {
        return Ok(None);
    }
    let mut i = start;
    let mut explicit_sign = false;
    let mut negative = false;
    if let Some(&c @ ('+' | '-')) = text.get(i) {
        explicit_sign = true;
        negative = c == '-';
        i = skip_spaces(chars, text, i + 1);
    }
    let int_start = i;
    while text.get(i).is_some_and(|&c| chars.is_digit(c)) {
        i += 1;
    }
    let int_end = i;
    if int_end == int_start {
        return Ok(None);
    }
    let mut frac_range = None;
    if matches!(text.get(i), Some('.' | ',')) {
        let frac_start = i + 1;
        i = frac_start;
        while text.get(i).is_some_and(|&c| chars.is_digit(c)) {
            i += 1;
        }
        frac_range = Some((frac_start, i));
    }
    let num_end = i;
    i = skip_spaces(chars, text, i);
    let Some((unit, unit_len)) = match_unit_folded(chars, text, i) else {
        return Ok(None);
    };
    let end = i + unit_len;
    if !is_right_boundary(chars, text, end) {
        return Ok(None);
    }
    let value = parse_quantity(
        text, start, int_start, int_end, frac_range, num_end, negative,
    )?;
    Ok(Some(QuantityMatch {
        end,
        value,
        explicit_sign,
        unit,
    }))
}

fn parse_quantity(
    text: &[char],
    start: usize,
    int_start: usize,
    int_end: usize,
    frac_range: Option<(usize, usize)>,
    num_end: usize,
    negative: bool,
) -> Step<i64> {
    let sign_gap = text.get(start..int_start).unwrap_or(&[]);
    if sign_gap.iter().skip(1).any(|&c| c != ' ') {
        return Err(Stop::Decline);
    }
    let num_slice = text.get(start..num_end).unwrap_or(&[]);
    if num_slice.iter().any(|&c| !c.is_ascii()) {
        return Err(Stop::Decline);
    }
    if let Some((fs, fe)) = frac_range {
        let frac = text.get(fs..fe).unwrap_or(&[]);
        if frac.iter().any(|&c| c != '0') {
            return Err(Stop::Decline);
        }
    }
    let int_slice = text.get(int_start..int_end).unwrap_or(&[]);
    let mut magnitude: i64 = 0;
    for &c in int_slice {
        let Some(digit) = c.to_digit(10) else {
            return Err(Stop::Decline);
        };
        magnitude = magnitude
            .checked_mul(10)
            .and_then(|v| v.checked_add(i64::from(digit)))
            .ok_or(Stop::Decline)?;
        if magnitude > MAX_QUANTITY {
            return Err(Stop::Decline);
        }
    }
    Ok(if negative { -magnitude } else { magnitude })
}

fn has_glued_quantity(chars: &Chars, text: &[char]) -> bool {
    let mut i = 0;
    while let Some(&c) = text.get(i) {
        if chars.is_digit(c) {
            let after_spaces = skip_spaces(chars, text, i + 1);
            if let Some((_, len)) = match_unit_folded(chars, text, after_spaces)
                && is_right_boundary(chars, text, after_spaces + len)
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn are_all_words_units(chars: &Chars, text: &[char]) -> bool {
    let mut i = 0;
    while i < text.len() {
        while text.get(i).is_some_and(|&c| !chars.is_word(c)) {
            i += 1;
        }
        let start = i;
        while text.get(i).is_some_and(|&c| chars.is_word(c)) {
            i += 1;
        }
        if start == i {
            break;
        }
        let word = text.get(start..i).unwrap_or(&[]);
        if !matches_skip_prefix(chars, word) {
            return false;
        }
    }
    true
}

fn matches_skip_prefix(chars: &Chars, word: &[char]) -> bool {
    if word.first().is_some_and(|&c| chars.is_digit(c)) {
        return true;
    }
    SKIP_WORDS
        .iter()
        .any(|prefix| starts_with_exact(word, 0, prefix))
}

fn remove_in_ago(chars: &Chars, text: &[char]) -> Text {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while let Some(&c) = text.get(i) {
        if is_left_boundary(chars, text, i) {
            if starts_with_exact(text, i, "ago") && is_right_boundary(chars, text, i + 3) {
                i += 3;
                continue;
            }
            if starts_with_exact(text, i, "in") && is_right_boundary(chars, text, i + 2) {
                i += 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn contains_word(chars: &Chars, text: &[char], word: &str) -> bool {
    let len = word.chars().count();
    let mut i = 0;
    while i + len <= text.len() {
        if is_left_boundary(chars, text, i)
            && starts_with_exact(text, i, word)
            && is_right_boundary(chars, text, i + len)
        {
            return true;
        }
        i += 1;
    }
    false
}

fn match_unit_folded(chars: &Chars, text: &[char], pos: usize) -> Option<(Unit, usize)> {
    for &(name, unit) in &UNITS {
        let len = name.len();
        if chars.starts_with(text.get(pos..).unwrap_or(&[]), name) {
            return Some((unit, len));
        }
    }
    None
}

fn starts_with_exact(text: &[char], pos: usize, needle: &str) -> bool {
    let mut rest = text.get(pos..).unwrap_or(&[]).iter();
    needle
        .chars()
        .all(|expected| rest.next().is_some_and(|&c| c == expected))
}

fn skip_spaces(chars: &Chars, text: &[char], mut i: usize) -> usize {
    while text.get(i).is_some_and(|&c| chars.is_space(c)) {
        i += 1;
    }
    i
}

fn is_left_boundary(chars: &Chars, text: &[char], pos: usize) -> bool {
    if pos == 0 {
        return true;
    }
    text.get(pos - 1).is_none_or(|&c| !chars.is_word(c))
}

fn is_right_boundary(chars: &Chars, text: &[char], pos: usize) -> bool {
    text.get(pos).is_none_or(|&c| !chars.is_word(c))
}

fn parse_ascii_u32(chars: &[char]) -> Option<u32> {
    let mut value = 0u32;
    for &c in chars {
        let digit = c.to_digit(10)?;
        value = value.checked_mul(10)?.checked_add(digit)?;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::read_shift;
    use crate::chars::{Chars, text_of};
    use crate::moment::Moment;
    use crate::options::{DatesFrom, Options, Prefer};
    use crate::resolve::Reading;
    use crate::stop::Stop;

    fn base_now() -> Moment {
        Moment {
            year: 2020,
            month: 3,
            day: 15,
            hour: 10,
            minute: 20,
            second: 30,
            micro: 0,
        }
    }

    fn run(text: &str, now: Moment, opts: &Options) -> Option<Reading> {
        let chars = Chars::ascii();
        read_shift(&chars, &text_of(text), opts)
            .ok()??
            .apply(now, opts)
            .ok()?
    }

    #[test]
    fn basic_past_and_future_shifts() {
        let mut opts = Options::plain();
        let reading = run("1 year 2 month ago", base_now(), &opts);
        assert_eq!(
            reading.map(|r| (r.moment.year, r.moment.month, r.moment.day, r.period)),
            Some((2019, 1, 15, "month"))
        );

        opts.dates_from = DatesFrom::Future;
        let reading = run("+1 decade 2 year ago", base_now(), &opts);
        assert_eq!(
            reading.map(|r| (r.moment.year, r.period)),
            Some((2028, "year"))
        );
    }

    #[test]
    fn day_of_month_and_preferences() {
        let opts = Options::plain();
        let reading = run("1 in 1 month", base_now(), &opts);
        assert_eq!(
            reading.map(|r| (r.moment.year, r.moment.month, r.moment.day, r.period)),
            Some((2020, 4, 1, "day"))
        );
        assert!(run("31 1 month ago", base_now(), &opts).is_none());

        let mut pref = Options::plain();
        pref.month_of_year = Prefer::First;
        pref.day_of_month = Prefer::Last;
        let reading = run("1 year ago", base_now(), &pref);
        assert_eq!(
            reading.map(|r| (r.moment.year, r.moment.month, r.moment.day)),
            Some((2019, 1, 31))
        );
    }

    #[test]
    fn declines_and_rejections() {
        let chars = Chars::ascii();
        let opts = Options::plain();
        assert!(matches!(
            read_shift(&chars, &text_of("1.5 day ago"), &opts),
            Err(Stop::Decline)
        ));
        assert!(matches!(
            read_shift(&chars, &text_of("1000001 day ago"), &opts),
            Err(Stop::Decline)
        ));
        assert!(matches!(
            read_shift(&chars, &text_of("03/06/2020 year"), &opts),
            Ok(None)
        ));
        assert!(matches!(
            read_shift(&chars, &text_of("1.00 day ago"), &opts),
            Ok(Some(_))
        ));
        assert!(matches!(
            read_shift(&chars, &text_of("1,000 day ago"), &opts),
            Ok(Some(_))
        ));
        assert!(matches!(
            read_shift(&chars, &text_of("+  \t3 day ago"), &opts),
            Err(Stop::Decline)
        ));
    }

    #[test]
    fn time_and_overwrite_rules() {
        let mut opts = Options::plain();
        opts.time_as_period = true;
        let reading = run("1 day 14:30 ago", base_now(), &opts);
        assert_eq!(
            reading.map(|r| (r.moment.hour, r.moment.minute, r.period)),
            Some((14, 30, "time"))
        );

        let reading = run("+1 day 2 day", base_now(), &opts);
        assert_eq!(reading.map(|r| r.moment.day), Some(13));
    }
}
