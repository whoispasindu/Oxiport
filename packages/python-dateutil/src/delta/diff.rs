//! The difference between two dates or datetimes as a `relativedelta`.

use crate::cal::{MAX_YEAR, MIN_YEAR, days_in_month, to_ordinal};
use crate::dt::WallTime;

const US_PER_SEC: i128 = 1_000_000;
const US_PER_DAY: i128 = 86_400 * US_PER_SEC;

/// Normalized relative difference between two dates or datetimes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffResult {
    pub years: i64,
    pub months: i64,
    pub days: i64,
    pub hours: i64,
    pub minutes: i64,
    pub seconds: i64,
    pub microseconds: i64,
    pub has_time: i64,
}

fn split_months(months: i64) -> (i64, i64) {
    if months.abs() > 11 {
        let s = months.signum();
        ((months.abs() / 12) * s, (months.abs() % 12) * s)
    } else {
        (0, months)
    }
}

fn shift_months(base: WallTime, months: i64) -> Option<WallTime> {
    let (years, rem) = split_months(months);
    let mut y = i64::from(base.year) + years;
    let mut m = i64::from(base.month) + rem;
    if m > 12 {
        y += 1;
        m -= 12;
    } else if m < 1 {
        y -= 1;
        m += 12;
    }
    let y_i32 = i32::try_from(y).ok()?;
    let m_u8 = u8::try_from(m).ok()?;
    if !(MIN_YEAR..=MAX_YEAR).contains(&y_i32) || !(1..=12).contains(&m_u8) {
        return None;
    }
    let d = base.day.min(days_in_month(y_i32, m_u8));
    Some(WallTime {
        year: y_i32,
        month: m_u8,
        day: d,
        ..base
    })
}

fn normalize_diff(months: i64, total_us: i128) -> Option<DiffResult> {
    let mut seconds = i64::try_from(total_us.div_euclid(US_PER_SEC)).ok()?;
    let microseconds = total_us.rem_euclid(US_PER_SEC) as i64;
    let mut minutes = 0i64;
    let mut hours = 0i64;
    let mut days = 0i64;
    let (mut years, mut rem_months) = split_months(months);
    if seconds.abs() > 59 {
        minutes += seconds / 60;
        seconds %= 60;
    }
    if minutes.abs() > 59 {
        hours += minutes / 60;
        minutes %= 60;
    }
    if hours.abs() > 23 {
        days += hours / 24;
        hours %= 24;
    }
    if rem_months.abs() > 11 {
        years += rem_months / 12;
        rem_months %= 12;
    }
    let has_time = i64::from(hours != 0 || minutes != 0 || seconds != 0 || microseconds != 0);
    Some(DiffResult {
        years,
        months: rem_months,
        days,
        hours,
        minutes,
        seconds,
        microseconds,
        has_time,
    })
}

/// Computes `relativedelta(dt1, dt2)` for two wall-clock instants.
pub fn diff_walls(w1: WallTime, w2: WallTime) -> Option<DiffResult> {
    let mut months = i64::from(w1.year - w2.year) * 12 + i64::from(w1.month) - i64::from(w2.month);
    let mut dtm = shift_months(w2, months)?;
    if w1 < w2 {
        while w1 > dtm {
            months += 1;
            dtm = shift_months(w2, months)?;
        }
    } else {
        while w1 < dtm {
            months -= 1;
            dtm = shift_months(w2, months)?;
        }
    }
    let ord1 = to_ordinal(w1.year, w1.month, w1.day)?;
    let ordm = to_ordinal(dtm.year, dtm.month, dtm.day)?;
    let t1 = i128::from(w1.hour) * 3_600 + i128::from(w1.minute) * 60 + i128::from(w1.second);
    let tm = i128::from(dtm.hour) * 3_600 + i128::from(dtm.minute) * 60 + i128::from(dtm.second);
    let total_us = i128::from(ord1 - ordm) * US_PER_DAY
        + (t1 - tm) * US_PER_SEC
        + (i128::from(w1.microsecond) - i128::from(dtm.microsecond));
    normalize_diff(months, total_us)
}

#[cfg(test)]
mod tests {
    use super::{DiffResult, diff_walls};
    use crate::dt::WallTime;

    #[test]
    fn diff_and_negative_microseconds() {
        let a = WallTime {
            year: 2003,
            month: 1,
            day: 31,
            hour: 23,
            minute: 59,
            second: 59,
            microsecond: 0,
        };
        let b = WallTime {
            year: 2003,
            month: 3,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            microsecond: 0,
        };
        assert_eq!(
            diff_walls(a, b),
            Some(DiffResult {
                years: 0,
                months: -1,
                days: 0,
                hours: 0,
                minutes: 0,
                seconds: -1,
                microseconds: 0,
                has_time: 1
            })
        );
        assert_eq!(
            diff_walls(
                b,
                WallTime {
                    microsecond: 1,
                    ..b
                }
            ),
            Some(DiffResult {
                years: 0,
                months: 0,
                days: 0,
                hours: 0,
                minutes: 0,
                seconds: -1,
                microseconds: 999_999,
                has_time: 1
            })
        );
    }
}
