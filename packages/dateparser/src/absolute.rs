//! Absolute date/time token parser porting `parser._parser`.

use crate::chars::{Chars, Text};
use crate::directive;
use crate::moment::Moment;
use crate::options::{Field, Options, Order};
use crate::resolve::{self, Fields, Initial, Reading, WeekdayMod};
use crate::stop::Step;
use crate::tokens::{self, Kind, Token};

/// Inputs to [`read_absolute`].
pub struct Request<'a> {
    /// Translated date string with braces and time zone already removed.
    pub text: &'a [char],
    /// Candidate date order for this attempt.
    pub order: Order,
    /// Active parser options.
    pub options: &'a Options,
    /// Callback producing the current naive `Moment` when `_set_relative_base` runs.
    pub now: &'a mut dyn FnMut() -> Step<Moment>,
}

/// Parses an absolute date/time string, returning `Ok(None)` when Python raises `ValueError`.
pub fn read_absolute(chars: &Chars, request: Request<'_>) -> Step<Option<Reading>> {
    let Request {
        text,
        order,
        options,
        now,
    } = request;
    let raw_tokens = tokens::tokenize(text);
    match attempt(chars, &raw_tokens, order, options, now)? {
        Attempt::Ok(mut fields, dateobj, base) => {
            resolve::finalize(&mut fields, dateobj, base, options)
        }
        Attempt::Missing => Ok(None),
        Attempt::Invalid => {
            if !options.order_is_set || has_month_name(&raw_tokens) {
                return Ok(None);
            }
            let swapped = swap_dm(order);
            match attempt(chars, &raw_tokens, swapped, options, now)? {
                Attempt::Ok(mut fields, dateobj, base) => {
                    resolve::finalize(&mut fields, dateobj, base, options)
                }
                Attempt::Missing | Attempt::Invalid => Ok(None),
            }
        }
    }
}

enum Attempt {
    Ok(Fields, Moment, Moment),
    Missing,
    Invalid,
}

fn attempt(
    chars: &Chars,
    raw_tokens: &[Token],
    order: Order,
    options: &Options,
    now_fn: &mut dyn FnMut() -> Step<Moment>,
) -> Step<Attempt> {
    let Some(fields) = Parser::parse_all(chars, raw_tokens, order) else {
        return Ok(Attempt::Invalid);
    };
    match resolve::initial(chars, &fields, options, now_fn)? {
        Initial::Ok(dt, now) => Ok(Attempt::Ok(fields, dt, now)),
        Initial::Missing => Ok(Attempt::Missing),
        Initial::Invalid => Ok(Attempt::Invalid),
    }
}

fn has_month_name(tokens: &[Token]) -> bool {
    tokens
        .iter()
        .any(|t| t.kind == Kind::Word && directive::month_name(&t.text).is_some())
}

fn swap_dm(order: Order) -> Order {
    match order {
        Order::Dmy => Order::Mdy,
        Order::Mdy => Order::Dmy,
        Order::Dym => Order::Myd,
        Order::Myd => Order::Dym,
        Order::Ydm => Order::Ymd,
        Order::Ymd => Order::Ydm,
    }
}

struct Filtered {
    text: Text,
    kind: Kind,
    orig_idx: usize,
}

struct BoundToken {
    text: Text,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NumDir {
    Month,
    Day,
    ShortYear,
    LongYear,
}

struct Parser {
    order: Order,
    ordered_num_directives: [Field; 3],
    tokens: Vec<Token>,
    filtered: Vec<Filtered>,
    fields: Fields,
    tok_year: Option<BoundToken>,
    tok_month: Option<BoundToken>,
    tok_day: Option<BoundToken>,
    unset_tokens: Vec<BoundToken>,
}

impl Parser {
    fn parse_all(chars: &Chars, raw_tokens: &[Token], order: Order) -> Option<Fields> {
        let mut parser = Self::new(chars, raw_tokens, order);
        parser.run()
    }

