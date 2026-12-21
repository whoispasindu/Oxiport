//! Resolution of parsed date/time fields into a final [`Moment`], period, and parts set.

use crate::chars::{Chars, Text};
use crate::directive;
use crate::moment::{self, Moment};
use crate::options::{DatesFrom, Field, Options, Parts, Prefer};
use crate::stop::{Step, Stop};

/// A parsed naive date/time together with its period and present-parts bitset.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reading {
    /// Resolved naive date and time.
    pub moment: Moment,
    /// Granularity period: `"time"`, `"day"`, `"week"`, `"month"`, or `"year"`.
    pub period: &'static str,
    /// Date/time parts present in the input.
    pub parts: Parts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WeekdayMod {
    Last,
    This,
    Next,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Fields {
    pub year: Option<i32>,
    pub month: Option<u32>,
    pub day: Option<u32>,
    pub has_token_year: bool,
    pub year_is_two_digit: bool,
    pub has_token_month: bool,
    pub has_token_day: bool,
    pub weekday: Option<u32>,
    pub weekday_modifier: Option<WeekdayMod>,
    pub token_time: Option<Text>,
}

pub(crate) enum Initial {
    Ok(Moment, Moment),
    Missing,
    Invalid,
}

pub(crate) fn initial(
    chars: &Chars,
    fields: &Fields,
    options: &Options,
    now_fn: &mut dyn FnMut() -> Step<Moment>,
) -> Step<Initial> {
    if fails_strict_parsing(fields, options) {
        return Ok(Initial::Missing);
    }
    let now = match options.base {
        Some(base) => base,
        None => now_fn()?,
    };
    let clock = match &fields.token_time {
        Some(text) => match directive::clock(chars, text) {
            Some(c) => Some(c),
            None => return Ok(Initial::Invalid),
        },
        None => None,
    };
    let candidate = Moment {
        year: fields.year.unwrap_or(now.year),
        month: fields.month.unwrap_or(now.month),
        day: fields.day.unwrap_or(now.day),
        hour: clock.map_or(0, |c| c.hour),
        minute: clock.map_or(0, |c| c.minute),
        second: clock.map_or(0, |c| c.second),
        micro: clock.map_or(0, |c| c.micro),
    };
    match build_datetime(fields, candidate, options)? {
        Some(dt) => Ok(Initial::Ok(dt, now)),
        None => Ok(Initial::Invalid),
    }
}

pub(crate) fn finalize(
    fields: &mut Fields,
    dateobj: Moment,
    now: Moment,
    options: &Options,
) -> Step<Option<Reading>> {
    let Some(dateobj) = correct_for_time_frame(fields, dateobj, now, options)? else {
        return Ok(None);
    };
    let dateobj = correct_for_month(fields, dateobj, now, options);
    let dateobj = correct_for_day(fields, dateobj, now, options);
    Ok(Some(Reading {
        moment: dateobj,
        period: get_period(fields, options),
        parts: get_parts(fields),
    }))
}

fn fails_strict_parsing(fields: &Fields, options: &Options) -> bool {
    let is_missing = |f: Field| match f {
        Field::Year => fields.year.is_none(),
        Field::Month => fields.month.is_none(),
        Field::Day => fields.day.is_none(),
    };
    let any_missing = is_missing(Field::Day) || is_missing(Field::Month) || is_missing(Field::Year);
    if options.strict_parsing && any_missing {
        return true;
    }
    any_missing && options.require.iter().copied().any(is_missing)
}

fn build_datetime(fields: &Fields, dt: Moment, options: &Options) -> Step<Option<Moment>> {
    if dt.is_valid() {
        return Ok(Some(dt));
    }
    if !(1..=9999).contains(&dt.year) {
        return Err(Stop::Decline);
    }
    if !(1..=12).contains(&dt.month) {
        return Ok(None);
    }
    if !fields.has_token_day && fields.weekday.is_none() {
        let day = moment::days_in_month(dt.year, dt.month);
        return Ok(Some(Moment { day, ..dt }));
    }
    if !fields.has_token_year && dt.day == 29 && dt.month == 2 && !moment::is_leap(dt.year) {
        let year = correct_leap_year(options.dates_from, dt.year)?;
        return Ok(Some(Moment { year, ..dt }));
    }
    Ok(None)
}

fn correct_leap_year(dates_from: DatesFrom, year: i32) -> Step<i32> {
    let chosen = match dates_from {
        DatesFrom::Future => moment::next_leap(year),
        DatesFrom::Past => moment::previous_leap(year),
        DatesFrom::Current => {
            let next = moment::next_leap(year);
            let prev = moment::previous_leap(year);
            if next.saturating_sub(year) < year.saturating_sub(prev) {
                next
            } else {
                prev
            }
        }
    };
    if (1..=9999).contains(&chosen) {
        Ok(chosen)
    } else {
        Err(Stop::Decline)
    }
}

fn correct_for_time_frame(
    fields: &mut Fields,
    mut dt: Moment,
    now: Moment,
    options: &Options,
) -> Step<Option<Moment>> {
    let Some(shifted) = adjust_weekday(fields, dt, options)? else {
        return Ok(None);
    };
    dt = shifted;
    dt = adjust_missing_year(fields, dt, now, options)?;
    let Some(shifted) = adjust_two_digit_year(fields, dt, now, options)? else {
        return Ok(None);
    };
    dt = shifted;
    dt = adjust_time_only(fields, dt, now, options)?;
    Ok(Some(dt))
}

fn adjust_weekday(fields: &mut Fields, dt: Moment, options: &Options) -> Step<Option<Moment>> {
    if let Some(target) = fields.weekday
        && !fields.has_token_year
        && !fields.has_token_month
        && !fields.has_token_day
    {
        let cur = dt.weekday();
        let steps_forward = (target + 7 - cur) % 7;
        let steps_back = (cur + 7 - target) % 7;
        let steps: i64 = match fields.weekday_modifier {
            Some(WeekdayMod::Next) => i64::from(if steps_forward == 0 { 7 } else { steps_forward }),
            Some(WeekdayMod::This) => i64::from(steps_forward),
            Some(WeekdayMod::Last) => -i64::from(if steps_back == 0 { 7 } else { steps_back }),
            None => match options.dates_from {
                DatesFrom::Future => i64::from(if steps_forward == 0 { 7 } else { steps_forward }),
                DatesFrom::Past => -i64::from(if steps_back == 0 { 7 } else { steps_back }),
                DatesFrom::Current => -i64::from(steps_back),
            },
        };
        let shifted = dt.add_days(steps).ok_or(Stop::Decline)?;
        fields.has_token_month = true;
        return Ok(Some(shifted));
    }
    if fields.weekday_modifier.is_some() && (fields.weekday.is_none() || !fields.has_token_day) {
        return Ok(None);
    }
    Ok(Some(dt))
}

fn adjust_missing_year(
    fields: &Fields,
    dt: Moment,
    now: Moment,
    options: &Options,
) -> Step<Moment> {
    if fields.month.is_none() || fields.year.is_some() {
        return Ok(dt);
    }
    let cmp_dt = correct_for_day(fields, dt, now, options);
    let target_year = if now < cmp_dt {
        if options.dates_from == DatesFrom::Past {
            dt.year - 1
        } else {
            return Ok(dt);
        }
    } else if options.dates_from == DatesFrom::Future {
        dt.year + 1
    } else {
        return Ok(dt);
    };
    if !(1..=9999).contains(&target_year) {
        return Err(Stop::Decline);
    }
    let candidate = Moment {
        year: target_year,
        ..dt
    };
    if candidate.is_valid() {
        Ok(candidate)
    } else if dt.day == 29 && dt.month == 2 {
        let valid_year = correct_leap_year(options.dates_from, dt.year)?;
        Ok(Moment {
            year: valid_year,
            ..dt
        })
    } else {
        Err(Stop::Decline)
    }
}

fn adjust_two_digit_year(
    fields: &Fields,
    dt: Moment,
    now: Moment,
    options: &Options,
) -> Step<Option<Moment>> {
    if !fields.year_is_two_digit {
        return Ok(Some(dt));
    }
    let target_year = if now < dt {
        if options.dates_from == DatesFrom::Past {
            dt.year - 100
        } else {
            return Ok(Some(dt));
        }
    } else if options.dates_from == DatesFrom::Future {
        dt.year + 100
    } else {
        return Ok(Some(dt));
    };
    if !(1..=9999).contains(&target_year) {
        return Err(Stop::Decline);
    }
    let candidate = Moment {
        year: target_year,
        ..dt
    };
    Ok(candidate.is_valid().then_some(candidate))
}

fn adjust_time_only(fields: &Fields, dt: Moment, now: Moment, options: &Options) -> Step<Moment> {
    let time_only = fields.token_time.is_some()
        && !fields.has_token_year
        && !fields.has_token_month
        && !fields.has_token_day
        && fields.weekday.is_none();
    if !time_only || options.dates_from == DatesFrom::Current {
        return Ok(dt);
    }
    if options.base.is_some() {
        return Err(Stop::Decline);
    }
    if options.dates_from == DatesFrom::Past && now < dt {
        return dt.add_days(-1).ok_or(Stop::Decline);
    }
    if options.dates_from == DatesFrom::Future && now > dt {
        return dt.add_days(1).ok_or(Stop::Decline);
    }
    Ok(dt)
}

fn correct_for_month(fields: &Fields, dt: Moment, now: Moment, options: &Options) -> Moment {
    if fields.has_token_month {
        return dt;
    }
    let month = match options.month_of_year {
        Prefer::First => 1,
        Prefer::Last => 12,
        Prefer::Current => now.month,
    };
    let candidate = Moment { month, ..dt };
    if candidate.is_valid() {
        candidate
    } else {
        Moment { month: 12, ..dt }
    }
}

fn correct_for_day(fields: &Fields, dt: Moment, now: Moment, options: &Options) -> Moment {
    if fields.has_token_day || fields.weekday.is_some() || fields.token_time.is_some() {
        return dt;
    }
    let last = moment::days_in_month(dt.year, dt.month);
    let day = match options.day_of_month {
        Prefer::First => 1,
        Prefer::Last => last,
        Prefer::Current => now.day.min(last),
    };
    Moment { day, ..dt }
}

fn get_period(fields: &Fields, options: &Options) -> &'static str {
    if options.time_as_period && fields.token_time.is_some() {
        return "time";
    }
    if fields.token_time.is_some() || fields.day.is_some() {
        return "day";
    }
    if fields.month.is_some() {
        return "month";
    }
    if fields.year.is_some() {
        return "year";
    }
    "day"
}

