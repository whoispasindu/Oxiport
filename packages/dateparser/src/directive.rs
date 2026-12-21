//! Strict ASCII-digit and English-name matching for the `strptime` directives used by the parser.

use crate::chars::Chars;

/// A wall-clock time parsed by `_time_parser`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clock {
    /// Hour in 0..=23.
    pub hour: u32,
    /// Minute in 0..=59.
    pub minute: u32,
    /// Second in 0..=59.
    pub second: u32,
    /// Microsecond in 0..=999_999.
    pub micro: u32,
}

/// Parses a `%d` day of month (1..=31, one or two ASCII digits) over the whole token.
pub fn day(token: &[char]) -> Option<u32> {
    parse_uint(token, 1, 2).filter(|v| (1..=31).contains(v))
}

/// Parses a `%m` month number (1..=12, one or two ASCII digits) over the whole token.
pub fn month(token: &[char]) -> Option<u32> {
    parse_uint(token, 1, 2).filter(|v| (1..=12).contains(v))
}

/// Parses a `%y` two-digit year (69..=99 -> 19xx, 00..=68 -> 20xx) over the whole token.
pub fn short_year(token: &[char]) -> Option<i32> {
    let val = parse_uint(token, 2, 2)? as i32;
    Some(if val <= 68 { 2000 + val } else { 1900 + val })
}

/// Parses a `%Y` four-digit year (0001..=9999) over the whole token.
pub fn long_year(token: &[char]) -> Option<i32> {
    let val = parse_uint(token, 4, 4)? as i32;
    (val >= 1).then_some(val)
}

/// Parses a `%B` or `%b` English month name (case-insensitive) over the whole token.
pub fn month_name(token: &[char]) -> Option<u32> {
    let (buf, len) = lower_ascii_buf::<9>(token)?;
    match buf.get(..len)? {
        b"jan" | b"january" => Some(1),
        b"feb" | b"february" => Some(2),
        b"mar" | b"march" => Some(3),
        b"apr" | b"april" => Some(4),
        b"may" => Some(5),
        b"jun" | b"june" => Some(6),
        b"jul" | b"july" => Some(7),
        b"aug" | b"august" => Some(8),
        b"sep" | b"september" => Some(9),
        b"oct" | b"october" => Some(10),
        b"nov" | b"november" => Some(11),
        b"dec" | b"december" => Some(12),
        _ => None,
    }
}

/// Parses a `%A` or `%a` English weekday name (case-insensitive, Monday 0) over the whole token.
pub fn weekday_name(token: &[char]) -> Option<u32> {
    let (buf, len) = lower_ascii_buf::<9>(token)?;
    match buf.get(..len)? {
        b"mon" | b"monday" => Some(0),
        b"tue" | b"tuesday" => Some(1),
        b"wed" | b"wednesday" => Some(2),
        b"thu" | b"thursday" => Some(3),
        b"fri" | b"friday" => Some(4),
        b"sat" | b"saturday" => Some(5),
        b"sun" | b"sunday" => Some(6),
        _ => None,
    }
}

/// Parses a time string using the ordered directives of `parser._time_parser`.
pub fn clock(chars: &Chars, text: &[char]) -> Option<Clock> {
    let start = text.iter().position(|&c| !chars.is_space(c))?;
    let end = text.iter().rposition(|&c| !chars.is_space(c))? + 1;
    let trimmed = text.get(start..end)?;
    parse_hms(trimmed)
        .or_else(|| parse_imsp(chars, trimmed))
        .or_else(|| parse_hm(trimmed))
        .or_else(|| parse_imp(chars, trimmed))
        .or_else(|| parse_ip(chars, trimmed))
        .or_else(|| parse_hmsf(trimmed))
        .or_else(|| parse_imsfp(chars, trimmed))
        .or_else(|| parse_hmp(chars, trimmed))
}

fn parse_uint(token: &[char], min_len: usize, max_len: usize) -> Option<u32> {
    if token.len() < min_len || token.len() > max_len {
        return None;
    }
    let mut val = 0u32;
    for &c in token {
        if !c.is_ascii_digit() {
            return None;
        }
        val = val * 10 + (c as u32 - '0' as u32);
    }
    Some(val)
}