    fn new(chars: &Chars, raw_tokens: &[Token], order: Order) -> Self {
        let tokens: Vec<Token> = raw_tokens
            .iter()
            .map(|t| Token {
                text: strip_token(chars, &t.text),
                kind: t.kind,
            })
            .collect();
        let mut filtered: Vec<Filtered> = tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind != Kind::Other)
            .map(|(orig_idx, t)| Filtered {
                text: t.text.clone(),
                kind: t.kind,
                orig_idx,
            })
            .collect();
        reorder_leading_meridians(&mut filtered);
        let ordered_num_directives = compute_num_order(order, &filtered);
        Self {
            order,
            ordered_num_directives,
            tokens,
            filtered,
            fields: Fields::default(),
            tok_year: None,
            tok_month: None,
            tok_day: None,
            unset_tokens: Vec::new(),
        }
    }

    fn run(&mut self) -> Option<Fields> {
        let mut skip_index: Vec<usize> = Vec::new();
        let mut skip_component: Option<Field> = None;
        let mut nothing_to_parse = true;
        for index in 0..self.filtered.len() {
            if skip_index.contains(&index) {
                continue;
            }
            let Some(ftok) = self.filtered.get(index) else {
                continue;
            };
            if is_skip_token(&ftok.text) {
                continue;
            }
            nothing_to_parse = false;
            if !self.step_token(index, &mut skip_index, &mut skip_component) {
                return None;
            }
        }
        if nothing_to_parse {
            return None;
        }
        self.apply_unset_tokens()
    }

    fn step_token(
        &mut self,
        index: usize,
        skip_index: &mut Vec<usize>,
        skip_component: &mut Option<Field>,
    ) -> bool {
        let Some(ftok) = self.filtered.get(index) else {
            return false;
        };
        if let Some(wd_mod) = parse_weekday_mod(&ftok.text) {
            if self.fields.weekday_modifier.is_some() {
                return false;
            }
            self.fields.weekday_modifier = Some(wd_mod);
            return true;
        }
        if self.fields.token_time.is_none() && self.try_time_token(index, skip_index) {
            return true;
        }
        let Some(ftok) = self.filtered.get(index) else {
            return false;
        };
        let tok_text = ftok.text.clone();
        match ftok.kind {
            Kind::Number => {
                let Some(field) = self.parse_number(&tok_text, *skip_component) else {
                    return false;
                };
                if tok_text.len() == 4 && field == Field::Year {
                    *skip_component = Some(Field::Year);
                }
                true
            }
            Kind::Word => self.parse_alpha(&tok_text),
            Kind::Other => false,
        }
    }

    fn try_time_token(&mut self, index: usize, skip_index: &mut Vec<usize>) -> bool {
        let Some(ftok) = self.filtered.get(index) else {
            return false;
        };
        let mut token = ftok.text.clone();
        let mut meridian_index = index + 1;
        if let Some(joined) = self.try_period_time(index, ftok.orig_idx, &token) {
            token = joined;
            skip_index.push(index + 1);
            meridian_index += 1;
        }
        let microsecond = self.find_microsecond(&token, index);
        if microsecond.is_some() {
            meridian_index += 1;
        }
        let meridian = self
            .filtered
            .get(meridian_index)
            .and_then(|t| search_meridian(&t.text));
        if !token.contains(&':') && meridian.is_none() && microsecond.is_none() {
            return false;
        }
        let time_text = match (meridian, microsecond) {
            (Some(m), None) => {
                skip_index.push(meridian_index);
                join_time(&token, None, Some(m))
            }
            (None, Some(us)) => {
                skip_index.push(index + 1);
                join_time(&token, Some(&us), None)
            }
            (Some(m), Some(us)) => {
                skip_index.push(index + 1);
                skip_index.push(meridian_index);
                join_time(&token, Some(&us), Some(m))
            }
            (None, None) => token,
        };
        self.fields.token_time = Some(time_text);
        true
    }

