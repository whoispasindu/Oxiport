//! Pure ISO-8601 date parsers matching `isoparser.py`.

use crate::cal::{
    MAX_YEAR, MIN_YEAR, days_in_year, from_ordinal, to_ordinal, weekday_from_ordinal,
};
use crate::dt::DateParts;

/// Reads exactly `n` ASCII digits.
pub fn parse_digits(bytes: &[u8], pos: usize, n: usize) -> Option<u32> {
    let slice = bytes.get(pos..pos.checked_add(n)?)?;
    let mut val: u32 = 0;
    for &b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val * 10 + u32::from(b - b'0');
    }
    Some(val)
}

fn parse_common_date(bytes: &[u8]) -> Option<(DateParts, usize)> {
    let len = bytes.len();
    if len < 4 {
        return None;
    }
    let year = parse_digits(bytes, 0, 4)? as i32;
    let mut pos = 4;
    if pos >= len {
        return Some((
            DateParts {
                year,
                month: 1,
                day: 1,
            },
            pos,
        ));
    }
    let has_sep = bytes.get(pos) == Some(&b'-');
    if has_sep {
        pos += 1;
    }
    if len.checked_sub(pos)? < 2 {
        return None;
    }
    let month = parse_digits(bytes, pos, 2)? as u8;
    pos += 2;
    if pos >= len {
        return has_sep.then_some((
            DateParts {
                year,
                month,
                day: 1,
            },
            pos,
        ));
    }
    if has_sep {
        if bytes.get(pos) != Some(&b'-') {
            return None;
        }
        pos += 1;
    }
    if len.checked_sub(pos)? < 2 {
        return None;
    }
    let day = parse_digits(bytes, pos, 2)? as u8;
    Some((DateParts { year, month, day }, pos + 2))
}

fn weekdate(year: i32, week: u32, day: u32) -> Option<DateParts> {
    if !(1..=53).contains(&week) || !(1..=7).contains(&day) {
        return None;
    }
    let jan4_ord = to_ordinal(year, 1, 4)?;
    let jan4_iso_wd = i32::from(weekday_from_ordinal(jan4_ord)) + 1;
    let week1_ord = jan4_ord - (jan4_iso_wd - 1);
    let offset = (week as i32 - 1) * 7 + (day as i32 - 1);
    let (y, m, d) = from_ordinal(week1_ord.checked_add(offset)?)?;
    Some(DateParts {
        year: y,
        month: m,
        day: d,
    })
}

fn parse_uncommon_date(bytes: &[u8]) -> Option<(DateParts, usize)> {
    let len = bytes.len();
    if len < 4 {
        return None;
    }
    let year = parse_digits(bytes, 0, 4)? as i32;
    let has_sep = bytes.get(4) == Some(&b'-');
    let mut pos = 4 + usize::from(has_sep);
    if bytes.get(pos) == Some(&b'W') {
        pos += 1;
        let weekno = parse_digits(bytes, pos, 2)?;
        pos += 2;
        let mut dayno = 1;
        if len > pos {
            if (bytes.get(pos) == Some(&b'-')) != has_sep {
                return None;
            }
            pos += usize::from(has_sep);
            dayno = parse_digits(bytes, pos, 1)?;
            pos += 1;
        }
        return Some((weekdate(year, weekno, dayno)?, pos));
    }
    if len.checked_sub(pos)? < 3 {
        return None;
    }
    let ord_day = parse_digits(bytes, pos, 3)? as i32;
    pos += 3;
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) || ord_day < 1 || ord_day > days_in_year(year) {
        return None;
    }
    let jan1 = to_ordinal(year, 1, 1)?;
    let (y, m, d) = from_ordinal(jan1 + ord_day - 1)?;
    Some((
        DateParts {
            year: y,
            month: m,
            day: d,
        },
        pos,
    ))
}

/// Parses an ISO-8601 date prefix and validates that it is a real calendar date.
pub fn parse_date(bytes: &[u8]) -> Option<(DateParts, usize)> {
    let (date, pos) = parse_common_date(bytes).or_else(|| parse_uncommon_date(bytes))?;
    to_ordinal(date.year, date.month, date.day)?;
    Some((date, pos))
}

#[cfg(test)]
mod tests {
    use super::parse_date;
    use crate::dt::DateParts;

    #[test]
    fn common_and_uncommon_dates() {
        assert_eq!(
            parse_date(b"2017"),
            Some((
                DateParts {
                    year: 2017,
                    month: 1,
                    day: 1
                },
                4
            ))
        );
        assert_eq!(
            parse_date(b"2017-04"),
            Some((
                DateParts {
                    year: 2017,
                    month: 4,
                    day: 1
                },
                7
            ))
        );
        assert_eq!(
            parse_date(b"2020-W01"),
            Some((
                DateParts {
                    year: 2019,
                    month: 12,
                    day: 30
                },
                8
            ))
        );
        assert_eq!(
            parse_date(b"2009W536"),
            Some((
                DateParts {
                    year: 2010,
                    month: 1,
                    day: 2
                },
                8
            ))
        );
        assert_eq!(
            parse_date(b"2016-060"),
            Some((
                DateParts {
                    year: 2016,
                    month: 2,
                    day: 29
                },
                8
            ))
        );
        assert_eq!(parse_date(b"2017-366"), None);
        assert_eq!(parse_date(b"201704"), None);
    }
}
