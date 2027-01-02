//! Parsed fields and what is done with them, matching `parser._result` and `_build_naive`.

use crate::cal::{
    MAX_YEAR, MIN_YEAR, days_in_month, from_ordinal, to_ordinal, weekday_from_ordinal,
};
use crate::dt::WallTime;
use crate::parse::words::is_utczone;

/// Options controlling a single parse call.
#[derive(Debug, Clone, Copy)]
pub struct ParseOpts {
    pub dayfirst: bool,
    pub yearfirst: bool,
    pub fuzzy: bool,
    pub fuzzy_with_tokens: bool,
    pub info_year: i32,
    pub info_century: i32,
}

/// Parsed fields corresponding to `parser._result`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub year: Option<i64>,
    pub month: Option<i64>,
    pub day: Option<i64>,
    pub weekday: Option<i64>,
    pub hour: Option<i64>,
    pub minute: Option<i64>,
    pub second: Option<i64>,
    pub microsecond: Option<i64>,
    pub tzname: Option<String>,
    pub tzoffset: Option<i64>,
    pub ampm: Option<i64>,
    pub century_specified: bool,
}

impl Parsed {
    /// Returns whether every `_result.__slots__` field is `None`.
    pub fn is_empty(&self) -> bool {
        self.year.is_none()
            && self.month.is_none()
            && self.day.is_none()
            && self.weekday.is_none()
            && self.hour.is_none()
            && self.minute.is_none()
            && self.second.is_none()
            && self.microsecond.is_none()
            && self.tzname.is_none()
            && self.tzoffset.is_none()
            && self.ampm.is_none()
    }
}

/// Completes a short year, matching `parserinfo.convertyear`.
pub fn convertyear(
    mut year: i64,
    century_specified: bool,
    info_year: i32,
    info_century: i32,
) -> Option<i64> {
    if year < 0 {
        return None;
    }
    if year < 100 && !century_specified {
        year = year.checked_add(i64::from(info_century))?;
        if year >= i64::from(info_year) + 50 {
            year -= 100;
        } else if year < i64::from(info_year) - 50 {
            year += 100;
        }
    }
    Some(year)
}

/// Completes the year and the time zone, matching `parserinfo.validate`.
pub fn validate(res: &mut Parsed, opts: ParseOpts) -> Option<()> {
    if let Some(y) = res.year {
        res.year = Some(convertyear(
            y,
            res.century_specified,
            opts.info_year,
            opts.info_century,
        )?);
    }
    let no_name = res.tzname.as_deref().is_none_or(str::is_empty);
    let is_z = matches!(res.tzname.as_deref(), Some("Z" | "z"));
    if (res.tzoffset == Some(0) && no_name) || is_z {
        res.tzname = Some("UTC".to_owned());
        res.tzoffset = Some(0);
    } else if res.tzoffset != Some(0)
        && let Some(name) = res.tzname.as_deref()
        && !name.is_empty()
        && is_utczone(name)
    {
        res.tzoffset = Some(0);
    }
    Some(())
}

/// Applies `Parsed` onto `default` identically to `parser._build_naive`.
pub fn build_naive(res: &Parsed, default: WallTime, default_fold: u8) -> Option<(WallTime, u8)> {
    let year = res
        .year
        .map_or(Some(default.year), |y| i32::try_from(y).ok())?;
    let month = res
        .month
        .map_or(Some(default.month), |m| u8::try_from(m).ok())?;
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    let day = res
        .day
        .map_or(Some(default.day.min(max_day)), |d| u8::try_from(d).ok())?;
    if day < 1 || day > max_day {
        return None;
    }
    let hour = res
        .hour
        .map_or(Some(default.hour), |h| u8::try_from(h).ok())?;
    let minute = res
        .minute
        .map_or(Some(default.minute), |m| u8::try_from(m).ok())?;
    let second = res
        .second
        .map_or(Some(default.second), |s| u8::try_from(s).ok())?;
    let microsecond = res
        .microsecond
        .map_or(Some(default.microsecond), |u| u32::try_from(u).ok())?;
    if hour > 23 || minute > 59 || second > 59 || microsecond > 999_999 {
        return None;
    }
    let mut wall = WallTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        microsecond,
    };
    let mut fold = default_fold;
    if let Some(target_wd) = res.weekday
        && res.day.is_none_or(|d| d == 0)
    {
        let ord = to_ordinal(wall.year, wall.month, wall.day)?;
        let jump = (7 - i64::from(weekday_from_ordinal(ord)) + target_wd).rem_euclid(7);
        let (ry, rm, rd) = from_ordinal(ord.checked_add(i32::try_from(jump).ok()?)?)?;
        wall.year = ry;
        wall.month = rm;
        wall.day = rd;
        fold = 0;
    }
    Some((wall, fold))
}