    fn try_period_time(&self, index: usize, orig_idx: usize, token: &[char]) -> Option<Text> {
        let before_period = self
            .tokens
            .get(orig_idx + 1)
            .is_some_and(|t| t.text == ['.']);
        let after_period = orig_idx != 0
            && self
                .tokens
                .get(orig_idx - 1)
                .is_some_and(|t| t.text == ['.']);
        if !before_period || after_period {
            return None;
        }
        let next = self.filtered.get(index + 1)?;
        let next_is_last = index + 1 == self.filtered.len() - 1;
        let ok_after = next_is_last
            || self
                .tokens
                .get(next.orig_idx + 1)
                .is_some_and(|t| t.text != ['.']);
        if !ok_after || !is_hour_minute(token, &next.text) {
            return None;
        }
        let mut joined = Vec::with_capacity(token.len() + 1 + next.text.len());
        joined.extend_from_slice(token);
        joined.push(':');
        joined.extend_from_slice(&next.text);
        Some(joined)
    }

    fn find_microsecond(&self, token: &[char], index: usize) -> Option<Text> {
        let next_text = &self.filtered.get(index + 1)?.text;
        let micro = search_microsecond(next_text)?;
        if !token.contains(&':') {
            return None;
        }
        let pos = self
            .tokens
            .iter()
            .position(|t| t.kind == Kind::Number && t.text == token)?;
        if !self.tokens.get(pos + 1)?.text.contains(&'.') {
            return None;
        }
        Some(micro.to_vec())
    }

    fn parse_number(&mut self, token: &[char], skip_component: Option<Field>) -> Option<Field> {
        let num_order = if skip_component == Some(Field::Year)
            && self.fields.day.is_none()
            && self.fields.month.is_none()
            && !matches!(self.order, Order::Ydm | Order::Ymd)
        {
            [Field::Month, Field::Day, Field::Year]
        } else {
            self.ordered_num_directives
        };
        if self.year_position_passed()
            && let Some(field) = self.try_directives(token, num_order, skip_component, true)
        {
            return Some(field);
        }
        self.try_directives(token, num_order, skip_component, false)
    }

    fn year_position_passed(&self) -> bool {
        let Some(year_pos) = self
            .ordered_num_directives
            .iter()
            .position(|&f| f == Field::Year)
        else {
            return false;
        };
        self.ordered_num_directives
            .get(year_pos + 1..)
            .is_some_and(|after| after.iter().any(|&f| self.has_field_value(f)))
    }

    fn try_directives(
        &mut self,
        token: &[char],
        num_order: [Field; 3],
        skip_component: Option<Field>,
        skip_short_year: bool,
    ) -> Option<Field> {
        for component in num_order {
            if skip_component == Some(component) {
                continue;
            }
            for &dir in directives_for(component) {
                if skip_short_year && dir == NumDir::ShortYear {
                    continue;
                }
                let Some(val) = parse_num_dir(token, dir) else {
                    continue;
                };
                if !self.has_field_value(component) {
                    self.set_number_field(component, val, token);
                    return Some(component);
                }
                if let Some(prev) = self.bound_token(component)
                    && prev.kind == Kind::Number
                    && parse_num_dir(&prev.text, dir).is_none()
                {
                    let displaced = BoundToken {
                        text: prev.text.clone(),
                        kind: prev.kind,
                    };
                    self.unset_tokens.push(displaced);
                    self.set_number_field(component, val, token);
                    return Some(component);
                }
            }
        }
        None
    }

    fn parse_alpha(&mut self, token: &[char]) -> bool {
        if let Some(wd) = directive::weekday_name(token) {
            if self.fields.weekday.is_none() {
                self.fields.weekday = Some(wd);
                return true;
            }
            return false;
        }
        let Some(month) = directive::month_name(token) else {
            return false;
        };
        let Some(prev_month) = self.fields.month else {
            self.fields.month = Some(month);
            self.fields.has_token_month = true;
            self.tok_month = Some(BoundToken {
                text: token.to_vec(),
                kind: Kind::Word,
            });
            return true;
        };
        let can_demote = self.tok_month.as_ref().is_some_and(|m| {
            m.kind == Kind::Number
                && (self.fields.day.is_none()
                    || self
                        .tok_day
                        .as_ref()
                        .is_some_and(|d| self.is_range(&m.text, &d.text)))
        });
        if !can_demote {
            return false;
        }
        self.tok_day = self.tok_month.take();
        self.fields.has_token_day = true;
        self.fields.day = Some(prev_month);
        self.tok_month = Some(BoundToken {
            text: token.to_vec(),
            kind: Kind::Word,
        });
        self.fields.has_token_month = true;
        self.fields.month = Some(month);
        true
    }

