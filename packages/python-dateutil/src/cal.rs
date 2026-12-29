//! Proleptic Gregorian calendar and Western Easter calculations for years 1..=9999.

/// Ordinal of 0001-01-01.
pub const MIN_ORDINAL: i32 = 1;
/// Ordinal of 9999-12-31.
pub const MAX_ORDINAL: i32 = 3_652_059;
/// Minimum Python calendar year.
pub const MIN_YEAR: i32 = 1;
/// Maximum Python calendar year.
pub const MAX_YEAR: i32 = 9999;

const M365_STARTS: [i32; 13] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365];
const M366_STARTS: [i32; 13] = [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335, 366];

/// Returns whether `year` is a leap year in the proleptic Gregorian calendar.
pub fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Returns 366 for a leap year and 365 otherwise.
pub fn days_in_year(year: i32) -> i32 {
    if is_leap(year) { 366 } else { 365 }
}

/// Returns the number of days in `month` (1..=12) of `year`, or 0 if `month` is out of range.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Returns the 0-based day-of-year offsets of each month boundary for a common or leap year.
pub fn month_starts(leap: bool) -> &'static [i32; 13] {
    if leap { &M366_STARTS } else { &M365_STARTS }
}

/// Converts a valid Python calendar date to its 1-based ordinal (1..=3_652_059).
pub fn to_ordinal(year: i32, month: u8, day: u8) -> Option<i32> {
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day < 1 || day > max_day {
        return None;
    }
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let ord = era * 146_097 + doe - 305;
    i32::try_from(ord).ok()
}

/// Converts a 1-based Python ordinal to `(year, month, day)`.
pub fn from_ordinal(ord: i32) -> Option<(i32, u8, u8)> {
    if !(MIN_ORDINAL..=MAX_ORDINAL).contains(&ord) {
        return None;
    }
    let z = i64::from(ord) + 305;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    if !(i64::from(MIN_YEAR)..=i64::from(MAX_YEAR)).contains(&year) {
        return None;
    }
    Some((year as i32, m as u8, d as u8))
}

/// Returns the weekday (0 = Monday .. 6 = Sunday) for a 1-based ordinal.
pub fn weekday_from_ordinal(ord: i32) -> u8 {
    (ord - 1).rem_euclid(7) as u8
}

/// Computes the 1-based ordinal of Western (Gregorian) Easter Sunday for `year`.
pub fn easter_western_ordinal(year: i32) -> Option<i32> {
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
        return None;
    }
    let y = year;
    let g = y % 19;
    let c = y / 100;
    let h = (c - c / 4 - (8 * c + 13) / 25 + 19 * g + 15).rem_euclid(30);
    let i = h - (h / 28) * (1 - (h / 28) * (29 / (h + 1)) * ((21 - g) / 11));
    let j = (y + y / 4 + i + 2 - c + c / 4).rem_euclid(7);
    let p = i - j;
    let d = 1 + (p + 27 + (p + 6).div_euclid(40)).rem_euclid(31);
    let m = 3 + (p + 26).div_euclid(30);
    to_ordinal(y, u8::try_from(m).ok()?, u8::try_from(d).ok()?)
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_ORDINAL, MIN_ORDINAL, days_in_month, easter_western_ordinal, from_ordinal, is_leap,
        to_ordinal, weekday_from_ordinal,
    };

    #[test]
    fn leap_and_month_lengths() {
        assert!(is_leap(2000));
        assert!(is_leap(2024));
        assert!(!is_leap(1900));
        assert!(!is_leap(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2024, 13), 0);
    }

    #[test]
    fn ordinals_and_weekdays() {
        assert_eq!(to_ordinal(1, 1, 1), Some(MIN_ORDINAL));
        assert_eq!(to_ordinal(1970, 1, 1), Some(719_163));
        assert_eq!(to_ordinal(2000, 1, 1), Some(730_120));
        assert_eq!(to_ordinal(9999, 12, 31), Some(MAX_ORDINAL));
        assert_eq!(to_ordinal(2023, 2, 29), None);
        assert_eq!(from_ordinal(MIN_ORDINAL), Some((1, 1, 1)));
        assert_eq!(from_ordinal(719_163), Some((1970, 1, 1)));
        assert_eq!(from_ordinal(MAX_ORDINAL), Some((9999, 12, 31)));
        assert_eq!(from_ordinal(0), None);
        assert_eq!(from_ordinal(MAX_ORDINAL + 1), None);
        assert_eq!(weekday_from_ordinal(1), 0);
        assert_eq!(weekday_from_ordinal(719_163), 3);
        assert_eq!(weekday_from_ordinal(730_120), 5);
    }

    #[test]
    fn easter_dates() {
        let cases = [
            (1990, 4, 15),
            (2000, 4, 23),
            (2008, 3, 23),
            (2016, 3, 27),
            (2020, 4, 12),
            (2024, 3, 31),
            (2026, 4, 5),
            (2038, 4, 25),
        ];
        for (y, m, d) in cases {
            assert_eq!(easter_western_ordinal(y), to_ordinal(y, m, d));
        }
    }
}