fn lower_ascii_buf<const N: usize>(token: &[char]) -> Option<([u8; N], usize)> {
    if token.len() > N {
        return None;
    }
    let mut buf = [0u8; N];
    for (slot, &c) in buf.iter_mut().zip(token.iter()) {
        if !c.is_ascii() {
            return None;
        }
        *slot = (c as u8).to_ascii_lowercase();
    }
    Some((buf, token.len()))
}

struct Cursor<'a> {
    slice: &'a [char],
}

impl<'a> Cursor<'a> {
    fn new(slice: &'a [char]) -> Self {
        Self { slice }
    }

    fn take_digits(&mut self, min_len: usize, max_len: usize) -> Option<(u32, usize)> {
        let mut count = 0usize;
        let mut val = 0u32;
        for &c in self.slice.iter().take(max_len) {
            if !c.is_ascii_digit() {
                break;
            }
            val = val * 10 + (c as u32 - '0' as u32);
            count += 1;
        }
        if count < min_len {
            return None;
        }
        self.slice = self.slice.get(count..)?;
        Some((val, count))
    }

    fn take_hour24(&mut self) -> Option<u32> {
        let (val, _) = self.take_digits(1, 2)?;
        (val < 24).then_some(val)
    }

    fn take_hour12(&mut self) -> Option<u32> {
        let (val, _) = self.take_digits(1, 2)?;
        (1..=12).contains(&val).then_some(val)
    }

    fn take_sexagesimal(&mut self) -> Option<u32> {
        let (val, _) = self.take_digits(1, 2)?;
        (val < 60).then_some(val)
    }

    fn take_micro(&mut self) -> Option<u32> {
        let (val, count) = self.take_digits(1, 6)?;
        Some(val * 10u32.pow((6 - count) as u32))
    }

    fn take_char(&mut self, expected: char) -> Option<()> {
        if self.slice.first().copied() != Some(expected) {
            return None;
        }
        self.slice = self.slice.get(1..)?;
        Some(())
    }

    fn take_spaces(&mut self, chars: &Chars) -> Option<()> {
        let count = self
            .slice
            .iter()
            .take_while(|&&c| chars.is_space(c))
            .count();
        if count == 0 {
            return None;
        }
        self.slice = self.slice.get(count..)?;
        Some(())
    }

    fn take_meridian(&mut self) -> Option<bool> {
        let [a, b] = self.slice.get(..2)? else {
            return None;
        };
        if !b.eq_ignore_ascii_case(&'m') {
            return None;
        }
        let is_pm = if a.eq_ignore_ascii_case(&'a') {
            false
        } else if a.eq_ignore_ascii_case(&'p') {
            true
        } else {
            return None;
        };
        self.slice = self.slice.get(2..)?;
        Some(is_pm)
    }

    fn finish(self, clock: Clock) -> Option<Clock> {
        self.slice.is_empty().then_some(clock)
    }
}

fn apply_meridian(hour12: u32, is_pm: bool) -> u32 {
    match (hour12, is_pm) {
        (12, false) => 0,
        (12, true) => 12,
        (h, false) => h,
        (h, true) => h + 12,
    }
}

fn parse_hms(s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let hour = cur.take_hour24()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.take_char(':')?;
    let second = cur.take_sexagesimal()?;
    cur.finish(Clock {
        hour,
        minute,
        second,
        micro: 0,
    })
}

fn parse_imsp(chars: &Chars, s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let h12 = cur.take_hour12()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.take_char(':')?;
    let second = cur.take_sexagesimal()?;
    cur.take_spaces(chars)?;
    let is_pm = cur.take_meridian()?;
    cur.finish(Clock {
        hour: apply_meridian(h12, is_pm),
        minute,
        second,
        micro: 0,
    })
}

fn parse_hm(s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let hour = cur.take_hour24()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.finish(Clock {
        hour,
        minute,
        second: 0,
        micro: 0,
    })
}

fn parse_imp(chars: &Chars, s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let h12 = cur.take_hour12()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.take_spaces(chars)?;
    let is_pm = cur.take_meridian()?;
    cur.finish(Clock {
        hour: apply_meridian(h12, is_pm),
        minute,
        second: 0,
        micro: 0,
    })
}

fn parse_ip(chars: &Chars, s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let h12 = cur.take_hour12()?;
    cur.take_spaces(chars)?;
    let is_pm = cur.take_meridian()?;
    cur.finish(Clock {
        hour: apply_meridian(h12, is_pm),
        minute: 0,
        second: 0,
        micro: 0,
    })
}