fn get_parts(fields: &Fields) -> Parts {
    let mut parts = Parts::default();
    let mut any_date = false;
    if fields.year.is_some() {
        parts = parts.with(Field::Year);
        any_date = true;
    }
    if fields.month.is_some() {
        parts = parts.with(Field::Month);
        any_date = true;
    }
    if fields.day.is_some() {
        parts = parts.with(Field::Day);
        any_date = true;
    }
    if !any_date && (fields.weekday.is_some() || fields.token_time.is_some()) {
        parts = parts.with(Field::Year).with(Field::Month).with(Field::Day);
    }
    if fields.token_time.is_some() {
        parts = parts.with_time();
    }
    parts
}

#[cfg(test)]
mod tests {
    use crate::chars::{Chars, text_of};
    use crate::moment::Moment;
    use crate::options::{DatesFrom, Field, Options, Parts, Prefer};
    use crate::stop::{Step, Stop};

    use super::{Fields, Initial, Reading, WeekdayMod, finalize, initial};

    fn dt(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Moment {
        Moment {
            year,
            month,
            day,
            hour,
            minute,
            second: 0,
            micro: 0,
        }
    }

    fn run(
        chars: &Chars,
        fields: &mut Fields,
        opts: &Options,
        now: Moment,
    ) -> Step<Option<Reading>> {
        let mut get_now = || Ok(now);
        match initial(chars, fields, opts, &mut get_now)? {
            Initial::Ok(init_dt, got_now) => finalize(fields, init_dt, got_now, opts),
            Initial::Missing | Initial::Invalid => Ok(None),
        }
    }

    #[test]
    fn feb29_and_month_preferences() {
        let chars = Chars::ascii();
        let now = dt(2023, 1, 31, 10, 0);
        let mut opts = Options::plain();
        opts.dates_from = DatesFrom::Past;
        let mut fields = Fields {
            month: Some(2),
            day: Some(29),
            has_token_month: true,
            has_token_day: true,
            ..Fields::default()
        };
        let res = run(&chars, &mut fields, &opts, now);
        assert_eq!(
            res.ok().flatten(),
            Some(Reading {
                moment: dt(2020, 2, 29, 0, 0),
                period: "day",
                parts: Parts::default().with(Field::Month).with(Field::Day),
            })
        );

        let mut month_only = Fields {
            month: Some(2),
            has_token_month: true,
            ..Fields::default()
        };
        opts.dates_from = DatesFrom::Current;
        opts.day_of_month = Prefer::First;
        let res = run(&chars, &mut month_only, &opts, now);
        assert_eq!(
            res.ok().flatten().map(|r| (r.moment, r.period)),
            Some((dt(2023, 2, 1, 0, 0), "month"))
        );
    }

    #[test]
    fn weekday_and_time_only_decline() {
        let chars = Chars::ascii();
        let now = dt(2026, 12, 21, 12, 0);
        let mut opts = Options::plain();
        let mut wd = Fields {
            weekday: Some(0),
            weekday_modifier: Some(WeekdayMod::Next),
            ..Fields::default()
        };
        let res = run(&chars, &mut wd, &opts, now);
        assert_eq!(
            res.ok().flatten().map(|r| r.moment),
            Some(dt(2026, 12, 28, 0, 0))
        );

        opts.base = Some(now);
        opts.dates_from = DatesFrom::Past;
        let mut time_only = Fields {
            token_time: Some(text_of("15:00")),
            ..Fields::default()
        };
        assert!(matches!(
            run(&chars, &mut time_only, &opts, now),
            Err(Stop::Decline)
        ));
    }
}