    fn apply_unset_tokens(&mut self) -> Option<Fields> {
        let raw_unset = std::mem::take(&mut self.unset_tokens);
        let unset: Vec<BoundToken> = raw_unset
            .into_iter()
            .filter(|u| {
                self.tok_day
                    .as_ref()
                    .is_none_or(|d| !self.is_range(&d.text, &u.text))
            })
            .collect();
        let mut unknown = Vec::new();
        for field in [Field::Year, Field::Month, Field::Day] {
            if !self.has_field_value(field) {
                unknown.push(field);
            }
        }
        if unset.len() > unknown.len() {
            return None;
        }
        for attr in unknown {
            for u in &unset {
                if u.kind == Kind::Number {
                    let val = parse_digits_u32(&u.text)?;
                    match attr {
                        Field::Year => {
                            self.fields.year = (val != 0).then_some(val as i32);
                            self.fields.has_token_year = true;
                            self.fields.year_is_two_digit = false;
                        }
                        Field::Month => {
                            self.fields.month = (val != 0).then_some(val);
                            self.fields.has_token_month = true;
                        }
                        Field::Day => {
                            self.fields.day = (val != 0).then_some(val);
                            self.fields.has_token_day = true;
                        }
                    }
                }
            }
        }
        Some(std::mem::take(&mut self.fields))
    }

    fn is_range(&self, first: &[char], last: &[char]) -> bool {
        let len = self.tokens.len();
        if len < 3 {
            return false;
        }
        (0..len - 2).any(|i| {
            self.tokens.get(i).is_some_and(|t| t.text == first)
                && self.is_dash(i + 1)
                && self.tokens.get(i + 2).is_some_and(|t| t.text == last)
                && (i == 0 || !self.is_dash(i - 1))
                && !self.is_dash(i + 3)
        })
    }

    fn is_dash(&self, index: usize) -> bool {
        let Some(tok) = self.tokens.get(index) else {
            return false;
        };
        let rest = match tok.text.iter().position(|&c| c != '.') {
            Some(pos) => tok.text.get(pos..).unwrap_or(&[]),
            None => &[],
        };
        matches!(rest, ['-'] | ['\u{2013}'])
    }

    fn has_field_value(&self, field: Field) -> bool {
        match field {
            Field::Year => self.fields.year.is_some(),
            Field::Month => self.fields.month.is_some(),
            Field::Day => self.fields.day.is_some(),
        }
    }

    fn bound_token(&self, field: Field) -> Option<&BoundToken> {
        match field {
            Field::Year => self.tok_year.as_ref(),
            Field::Month => self.tok_month.as_ref(),
            Field::Day => self.tok_day.as_ref(),
        }
    }

    fn set_number_field(&mut self, field: Field, val: i32, token: &[char]) {
        let bound = BoundToken {
            text: token.to_vec(),
            kind: Kind::Number,
        };
        match field {
            Field::Year => {
                self.fields.year = Some(val);
                self.fields.has_token_year = true;
                self.fields.year_is_two_digit = token.len() == 2;
                self.tok_year = Some(bound);
            }
            Field::Month => {
                self.fields.month = Some(val as u32);
                self.fields.has_token_month = true;
                self.tok_month = Some(bound);
            }
            Field::Day => {
                self.fields.day = Some(val as u32);
                self.fields.has_token_day = true;
                self.tok_day = Some(bound);
            }
        }
    }
}

