//! Naive proleptic Gregorian date and time arithmetic for years 1..=9999.

const MIN_DAY: i64 = -719_162;
const MAX_DAY: i64 = 2_932_896;

/// A naive calendar date and time in the proleptic Gregorian calendar.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Moment {
    /// Year in 1..=9999.
    pub year: i32,
    /// Month in 1..=12.
    pub month: u32,
    /// Day of month in 1..=31.
    pub day: u32,
    /// Hour in 0..=23.
    pub hour: u32,
    /// Minute in 0..=59.
    pub minute: u32,
    /// Second in 0..=59.
    pub second: u32,
    /// Microsecond in 0..=999_999.
    pub micro: u32,
}

impl Moment {
    /// Returns whether all fields form a valid Python `datetime`.
    pub fn is_valid(&self) -> bool {
        (1..=9999).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=days_in_month(self.year, self.month)).contains(&self.day)
            && self.hour < 24
            && self.minute < 60
            && self.second < 60
            && self.micro < 1_000_000
    }

    /// Returns the day of the week with Monday as 0 and Sunday as 6.
    pub fn weekday(&self) -> u32 {
        (days_from_civil(self.year, self.month, self.day) + 3).rem_euclid(7) as u32
    }

    /// Adds `days` to this moment, returning `None` if invalid or outside years 1..=9999.
    pub fn add_days(self, days: i64) -> Option<Moment> {
        if !self.is_valid() {
            return None;
        }
        let target = days_from_civil(self.year, self.month, self.day).checked_add(days)?;
        let (year, month, day) = civil_from_days(target)?;
        Some(Moment {
            year,
            month,
            day,
            ..self
        })
    }

    /// Adds `seconds` to this moment, returning `None` if invalid or outside years 1..=9999.
    pub fn add_seconds(self, seconds: i64) -> Option<Moment> {
        if !self.is_valid() {
            return None;
        }
        let secs_in_day =
            i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second);
        let total = secs_in_day.checked_add(seconds)?;
        let day_delta = total.div_euclid(86_400);
        let rem = total.rem_euclid(86_400) as u32;
        let shifted = self.add_days(day_delta)?;
        Some(Moment {
            hour: rem / 3600,
            minute: (rem % 3600) / 60,
            second: rem % 60,
            ..shifted
        })
    }

    /// Adds `months` to this moment, clamping the day to the target month's length.
    pub fn add_months(self, months: i64) -> Option<Moment> {
        if !self.is_valid() {
            return None;
        }
        let base = i64::from(self.year) * 12 + i64::from(self.month - 1);
        let total = base.checked_add(months)?;
        let year_i64 = total.div_euclid(12);
        if !(1..=9999).contains(&year_i64) {
            return None;
        }
        let year = year_i64 as i32;
        let month = (total.rem_euclid(12) + 1) as u32;
        let day = self.day.min(days_in_month(year, month));
        Some(Moment {
            year,
            month,
            day,
            ..self
        })
    }
}

/// Returns whether `year` is a leap year in the proleptic Gregorian calendar.
pub fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Returns the number of days in `month` of `year`, or 0 for an invalid month.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Returns the first leap year strictly after `year`.
pub fn next_leap(year: i32) -> i32 {
    let mut y = year;
    while let Some(next) = y.checked_add(1) {
        y = next;
        if is_leap(y) {
            return y;
        }
    }
    y
}

/// Returns the last leap year strictly before `year`.
pub fn previous_leap(year: i32) -> i32 {
    let mut y = year;
    while let Some(prev) = y.checked_sub(1) {
        y = prev;
        if is_leap(y) {
            return y;
        }
    }
    y
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> Option<(i32, u32, u32)> {
    if !(MIN_DAY..=MAX_DAY).contains(&days) {
        return None;
    }
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    if !(1..=9999).contains(&year) {
        return None;
    }
    Some((year as i32, m as u32, d as u32))
}

#[cfg(test)]
mod tests {
    use super::{Moment, days_in_month, is_leap, next_leap, previous_leap};

    fn date(year: i32, month: u32, day: u32) -> Moment {
        Moment {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
            second: 0,
            micro: 0,
        }
    }

    #[test]
    fn leap_and_month_lengths() {
        assert!(is_leap(2000));
        assert!(is_leap(2024));
        assert!(!is_leap(1900));
        assert!(!is_leap(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2024, 4), 30);
        assert_eq!(days_in_month(2024, 12), 31);
        assert_eq!(days_in_month(2024, 13), 0);
        assert_eq!(next_leap(1896), 1904);
        assert_eq!(next_leap(2024), 2028);
        assert_eq!(previous_leap(1904), 1896);
        assert_eq!(previous_leap(2024), 2020);
    }

    #[test]
    fn weekday_and_validity() {
        assert_eq!(date(1, 1, 1).weekday(), 0);
        assert_eq!(date(1970, 1, 1).weekday(), 3);
        assert_eq!(date(2026, 12, 21).weekday(), 0);
        assert!(date(2024, 2, 29).is_valid());
        assert!(!date(2023, 2, 29).is_valid());
        assert!(!date(0, 1, 1).is_valid());
        assert!(!date(10_000, 1, 1).is_valid());
    }

    #[test]
    fn add_days_seconds_months() {
        assert_eq!(date(2024, 2, 28).add_days(1), Some(date(2024, 2, 29)));
        assert_eq!(date(2024, 2, 29).add_days(1), Some(date(2024, 3, 1)));
        assert_eq!(date(1, 1, 1).add_days(-1), None);
        assert_eq!(date(9999, 12, 31).add_days(1), None);

        let m = Moment {
            second: 10,
            micro: 42,
            ..date(2020, 1, 1)
        };
        assert_eq!(
            m.add_seconds(-20),
            Some(Moment {
                year: 2019,
                month: 12,
                day: 31,
                hour: 23,
                minute: 59,
                second: 50,
                micro: 42,
            })
        );
        assert_eq!(date(1, 1, 1).add_seconds(-1), None);

        assert_eq!(date(2020, 1, 31).add_months(1), Some(date(2020, 2, 29)));
        assert_eq!(date(2021, 1, 31).add_months(1), Some(date(2021, 2, 28)));
        assert_eq!(date(2020, 1, 31).add_months(-1), Some(date(2019, 12, 31)));
        assert_eq!(date(1, 1, 15).add_months(-1), None);
        assert_eq!(date(9999, 12, 15).add_months(1), None);
    }
}
