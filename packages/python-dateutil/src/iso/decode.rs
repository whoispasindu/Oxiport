//! Pure ISO-8601 time, offset, and datetime parsers matching `isoparser.py`.

use crate::cal::{from_ordinal, to_ordinal};
use crate::dt::{DateParts, WallTime};
use crate::iso::date::{parse_date, parse_digits};

/// Parsed ISO-8601 timezone specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TzSpec {
    Utc,
    Offset(i32),
}

/// Parsed ISO-8601 time components.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsoTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub microsecond: u32,
    pub tz: Option<TzSpec>,
}

/// Parses an ISO-8601 timezone offset string.
pub fn parse_tz(bytes: &[u8]) -> Option<TzSpec> {
    if bytes == b"Z" || bytes == b"z" {
        return Some(TzSpec::Utc);
    }
    let len = bytes.len();
    if !matches!(len, 3 | 5 | 6) {
        return None;
    }
    let mult = match bytes.first()? {
        b'-' => -1i32,
        b'+' => 1i32,
        _ => return None,
    };
    let hours = parse_digits(bytes, 1, 2)? as i32;
    let minutes = if len == 3 {
        0
    } else {
        let pos = if bytes.get(3) == Some(&b':') { 4 } else { 3 };
        if len != pos + 2 {
            return None;
        }
        parse_digits(bytes, pos, 2)? as i32
    };
    if hours == 0 && minutes == 0 {
        return Some(TzSpec::Utc);
    }
    if minutes > 59 || hours > 23 {
        return None;
    }
    Some(TzSpec::Offset(mult * (hours * 60 + minutes) * 60))
}

fn parse_fraction(bytes: &[u8], pos: usize) -> Option<(u32, usize)> {
    if !matches!(bytes.get(pos), Some(b'.' | b',')) {
        return None;
    }
    let start = pos + 1;
    let mut end = start;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if end == start {
        return None;
    }
    let take = (end - start).min(6);
    let raw = parse_digits(bytes, start, take)?;
    let scale = 10u32.pow(6 - take as u32);
    Some((raw * scale, end))
}

fn validate_time(comps: [u32; 4], tz: Option<TzSpec>) -> Option<IsoTime> {
    let [h, m, s, us] = comps;
    if h == 24 {
        if m != 0 || s != 0 || us != 0 {
            return None;
        }
    } else if h > 23 || m > 59 || s > 59 {
        return None;
    }
    Some(IsoTime {
        hour: h as u8,
        minute: m as u8,
        second: s as u8,
        microsecond: us,
        tz,
    })
}

/// Parses an ISO-8601 time string, preserving `hour == 24` for callers to handle.
pub fn parse_time(bytes: &[u8]) -> Option<IsoTime> {
    let len = bytes.len();
    if len < 2 {
        return None;
    }
    let mut comps = [0u32; 4];
    let mut tz = None;
    let mut pos = 0usize;
    let mut comp = -1i32;
    let mut has_sep = false;
    while pos < len && comp < 5 {
        comp += 1;
        let b = *bytes.get(pos)?;
        if matches!(b, b'-' | b'+' | b'Z' | b'z') {
            tz = Some(parse_tz(bytes.get(pos..)?)?);
            pos = len;
            break;
        }
        if comp == 1 && b == b':' {
            has_sep = true;
            pos += 1;
        } else if comp == 2 && has_sep {
            if b != b':' {
                return None;
            }
            pos += 1;
        }
        if let Some(slot) = usize::try_from(comp)
            .ok()
            .filter(|&c| c < 3)
            .and_then(|c| comps.get_mut(c))
        {
            *slot = parse_digits(bytes, pos, 2)?;
            pos += 2;
        } else if comp == 3
            && let Some((us, next_pos)) = parse_fraction(bytes, pos)
        {
            comps[3] = us;
            pos = next_pos;
        }
    }
    if pos < len {
        return None;
    }
    validate_time(comps, tz)
}

/// Parses a full ISO-8601 datetime string with an optional single-byte separator.
pub fn parse_datetime(bytes: &[u8], sep: Option<u8>) -> Option<(WallTime, Option<TzSpec>)> {
    let (mut date, pos) = parse_date(bytes)?;
    let (mut hour, minute, second, microsecond, tz) = if bytes.len() > pos {
        if let Some(expected) = sep
            && bytes.get(pos) != Some(&expected)
        {
            return None;
        }
        let t = parse_time(bytes.get(pos + 1..)?)?;
        (t.hour, t.minute, t.second, t.microsecond, t.tz)
    } else {
        (0, 0, 0, 0, None)
    };
    if hour == 24 {
        hour = 0;
        let ord = to_ordinal(date.year, date.month, date.day)?.checked_add(1)?;
        let (y, m, d) = from_ordinal(ord)?;
        date = DateParts {
            year: y,
            month: m,
            day: d,
        };
    }
    Some((
        WallTime {
            year: date.year,
            month: date.month,
            day: date.day,
            hour,
            minute,
            second,
            microsecond,
        },
        tz,
    ))
}

#[cfg(test)]
mod tests {
    use super::{TzSpec, parse_datetime, parse_time, parse_tz};
    use crate::dt::WallTime;

    #[test]
    fn times_tz_and_midnight() {
        assert_eq!(parse_tz(b"Z"), Some(TzSpec::Utc));
        assert_eq!(parse_tz(b"+00:00"), Some(TzSpec::Utc));
        assert_eq!(parse_tz(b"-05:30"), Some(TzSpec::Offset(-19_800)));
        assert_eq!(parse_tz(b"+24:00"), None);
        let t = parse_time(b"14:07:00,123456999Z");
        assert!(matches!(t, Some(x) if x.microsecond == 123_456 && x.tz == Some(TzSpec::Utc)));
        assert_eq!(parse_time(b"24:00:01"), None);
        assert_eq!(
            parse_datetime(b"2014-04-10T24:00:00.000", None),
            Some((
                WallTime {
                    year: 2014,
                    month: 4,
                    day: 11,
                    hour: 0,
                    minute: 0,
                    second: 0,
                    microsecond: 0,
                },
                None
            ))
        );
        assert_eq!(parse_datetime(b"9999-12-31T24:00", None), None);
    }
}