fn strip_token(chars: &Chars, text: &[char]) -> Text {
    let Some(start) = text.iter().position(|&c| !chars.is_space(c)) else {
        return Vec::new();
    };
    let end = text
        .iter()
        .rposition(|&c| !chars.is_space(c))
        .map_or(start, |i| i + 1);
    text.get(start..end).map_or_else(Vec::new, <[char]>::to_vec)
}

fn reorder_leading_meridians(filtered: &mut [Filtered]) {
    for i in 0..filtered.len().saturating_sub(1) {
        let prec_has_colon = i > 0 && filtered.get(i - 1).is_some_and(|t| t.text.contains(&':'));
        let cur_is_meridian = filtered
            .get(i)
            .is_some_and(|t| matches!(t.text.as_slice(), ['a', 'm'] | ['p', 'm']));
        let next_has_colon = filtered.get(i + 1).is_some_and(|t| t.text.contains(&':'));
        if cur_is_meridian
            && next_has_colon
            && !prec_has_colon
            && let Some((left, right)) = filtered.split_at_mut_checked(i + 1)
            && let (Some(a), Some(b)) = (left.last_mut(), right.first_mut())
        {
            std::mem::swap(a, b);
        }
    }
}

fn compute_num_order(order: Order, filtered: &[Filtered]) -> [Field; 3] {
    if filtered.iter().any(|t| t.kind == Kind::Word) {
        return order.parts();
    }
    let mut lens = [0usize; 2];
    let mut count = 0usize;
    for t in filtered {
        if t.kind == Kind::Number && !t.text.is_empty() && t.text.iter().all(char::is_ascii_digit) {
            if let Some(slot) = lens.get_mut(count) {
                *slot = t.text.len();
            }
            count += 1;
        }
    }
    let [a, b] = lens;
    if count == 2 && a.min(b) <= 2 && a.max(b) == 4 {
        return [Field::Month, Field::Day, Field::Year];
    }
    order.parts()
}

fn is_skip_token(s: &[char]) -> bool {
    matches!(
        s,
        ['t'] | ['y', 'e', 'a', 'r'] | ['h', 'o', 'u', 'r'] | ['m', 'i', 'n', 'u', 't', 'e']
    )
}

fn parse_weekday_mod(s: &[char]) -> Option<WeekdayMod> {
    match s {
        ['l', 'a', 's', 't'] => Some(WeekdayMod::Last),
        ['t', 'h', 'i', 's'] => Some(WeekdayMod::This),
        ['n', 'e', 'x', 't'] => Some(WeekdayMod::Next),
        _ => None,
    }
}

fn is_hour_minute(hour: &[char], minute: &[char]) -> bool {
    let hour_ok = match hour {
        [d] => d.is_ascii_digit(),
        [a, b] => {
            (matches!(a, '0' | '1') && b.is_ascii_digit()) || (*a == '2' && matches!(b, '0'..='3'))
        }
        _ => false,
    };
    let minute_ok = matches!(minute, [a, b] if matches!(a, '0'..='5') && b.is_ascii_digit());
    hour_ok && minute_ok
}

fn search_microsecond(s: &[char]) -> Option<&[char]> {
    let start = s.iter().position(char::is_ascii_digit)?;
    let tail = s.get(start..)?;
    let len = tail
        .iter()
        .take(6)
        .take_while(|c| c.is_ascii_digit())
        .count();
    tail.get(..len)
}

fn search_meridian(s: &[char]) -> Option<[char; 2]> {
    s.windows(2).find_map(|w| match w {
        ['a', 'm'] => Some(['a', 'm']),
        ['p', 'm'] => Some(['p', 'm']),
        _ => None,
    })
}

fn join_time(token: &[char], micro: Option<&[char]>, meridian: Option<[char; 2]>) -> Text {
    let mut out = token.to_vec();
    if let Some(us) = micro {
        out.push('.');
        out.extend_from_slice(us);
    }
    if let Some(m) = meridian {
        out.push(' ');
        out.extend_from_slice(&m);
    }
    out
}