fn parse_hmsf(s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let hour = cur.take_hour24()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.take_char(':')?;
    let second = cur.take_sexagesimal()?;
    cur.take_char('.')?;
    let micro = cur.take_micro()?;
    cur.finish(Clock {
        hour,
        minute,
        second,
        micro,
    })
}

fn parse_imsfp(chars: &Chars, s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let h12 = cur.take_hour12()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.take_char(':')?;
    let second = cur.take_sexagesimal()?;
    cur.take_char('.')?;
    let micro = cur.take_micro()?;
    cur.take_spaces(chars)?;
    let is_pm = cur.take_meridian()?;
    cur.finish(Clock {
        hour: apply_meridian(h12, is_pm),
        minute,
        second,
        micro,
    })
}

fn parse_hmp(chars: &Chars, s: &[char]) -> Option<Clock> {
    let mut cur = Cursor::new(s);
    let hour = cur.take_hour24()?;
    cur.take_char(':')?;
    let minute = cur.take_sexagesimal()?;
    cur.take_spaces(chars)?;
    let _ = cur.take_meridian()?;
    cur.finish(Clock {
        hour,
        minute,
        second: 0,
        micro: 0,
    })
}

#[cfg(test)]
mod tests {
    use crate::chars::{Chars, text_of};

    use super::{Clock, clock, day, long_year, month, month_name, short_year, weekday_name};

    #[test]
    fn date_directives() {
        assert_eq!(day(&text_of("1")), Some(1));
        assert_eq!(day(&text_of("09")), Some(9));
        assert_eq!(day(&text_of("31")), Some(31));
        assert_eq!(day(&text_of("0")), None);
        assert_eq!(day(&text_of("32")), None);

        assert_eq!(month(&text_of("12")), Some(12));
        assert_eq!(month(&text_of("13")), None);

        assert_eq!(short_year(&text_of("68")), Some(2068));
        assert_eq!(short_year(&text_of("69")), Some(1969));
        assert_eq!(short_year(&text_of("00")), Some(2000));
        assert_eq!(short_year(&text_of("5")), None);

        assert_eq!(long_year(&text_of("2024")), Some(2024));
        assert_eq!(long_year(&text_of("0001")), Some(1));
        assert_eq!(long_year(&text_of("0000")), None);
        assert_eq!(long_year(&text_of("999")), None);

        assert_eq!(month_name(&text_of("Feb")), Some(2));
        assert_eq!(month_name(&text_of("SEPTEMBER")), Some(9));
        assert_eq!(month_name(&text_of("sept")), None);

        assert_eq!(weekday_name(&text_of("Mon")), Some(0));
        assert_eq!(weekday_name(&text_of("sunday")), Some(6));
    }

    #[test]
    fn clock_directives() {
        let chars = Chars::ascii();
        assert_eq!(
            clock(&chars, &text_of("  14:05:09  ")),
            Some(Clock {
                hour: 14,
                minute: 5,
                second: 9,
                micro: 0,
            })
        );
        assert_eq!(
            clock(&chars, &text_of("12:30 am")),
            Some(Clock {
                hour: 0,
                minute: 30,
                second: 0,
                micro: 0,
            })
        );
        assert_eq!(
            clock(&chars, &text_of("13:30 pm")),
            Some(Clock {
                hour: 13,
                minute: 30,
                second: 0,
                micro: 0,
            })
        );
        assert_eq!(
            clock(&chars, &text_of("0:30 pm")),
            Some(Clock {
                hour: 0,
                minute: 30,
                second: 0,
                micro: 0,
            })
        );
        assert_eq!(
            clock(&chars, &text_of("2\tPM")),
            Some(Clock {
                hour: 14,
                minute: 0,
                second: 0,
                micro: 0,
            })
        );
        assert_eq!(
            clock(&chars, &text_of("01:02:03.45 PM")),
            Some(Clock {
                hour: 13,
                minute: 2,
                second: 3,
                micro: 450_000,
            })
        );
        assert_eq!(clock(&chars, &text_of("12:00:60")), None);
        assert_eq!(clock(&chars, &text_of("0 am")), None);
        assert_eq!(clock(&chars, &text_of("13 pm")), None);
    }
}
