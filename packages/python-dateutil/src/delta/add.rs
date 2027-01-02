//! Adding a `relativedelta` to a date or datetime.

use crate::cal::{
    MAX_ORDINAL, MAX_YEAR, MIN_ORDINAL, MIN_YEAR, days_in_month, from_ordinal, is_leap, to_ordinal,
    weekday_from_ordinal,
};
use crate::dt::{DateParts, WallTime};

const MAX_TIMEDELTA_DAYS: i128 = 999_999_999;
const US_PER_SEC: i128 = 1_000_000;
const US_PER_DAY: i128 = 86_400 * US_PER_SEC;

/// Pure integer fields extracted from a `relativedelta` instance.
#[derive(Debug, Clone, Copy)]
pub struct DeltaFields {
    pub years: i64,
    pub months: i64,
    pub days: i64,
    pub leapdays: i64,
    pub hours: i64,
    pub minutes: i64,
    pub seconds: i64,
    pub microseconds: i64,
    pub year: Option<i64>,
    pub month: Option<i64>,
    pub day: Option<i64>,
    pub weekday: Option<(i64, i64)>,
    pub hour: Option<i64>,
    pub minute: Option<i64>,
    pub second: Option<i64>,
    pub microsecond: Option<i64>,
    pub has_time: bool,
}

fn resolve_ymd(fields: &DeltaFields, base: DateParts) -> Option<(i32, u8, u8)> {
    let base_year = match fields.year {
        Some(y) if y != 0 => y,
        _ => i64::from(base.year),
    };
    let mut year = base_year.checked_add(fields.years)?;
    let mut month = match fields.month {
        Some(m) if m != 0 => m,
        _ => i64::from(base.month),
    };
    if fields.months != 0 {
        if !(1..=12).contains(&fields.months.checked_abs()?) {
            return None;
        }
        month = month.checked_add(fields.months)?;
        if month > 12 {
            year = year.checked_add(1)?;
            month -= 12;
        } else if month < 1 {
            year = year.checked_sub(1)?;
            month += 12;
        }
    }
    let year_i32 = i32::try_from(year).ok()?;
    let month_u8 = u8::try_from(month).ok()?;
    if !(MIN_YEAR..=MAX_YEAR).contains(&year_i32) || !(1..=12).contains(&month_u8) {
        return None;
    }
    let max_day = i64::from(days_in_month(year_i32, month_u8));
    let raw_day = match fields.day {
        Some(d) if d != 0 => d,
        _ => i64::from(base.day),
    };
    let day = raw_day.min(max_day);
    (day >= 1).then_some((year_i32, month_u8, day as u8))
}

fn apply_weekday(ord: i32, weekday: Option<(i64, i64)>) -> Option<i32> {
    let Some((wd, nth)) = weekday else {
        return Some(ord);
    };
    let abs_nth = nth.checked_abs()?;
    let base_jump = abs_nth.checked_sub(1)?.checked_mul(7)?;
    let cur_wd = i64::from(weekday_from_ordinal(ord));
    let jump = if nth > 0 {
        base_jump.checked_add((7i64.checked_sub(cur_wd)?.checked_add(wd)?).rem_euclid(7))?
    } else {
        let delta = cur_wd.checked_sub(wd)?.rem_euclid(7);
        base_jump.checked_add(delta)?.checked_neg()?
    };
    if !(-MAX_TIMEDELTA_DAYS..=MAX_TIMEDELTA_DAYS).contains(&i128::from(jump)) {
        return None;
    }
    let next = i32::try_from(i64::from(ord).checked_add(jump)?).ok()?;
    (MIN_ORDINAL..=MAX_ORDINAL).contains(&next).then_some(next)
}

fn delta_microseconds(fields: &DeltaFields, year: i32, month: u8) -> Option<i128> {
    let extra_days = if fields.leapdays != 0 && month > 2 && is_leap(year) {
        fields.days.checked_add(fields.leapdays)?
    } else {
        fields.days
    };
    let delta_us = i128::from(extra_days) * US_PER_DAY
        + i128::from(fields.hours) * 3_600 * US_PER_SEC
        + i128::from(fields.minutes) * 60 * US_PER_SEC
        + i128::from(fields.seconds) * US_PER_SEC
        + i128::from(fields.microseconds);
    let td_days = delta_us.div_euclid(US_PER_DAY);
    (-MAX_TIMEDELTA_DAYS..=MAX_TIMEDELTA_DAYS)
        .contains(&td_days)
        .then_some(delta_us)
}