fn directives_for(field: Field) -> &'static [NumDir] {
    match field {
        Field::Month => &[NumDir::Month],
        Field::Day => &[NumDir::Day],
        Field::Year => &[NumDir::ShortYear, NumDir::LongYear],
    }
}

fn parse_num_dir(token: &[char], dir: NumDir) -> Option<i32> {
    match dir {
        NumDir::Month => directive::month(token).map(|v| v as i32),
        NumDir::Day => directive::day(token).map(|v| v as i32),
        NumDir::ShortYear => directive::short_year(token),
        NumDir::LongYear => directive::long_year(token),
    }
}

fn parse_digits_u32(token: &[char]) -> Option<u32> {
    if token.is_empty() {
        return None;
    }
    let mut val = 0u32;
    for &c in token {
        if !c.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(c as u32 - '0' as u32)?;
    }
    Some(val)
}

#[cfg(test)]
mod tests {
    use crate::chars::{Chars, text_of};
    use crate::moment::Moment;
    use crate::options::{Field, Options, Order, Parts};

    use super::{Request, read_absolute};

    fn dt(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
        micro: u32,
    ) -> Moment {
        Moment {
            year,
            month,
            day,
            hour,
            minute,
            second,
            micro,
        }
    }

    #[test]
    fn parses_dates_ranges_and_times() {
        let chars = Chars::ascii();
        let now = dt(2026, 5, 10, 8, 0, 0, 0);
        let opts = Options::plain();

        let parse = |s: &str, order: Order, options: &Options| {
            let text = text_of(s);
            let mut now_fn = || Ok(now);
            read_absolute(
                &chars,
                Request {
                    text: &text,
                    order,
                    options,
                    now: &mut now_fn,
                },
            )
            .ok()
            .flatten()
        };

        assert_eq!(
            parse("2017-06-22 13.20", Order::Dmy, &opts).map(|r| r.moment),
            Some(dt(2017, 6, 22, 13, 20, 0, 0))
        );
        assert_eq!(
            parse("June 12-14, 2021", Order::Mdy, &opts).map(|r| r.moment),
            Some(dt(2021, 6, 12, 0, 0, 0, 0))
        );
        assert_eq!(
            parse("12-14 June 2021", Order::Mdy, &opts).map(|r| r.moment),
            Some(dt(2021, 6, 12, 0, 0, 0, 0))
        );
        assert_eq!(
            parse("2021-01-02 03:04:05.678 pm", Order::Mdy, &opts).map(|r| (r.moment, r.parts)),
            Some((
                dt(2021, 1, 2, 15, 4, 5, 678_000),
                Parts::default()
                    .with(Field::Year)
                    .with(Field::Month)
                    .with(Field::Day)
                    .with_time()
            ))
        );
        assert_eq!(
            parse("pm 02:26", Order::Mdy, &opts).map(|r| r.moment),
            Some(dt(2026, 5, 10, 14, 26, 0, 0))
        );
        assert!(parse("January February", Order::Mdy, &opts).is_none());
        assert!(parse("Monday Tuesday", Order::Mdy, &opts).is_none());
    }

    #[test]
    fn swaps_dm_when_order_is_set() {
        let chars = Chars::ascii();
        let now = dt(2026, 5, 10, 8, 0, 0, 0);
        let mut opts = Options::plain();
        let text = text_of("2021-01-13");

        let mut now_fn = || Ok(now);
        assert!(
            read_absolute(
                &chars,
                Request {
                    text: &text,
                    order: Order::Ydm,
                    options: &opts,
                    now: &mut now_fn,
                },
            )
            .ok()
            .flatten()
            .is_none()
        );

        opts.order_is_set = true;
        let res = read_absolute(
            &chars,
            Request {
                text: &text,
                order: Order::Ydm,
                options: &opts,
                now: &mut now_fn,
            },
        );
        assert_eq!(
            res.ok().flatten().map(|r| r.moment),
            Some(dt(2021, 1, 13, 0, 0, 0, 0))
        );
    }
}
