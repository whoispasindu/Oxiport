//! Parsing and formatting of iCalendar dates, date-times, durations, and UTC offsets.

use std::fmt::Write;

/// Calendar date and time of day with UTC flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub utc: bool,
}

/// Parsed date, date-time, or duration value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Date(i32, u8, u8),
    DateTime(Moment),
    Duration {
        negative: bool,
        days: i32,
        seconds: i32,
    },
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn digit(b: u8) -> Option<u8> {
    b.is_ascii_digit().then(|| b - b'0')
}

fn parse_two(bytes: &[u8], start: usize) -> Option<u8> {
    let hi = digit(*bytes.get(start)?)?;
    let lo = digit(*bytes.get(start + 1)?)?;
    Some(hi * 10 + lo)
}

fn parse_date_parts(bytes: &[u8]) -> Option<(i32, u8, u8)> {
    let year = i32::from(parse_two(bytes, 0)?) * 100 + i32::from(parse_two(bytes, 2)?);
    let month = parse_two(bytes, 4)?;
    let day = parse_two(bytes, 6)?;
    if !(1..=9999).contains(&year) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn parse_datetime(bytes: &[u8]) -> Option<When> {
    if bytes.get(8) != Some(&b'T') {
        return None;
    }
    let utc = match bytes.len() {
        15 => false,
        16 if bytes.get(15) == Some(&b'Z') => true,
        _ => return None,
    };
    let (year, month, day) = parse_date_parts(bytes)?;
    let hour = parse_two(bytes, 9)?;
    let minute = parse_two(bytes, 11)?;
    let second = parse_two(bytes, 13)?;
    if hour >= 24 || minute >= 60 || second >= 60 {
        return None;
    }
    Some(When::DateTime(Moment {
        year,
        month,
        day,
        hour,
        minute,
        second,
        utc,
    }))
}

fn parse_digits(digits: &str) -> Option<i64> {
    let mut total: i64 = 0;
    for b in digits.bytes() {
        total = total * 10 + i64::from(digit(b)?);
    }
    Some(total)
}

fn take_unit(rest: &str, unit: u8) -> Option<(Option<i64>, &str)> {
    let bytes = rest.as_bytes();
    let mut len = 0;
    while bytes.get(len).is_some_and(u8::is_ascii_digit) {
        len += 1;
    }
    if len == 0 || bytes.get(len) != Some(&unit) {
        return Some((None, rest));
    }
    if len > 6 {
        return None;
    }
    let num = parse_digits(rest.get(..len)?)?;
    Some((Some(num), rest.get(len + 1..)?))
}

fn parse_duration(text: &str) -> Option<When> {
    let (negative, rest) = if let Some(after) = text.strip_prefix("-P") {
        (true, after)
    } else if let Some(after) = text.strip_prefix("+P") {
        (false, after)
    } else {
        (false, text.strip_prefix('P')?)
    };
    let (weeks, rest) = take_unit(rest, b'W')?;
    let (days, rest) = take_unit(rest, b'D')?;
    let (hours, minutes, secs, rest) = if let Some(after_t) = rest.strip_prefix('T') {
        let (hours, rest) = take_unit(after_t, b'H')?;
        let (minutes, rest) = take_unit(rest, b'M')?;
        let (secs, rest) = take_unit(rest, b'S')?;
        (hours, minutes, secs, rest)
    } else {
        (None, None, None, rest)
    };
    if !rest.is_empty() {
        return None;
    }
    let total_days = weeks.unwrap_or(0) * 7 + days.unwrap_or(0);
    let total_seconds = hours.unwrap_or(0) * 3600 + minutes.unwrap_or(0) * 60 + secs.unwrap_or(0);
    Some(When::Duration {
        negative,
        days: i32::try_from(total_days).ok()?,
        seconds: i32::try_from(total_seconds).ok()?,
    })
}

/// Reads `YYYYMMDD`, `YYYYMMDDTHHMMSS[Z]`, or a duration such as `-P1DT2H30M`.
pub fn parse(text: &str) -> Option<When> {
    let bytes = text.as_bytes();
    if matches!(bytes.first(), Some(b'P' | b'+' | b'-')) {
        return parse_duration(text);
    }
    match bytes.len() {
        8 => {
            let (year, month, day) = parse_date_parts(bytes)?;
            Some(When::Date(year, month, day))
        }
        15 | 16 => parse_datetime(bytes),
        _ => None,
    }
}

/// Reads a UTC offset `[+-]HHMM` or `[+-]HHMMSS` as signed seconds.
pub fn parse_offset(text: &str) -> Option<i32> {
    let bytes = text.as_bytes();
    let negative = match bytes.first() {
        Some(b'+') => false,
        Some(b'-') => true,
        _ => return None,
    };
    let seconds = match bytes.len() {
        5 => 0,
        7 => parse_two(bytes, 5)?,
        _ => return None,
    };
    let hours = parse_two(bytes, 1)?;
    let minutes = parse_two(bytes, 3)?;
    if hours >= 24 || minutes >= 60 || seconds >= 60 {
        return None;
    }
    let total = i32::from(hours) * 3600 + i32::from(minutes) * 60 + i32::from(seconds);
    Some(if negative { -total } else { total })
}

/// Appends a zero-padded `YYYYMMDD` date to `out`.
pub fn write_date(year: i32, month: u8, day: u8, out: &mut String) {
    if (0..=9999).contains(&year) && month < 100 && day < 100 {
        let y = year.unsigned_abs();
        let buf = [
            b'0' + (y / 1000) as u8,
            b'0' + ((y / 100) % 10) as u8,
            b'0' + ((y / 10) % 10) as u8,
            b'0' + (y % 10) as u8,
            b'0' + month / 10,
            b'0' + month % 10,
            b'0' + day / 10,
            b'0' + day % 10,
        ];
        if let Ok(text) = std::str::from_utf8(&buf) {
            out.push_str(text);
        }
        return;
    }
    let _ = write!(out, "{year:04}{month:02}{day:02}");
}

/// Appends a zero-padded `HHMMSS` time to `out`.
pub fn write_time(hour: u8, minute: u8, second: u8, out: &mut String) {
    if hour < 100 && minute < 100 && second < 100 {
        let buf = [
            b'0' + hour / 10,
            b'0' + hour % 10,
            b'0' + minute / 10,
            b'0' + minute % 10,
            b'0' + second / 10,
            b'0' + second % 10,
        ];
        if let Ok(text) = std::str::from_utf8(&buf) {
            out.push_str(text);
        }
        return;
    }
    let _ = write!(out, "{hour:02}{minute:02}{second:02}");
}

fn abs_delta(days: i32, seconds: i32) -> (bool, i64, i64) {
    if days < 0 {
        if seconds > 0 {
            (true, -i64::from(days) - 1, 86_400 - i64::from(seconds))
        } else {
            (true, -i64::from(days), 0)
        }
    } else {
        (false, i64::from(days), i64::from(seconds))
    }
}

/// Appends an iCalendar duration for a normalized timedelta `(days, seconds)` to `out`.
pub fn write_duration(days: i32, seconds: i32, out: &mut String) {
    let (negative, days, seconds) = abs_delta(days, seconds);
    if negative {
        out.push('-');
    }
    out.push('P');
    if days > 0 || seconds == 0 {
        let _ = write!(out, "{days}D");
    }
    if seconds > 0 {
        out.push('T');
        let hours = seconds / 3600;
        let minutes = (seconds % 3600) / 60;
        let secs = seconds % 60;
        if hours > 0 {
            let _ = write!(out, "{hours}H");
        }
        if minutes > 0 || (hours > 0 && secs > 0) {
            let _ = write!(out, "{minutes}M");
        }
        if secs > 0 {
            let _ = write!(out, "{secs}S");
        }
    }
}

/// Appends an iCalendar UTC offset for a normalized timedelta `(days, seconds)` to `out`.
pub fn write_offset(days: i32, seconds: i32, out: &mut String) {
    let (negative, days, seconds) = abs_delta(days, seconds);
    out.push(if negative { '-' } else { '+' });
    let hours = days * 24 + seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if secs != 0 {
        let _ = write!(out, "{hours:02}{minutes:02}{secs:02}");
    } else {
        let _ = write!(out, "{hours:02}{minutes:02}");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Moment, When, parse, parse_offset, write_date, write_duration, write_offset, write_time,
    };

    #[test]
    fn parses_dates_datetimes_and_durations() {
        assert_eq!(parse("20240229"), Some(When::Date(2024, 2, 29)));
        assert_eq!(parse("20000229"), Some(When::Date(2000, 2, 29)));
        assert_eq!(parse("19000229"), None);
        assert_eq!(parse("00000101"), None);
        assert_eq!(
            parse("20210302T101500Z"),
            Some(When::DateTime(Moment {
                year: 2021,
                month: 3,
                day: 2,
                hour: 10,
                minute: 15,
                second: 0,
                utc: true,
            }))
        );
        assert_eq!(
            parse("-P1W2DT3H4M5S"),
            Some(When::Duration {
                negative: true,
                days: 9,
                seconds: 11_045,
            })
        );
        assert_eq!(
            parse("P"),
            Some(When::Duration {
                negative: false,
                days: 0,
                seconds: 0,
            })
        );
        assert_eq!(parse("P1234567D"), None);
        assert_eq!(parse("20210302t101500"), None);
        assert_eq!(parse("20210302T240000"), None);
        assert_eq!(parse("20210302T235960"), None);
    }

    #[test]
    fn writes_dates_times_and_durations() {
        let mut out = String::new();
        write_date(97, 7, 4, &mut out);
        out.push('T');
        write_time(5, 9, 3, &mut out);
        assert_eq!(out, "00970704T050903");

        for (days, seconds, expected) in [
            (0, 0, "P0D"),
            (7, 0, "P7D"),
            (0, 3600, "PT1H"),
            (0, 3605, "PT1H0M5S"),
            (15, 18_020, "P15DT5H0M20S"),
            (-1, 82_800, "-PT1H"),
            (-2, 0, "-P2D"),
            (-2, 82_795, "-P1DT1H0M5S"),
        ] {
            out.clear();
            write_duration(days, seconds, &mut out);
            assert_eq!(out, expected);
        }
    }

    #[test]
    fn parses_and_writes_offsets() {
        assert_eq!(parse_offset("+0000"), Some(0));
        assert_eq!(parse_offset("-0000"), Some(0));
        assert_eq!(parse_offset("-000000"), Some(0));
        assert_eq!(parse_offset("+0100"), Some(3_600));
        assert_eq!(parse_offset("-0500"), Some(-18_000));
        assert_eq!(parse_offset("+053045"), Some(19_845));
        assert_eq!(parse_offset("-235959"), Some(-86_399));
        for bad in [
            "", "0100", "+2400", "+0060", "+000060", "+010", "+01000", "+0100000", "+01a0",
        ] {
            assert_eq!(parse_offset(bad), None);
        }

        let mut out = String::new();
        for (days, seconds, expected) in [
            (0, 0, "+0000"),
            (0, 3_600, "+0100"),
            (0, 19_845, "+053045"),
            (-1, 68_400, "-0500"),
            (-1, 86_399, "-000001"),
            (-1, 0, "-2400"),
            (-2, 82_795, "-250005"),
            (5, 0, "+12000"),
        ] {
            out.clear();
            write_offset(days, seconds, &mut out);
            assert_eq!(out, expected);
        }
    }
}
