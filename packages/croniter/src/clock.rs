//! Calendar arithmetic and timestamp conversions matching Python datetime.

/// Number of days in each month of a non-leap year.
const DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const MIN_DAYS: i64 = -719_162;
const MAX_DAYS: i64 = 2_932_896;
const MIN_TS: f64 = -62_135_596_800.0;
const MAX_TS: f64 = 253_402_300_800.0;
const SECS_PER_DAY: i64 = 86_400;

/// Naive wall-clock date and time with second precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WallTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl WallTime {
    /// Creates a wall time when every field is within valid calendar bounds.
    pub fn new(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Option<Self> {
        if !(1..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || day < 1
            || day > last_day_of_month(year, month)
            || hour > 23
            || minute > 59
            || second > 59
        {
            return None;
        }
        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    /// Returns a copy with time fields replaced.
    pub fn with_hms(self, hour: u8, minute: u8, second: u8) -> Self {
        Self {
            hour,
            minute,
            second,
            ..self
        }
    }

    /// Converts this wall time to seconds since 1970-01-01 00:00:00.
    pub fn to_epoch_seconds(self) -> i64 {
        days_from_civil(self.year, self.month, self.day) * SECS_PER_DAY
            + i64::from(self.hour) * 3600
            + i64::from(self.minute) * 60
            + i64::from(self.second)
    }

    /// Builds a wall time from seconds since 1970-01-01 00:00:00.
    pub fn from_epoch_seconds(secs: i64) -> Option<Self> {
        let days = secs.div_euclid(SECS_PER_DAY);
        let rem = secs.rem_euclid(SECS_PER_DAY);
        let (year, month, day) = civil_from_days(days)?;
        Some(Self {
            year,
            month,
            day,
            hour: (rem / 3600) as u8,
            minute: ((rem % 3600) / 60) as u8,
            second: (rem % 60) as u8,
        })
    }

    /// Adds whole days, returning `None` if the result leaves years 1..=9999.
    pub fn add_days(self, delta: i64) -> Option<Self> {
        let days = days_from_civil(self.year, self.month, self.day).checked_add(delta)?;
        let (year, month, day) = civil_from_days(days)?;
        Some(Self {
            year,
            month,
            day,
            ..self
        })
    }

    /// Adds whole seconds, returning `None` if the result leaves years 1..=9999.
    pub fn add_seconds(self, delta: i64) -> Option<Self> {
        Self::from_epoch_seconds(self.to_epoch_seconds().checked_add(delta)?)
    }

    /// Adds whole minutes, returning `None` if the result leaves years 1..=9999.
    pub fn add_minutes(self, delta: i64) -> Option<Self> {
        self.add_seconds(delta.checked_mul(60)?)
    }

    /// Adds whole hours, returning `None` if the result leaves years 1..=9999.
    pub fn add_hours(self, delta: i64) -> Option<Self> {
        self.add_seconds(delta.checked_mul(3600)?)
    }
}

/// Whether `year` is a Gregorian leap year.
pub fn is_leap(year: i32) -> bool {
    year % 400 == 0 || (year % 4 == 0 && year % 100 != 0)
}

/// Number of days in `(year, month)` for `month` in `1..=12`.
pub fn last_day_of_month(year: i32, month: u8) -> u8 {
    let base = DAYS
        .get(usize::from(month.saturating_sub(1)))
        .copied()
        .unwrap_or(31);
    if month == 2 && is_leap(year) {
        base + 1
    } else {
        base
    }
}

/// Days since 1970-01-01 for a valid Gregorian date.
pub fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if month > 2 {
        i64::from(month) - 3
    } else {
        i64::from(month) + 9
    };
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Gregorian date for days since 1970-01-01, or `None` outside years 1..=9999.
pub fn civil_from_days(z: i64) -> Option<(i32, u8, u8)> {
    if !(MIN_DAYS..=MAX_DAYS).contains(&z) {
        return None;
    }
    let z = z + 719_468;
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
    Some((year as i32, m as u8, d as u8))
}

/// Cron day of week (0 = Sunday, 6 = Saturday) for days since 1970-01-01.
pub fn cron_weekday(days: i64) -> u8 {
    (days + 4).rem_euclid(7) as u8
}

/// First day of `(year, month)` falling on cron weekday `wday` (0 = Sunday).
pub fn first_weekday_of_month(year: i32, month: u8, wday: u8) -> u8 {
    let first_dow = cron_weekday(days_from_civil(year, month, 1));
    1 + (wday + 7 - first_dow) % 7
}

/// Nearest Monday..Friday in `(year, month)` to `target_day`, matching croniter.
pub fn nearest_weekday(year: i32, month: u8, target_day: u8) -> u8 {
    let last = last_day_of_month(year, month);
    let day = target_day.min(last);
    let dow = cron_weekday(days_from_civil(year, month, day));
    match dow {
        1..=5 => day,
        6 => {
            if day > 1 {
                day - 1
            } else {
                day + 2
            }
        }
        _ => {
            if day < last {
                day + 1
            } else {
                day - 2
            }
        }
    }
}

/// Splits a finite Unix timestamp into UTC wall time and microseconds, half to even.
pub fn timestamp_to_wall(ts: f64) -> Option<(WallTime, u32)> {
    if !ts.is_finite() || !(MIN_TS..=MAX_TS).contains(&ts) {
        return None;
    }
    let whole = ts.trunc();
    let frac = ts - whole;
    let mut secs = whole as i64;
    let mut usec: i64 = 0;
    if frac != 0.0 {
        let scaled = frac * 1_000_000.0;
        usec = scaled.round_ties_even() as i64;
        if usec < 0 {
            usec += 1_000_000;
            secs = secs.checked_sub(1)?;
        } else if usec >= 1_000_000 {
            usec -= 1_000_000;
            secs = secs.checked_add(1)?;
        }
    }
    let wall = WallTime::from_epoch_seconds(secs)?;
    Some((wall, usec as u32))
}

/// Converts a wall time with fixed UTC offset seconds into a float Unix timestamp.
pub fn wall_to_timestamp(wall: WallTime, offset_secs: i64) -> Option<f64> {
    let utc = wall.add_seconds(-offset_secs)?;
    Some(utc.to_epoch_seconds() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_epoch_and_bounds() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), Some((1970, 1, 1)));
        assert_eq!(civil_from_days(MIN_DAYS), Some((1, 1, 1)));
        assert_eq!(civil_from_days(MAX_DAYS), Some((9999, 12, 31)));
        assert_eq!(civil_from_days(MIN_DAYS - 1), None);
        assert_eq!(civil_from_days(MAX_DAYS + 1), None);
        assert_eq!(cron_weekday(0), 4);
    }

    #[test]
    fn computes_nearest_weekday_boundaries() {
        assert_eq!(nearest_weekday(2024, 6, 1), 3);
        assert_eq!(nearest_weekday(2024, 6, 15), 14);
        assert_eq!(nearest_weekday(2024, 9, 15), 16);
        assert_eq!(nearest_weekday(2024, 11, 31), 29);
    }

    #[test]
    fn converts_timestamps_and_microseconds() {
        assert_eq!(
            timestamp_to_wall(0.0),
            Some((
                WallTime {
                    year: 1970,
                    month: 1,
                    day: 1,
                    hour: 0,
                    minute: 0,
                    second: 0,
                },
                0
            ))
        );
        assert_eq!(
            timestamp_to_wall(1_514_887_199.999999),
            Some((
                WallTime {
                    year: 2018,
                    month: 1,
                    day: 2,
                    hour: 9,
                    minute: 59,
                    second: 59,
                },
                999_999
            ))
        );
        assert_eq!(timestamp_to_wall(-0.25).map(|(_, u)| u), Some(750_000));
        assert_eq!(timestamp_to_wall(0.0000005).map(|(_, u)| u), Some(0));
        assert_eq!(
            timestamp_to_wall(0.9999996).map(|(w, u)| (w.second, u)),
            Some((1, 0))
        );
    }
}