/// Applies `fields` to a `WallTime`, returning the resulting `WallTime`.
pub fn add_to_datetime(fields: &DeltaFields, base: WallTime) -> Option<WallTime> {
    let (year, month, day) = resolve_ymd(
        fields,
        DateParts {
            year: base.year,
            month: base.month,
            day: base.day,
        },
    )?;
    let hour = fields.hour.unwrap_or(i64::from(base.hour));
    let minute = fields.minute.unwrap_or(i64::from(base.minute));
    let second = fields.second.unwrap_or(i64::from(base.second));
    let microsecond = fields.microsecond.unwrap_or(i64::from(base.microsecond));
    if !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
        || !(0..=999_999).contains(&microsecond)
    {
        return None;
    }
    let delta_us = delta_microseconds(fields, year, month)?;
    let base_ord = to_ordinal(year, month, day)?;
    let base_time_us = (i128::from(hour) * 3_600 + i128::from(minute) * 60 + i128::from(second))
        * US_PER_SEC
        + i128::from(microsecond);
    let total_us = i128::from(base_ord) * US_PER_DAY + base_time_us + delta_us;
    let ord = i32::try_from(total_us.div_euclid(US_PER_DAY)).ok()?;
    if !(MIN_ORDINAL..=MAX_ORDINAL).contains(&ord) {
        return None;
    }
    let ord = apply_weekday(ord, fields.weekday)?;
    let (ry, rm, rd) = from_ordinal(ord)?;
    let rem_us = total_us.rem_euclid(US_PER_DAY);
    let rem_secs = (rem_us / US_PER_SEC) as u32;
    Some(WallTime {
        year: ry,
        month: rm,
        day: rd,
        hour: (rem_secs / 3_600) as u8,
        minute: ((rem_secs % 3_600) / 60) as u8,
        second: (rem_secs % 60) as u8,
        microsecond: (rem_us % US_PER_SEC) as u32,
    })
}

/// Applies date-only `fields` to a `DateParts`.
pub fn add_to_date(fields: &DeltaFields, base: DateParts) -> Option<DateParts> {
    if fields.hour.is_some()
        || fields.minute.is_some()
        || fields.second.is_some()
        || fields.microsecond.is_some()
        || fields.hours != 0
        || fields.minutes != 0
        || fields.seconds != 0
        || fields.microseconds != 0
    {
        return None;
    }
    let (year, month, day) = resolve_ymd(fields, base)?;
    let extra_days = if fields.leapdays != 0 && month > 2 && is_leap(year) {
        fields.days.checked_add(fields.leapdays)?
    } else {
        fields.days
    };
    if !(-MAX_TIMEDELTA_DAYS..=MAX_TIMEDELTA_DAYS).contains(&i128::from(extra_days)) {
        return None;
    }
    let ord =
        i32::try_from(i64::from(to_ordinal(year, month, day)?).checked_add(extra_days)?).ok()?;
    if !(MIN_ORDINAL..=MAX_ORDINAL).contains(&ord) {
        return None;
    }
    let ord = apply_weekday(ord, fields.weekday)?;
    let (ry, rm, rd) = from_ordinal(ord)?;
    Some(DateParts {
        year: ry,
        month: rm,
        day: rd,
    })
}

#[cfg(test)]
mod tests {
    use super::{DeltaFields, add_to_date, add_to_datetime};
    use crate::dt::{DateParts, WallTime};

    fn empty_delta() -> DeltaFields {
        DeltaFields {
            years: 0,
            months: 0,
            days: 0,
            leapdays: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
            microseconds: 0,
            year: None,
            month: None,
            day: None,
            weekday: None,
            hour: None,
            minute: None,
            second: None,
            microsecond: None,
            has_time: false,
        }
    }

    #[test]
    fn month_clamping_and_weekdays() {
        let mut d = empty_delta();
        d.months = 1;
        assert_eq!(
            add_to_date(
                &d,
                DateParts {
                    year: 2003,
                    month: 1,
                    day: 31
                }
            ),
            Some(DateParts {
                year: 2003,
                month: 2,
                day: 28
            })
        );
        let mut wd = empty_delta();
        wd.day = Some(31);
        wd.weekday = Some((4, -1));
        assert_eq!(
            add_to_date(
                &wd,
                DateParts {
                    year: 2003,
                    month: 9,
                    day: 17
                }
            ),
            Some(DateParts {
                year: 2003,
                month: 9,
                day: 26
            })
        );
    }

    #[test]
    fn hours_and_weekday() {
        let mut shift = empty_delta();
        shift.hours = 25;
        shift.day = Some(1);
        shift.weekday = Some((0, 1));
        shift.has_time = true;
        assert_eq!(
            add_to_datetime(
                &shift,
                WallTime {
                    year: 2018,
                    month: 4,
                    day: 9,
                    hour: 13,
                    minute: 37,
                    second: 0,
                    microsecond: 0
                }
            ),
            Some(WallTime {
                year: 2018,
                month: 4,
                day: 2,
                hour: 14,
                minute: 37,
                second: 0,
                microsecond: 0
            })
        );
    }
}
