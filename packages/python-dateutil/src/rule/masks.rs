//! Per-year and per-month calendar masks matching `rrule._iterinfo`.

use crate::cal::{
    days_in_month, days_in_year, easter_western_ordinal, is_leap, month_starts, to_ordinal,
    weekday_from_ordinal,
};
use crate::rule::spec::{Freq, RuleSpec};

/// The length of `WDAYMASK`. The original raises an error for days behind its end.
const WEEKDAYS_LISTED: i32 = 385;

/// Cached per-year/month calendar info matching `rrule._iterinfo`.
#[derive(Debug)]
pub struct YearMasks {
    pub last_year: i32,
    pub last_month: u8,
    pub yearlen: i32,
    pub nextyearlen: i32,
    pub yearordinal: i32,
    pub yearweekday: i32,
    pub mrange: &'static [i32; 13],
    pub wnomask: Option<[bool; 373]>,
    pub nwdaymask: Option<[bool; 366]>,
    pub eastermask: Option<[bool; 373]>,
}

impl Default for YearMasks {
    fn default() -> Self {
        Self {
            last_year: 0,
            last_month: 0,
            yearlen: 365,
            nextyearlen: 365,
            yearordinal: 0,
            yearweekday: 0,
            mrange: month_starts(false),
            wnomask: None,
            nwdaymask: None,
            eastermask: None,
        }
    }
}

impl YearMasks {
    /// Returns the month (1..=12) for 0-based year day index `i` (overflow days count as Jan).
    pub fn mmask(&self, i: i32) -> i32 {
        if i >= self.yearlen {
            return 1;
        }
        let mut m = 1usize;
        while m <= 12 {
            if self.mrange.get(m).is_some_and(|&end| i < end) {
                return m as i32;
            }
            m += 1;
        }
        12
    }

    /// Returns the positive day of month (1..=31) for index `i`.
    pub fn mdaymask(&self, i: i32) -> i32 {
        if i >= self.yearlen {
            return i - self.yearlen + 1;
        }
        let m = self.mmask(i) as usize;
        let start = self.mrange.get(m - 1).copied().unwrap_or(0);
        i - start + 1
    }

    /// Returns the negative day of month (-31..=-1) for index `i`.
    pub fn nmdaymask(&self, i: i32) -> i32 {
        if i >= self.yearlen {
            return -31 + (i - self.yearlen);
        }
        let m = self.mmask(i) as u8;
        let mlen = i32::from(days_in_month(self.last_year, m));
        self.mdaymask(i) - mlen - 1
    }

    /// Returns the weekday (0..=6) for index `i`.
    pub fn wdaymask(&self, i: i32) -> i32 {
        (self.yearweekday + i).rem_euclid(7)
    }

    /// Rebuilds year/month masks identically to `_iterinfo.rebuild`.
    pub fn rebuild(&mut self, spec: &RuleSpec, year: i32, month: u8) -> Option<()> {
        let year_changed = year != self.last_year;
        let month_changed = month != self.last_month;
        if year_changed {
            self.yearlen = days_in_year(year);
            self.nextyearlen = days_in_year(year + 1);
            self.yearordinal = to_ordinal(year, 1, 1)?;
            self.yearweekday = i32::from(weekday_from_ordinal(self.yearordinal));
            self.mrange = month_starts(is_leap(year));
            self.wnomask = if spec.byweekno.is_empty() {
                None
            } else {
                Some(build_wnomask(
                    year,
                    self.yearlen,
                    self.yearweekday,
                    spec.wkst,
                    &spec.byweekno,
                )?)
            };
        }
        if !spec.bynweekday.is_empty() && (month_changed || year_changed) {
            self.nwdaymask =
                build_nwdaymask(spec, self.yearlen, self.yearweekday, self.mrange, month)?;
        }
        if !spec.byeaster.is_empty() && year_changed {
            self.eastermask = Some(build_eastermask(
                year,
                self.yearordinal,
                self.yearlen,
                &spec.byeaster,
            )?);
        }
        self.last_year = year;
        self.last_month = month;
        Some(())
    }
}

fn mark_week(mask: &mut [bool; 373], mut i: i32, yearweekday: i32, wkst: i32) {
    for _ in 0..7 {
        if let Ok(idx) = usize::try_from(i)
            && let Some(slot) = mask.get_mut(idx)
        {
            *slot = true;
        }
        i += 1;
        if (yearweekday + i).rem_euclid(7) == wkst {
            break;
        }
    }
}

fn mark_prev_year_week(
    mask: &mut [bool; 373],
    year: i32,
    yearlen: i32,
    no1wkst: i32,
    wkst: i32,
    byweekno: &[i32],
) -> Option<()> {
    let lnumweeks = if !byweekno.contains(&-1) {
        let prev_ord = to_ordinal(year - 1, 1, 1)?;
        let lyearweekday = i32::from(weekday_from_ordinal(prev_ord));
        let lno1wkst = (7 - lyearweekday + wkst).rem_euclid(7);
        let lyearlen = days_in_year(year - 1);
        if lno1wkst >= 4 {
            52 + (lyearlen + (lyearweekday - wkst).rem_euclid(7)).rem_euclid(7) / 4
        } else {
            52 + (yearlen - no1wkst).rem_euclid(7) / 4
        }
    } else {
        -1
    };
    if byweekno.contains(&lnumweeks) {
        for idx in 0..usize::try_from(no1wkst).ok()? {
            if let Some(slot) = mask.get_mut(idx) {
                *slot = true;
            }
        }
    }
    Some(())
}

fn build_wnomask(
    year: i32,
    yearlen: i32,
    yearweekday: i32,
    wkst: i32,
    byweekno: &[i32],
) -> Option<[bool; 373]> {
    let mut mask = [false; 373];
    let firstwkst = (7 - yearweekday + wkst).rem_euclid(7);
    let (no1wkst, wyearlen) = if firstwkst >= 4 {
        (0, yearlen + (yearweekday - wkst).rem_euclid(7))
    } else {
        (firstwkst, yearlen - firstwkst)
    };
    let numweeks = wyearlen.div_euclid(7) + wyearlen.rem_euclid(7) / 4;
    for &raw_n in byweekno {
        let n = if raw_n < 0 {
            raw_n + numweeks + 1
        } else {
            raw_n
        };
        if n <= 0 || n > numweeks {
            continue;
        }
        let i = if n > 1 {
            let base = no1wkst + (n - 1) * 7;
            if no1wkst != firstwkst {
                base - (7 - firstwkst)
            } else {
                base
            }
        } else {
            no1wkst
        };
        if i < 0 {
            return None;
        }
        mark_week(&mut mask, i, yearweekday, wkst);
    }
    if byweekno.contains(&1) {
        let base = no1wkst + numweeks * 7;
        let i = if no1wkst != firstwkst {
            base - (7 - firstwkst)
        } else {
            base
        };
        if i < yearlen {
            mark_week(&mut mask, i, yearweekday, wkst);
        }
    }
    if no1wkst != 0 {
        mark_prev_year_week(&mut mask, year, yearlen, no1wkst, wkst, byweekno)?;
    }
    Some(mask)
}

fn nwday_ranges(
    spec: &RuleSpec,
    yearlen: i32,
    mrange: &[i32; 13],
    month: u8,
) -> Option<Vec<(i32, i32)>> {
    let mut ranges = Vec::new();
    if spec.freq == Freq::Yearly {
        if !spec.bymonth.is_empty() {
            for &m in &spec.bymonth {
                let mu = usize::try_from(m).ok()?;
                if !(1..=12).contains(&mu) {
                    return None;
                }
                ranges.push((*mrange.get(mu - 1)?, *mrange.get(mu)?));
            }
        } else {
            ranges.push((0, yearlen));
        }
    } else if spec.freq == Freq::Monthly {
        let mu = usize::from(month);
        ranges.push((*mrange.get(mu - 1)?, *mrange.get(mu)?));
    }
    Some(ranges)
}

fn build_nwdaymask(
    spec: &RuleSpec,
    yearlen: i32,
    yearweekday: i32,
    mrange: &[i32; 13],
    month: u8,
) -> Option<Option<[bool; 366]>> {
    let ranges = nwday_ranges(spec, yearlen, mrange, month)?;
    if ranges.is_empty() {
        return Some(None);
    }
    let mut mask = [false; 366];
    for (first, last_excl) in ranges {
        let last = last_excl - 1;
        for &(wday, n) in &spec.bynweekday {
            let i = if n < 0 {
                let cand = last + (n + 1) * 7;
                if cand < first {
                    continue;
                }
                cand - ((yearweekday + cand).rem_euclid(7) - wday).rem_euclid(7)
            } else {
                let cand = first + (n - 1) * 7;
                if cand >= WEEKDAYS_LISTED - yearweekday {
                    return None;
                }
                if cand > last {
                    continue;
                }
                cand + (7 - (yearweekday + cand).rem_euclid(7) + wday).rem_euclid(7)
            };
            if i >= first
                && i <= last
                && let Some(slot) = mask.get_mut(usize::try_from(i).ok()?)
            {
                *slot = true;
            }
        }
    }
    Some(Some(mask))
}

fn build_eastermask(
    year: i32,
    yearordinal: i32,
    yearlen: i32,
    byeaster: &[i32],
) -> Option<[bool; 373]> {
    let mut mask = [false; 373];
    let eyday = easter_western_ordinal(year)? - yearordinal;
    let limit = yearlen + 7;
    for &offset in byeaster {
        let pos = eyday + offset;
        if pos < 0 || pos >= limit {
            return None;
        }
        if let Some(slot) = mask.get_mut(usize::try_from(pos).ok()?) {
            *slot = true;
        }
    }
    Some(mask)
}

#[cfg(test)]
mod tests {
    use super::YearMasks;
    use crate::cal::{days_in_year, is_leap, month_starts, to_ordinal, weekday_from_ordinal};

    #[test]
    fn masks_handle_overflow_and_leap() {
        let mut m = YearMasks::default();
        m.last_year = 2023;
        m.yearlen = days_in_year(2023);
        m.yearordinal = to_ordinal(2023, 1, 1).unwrap_or(1);
        m.yearweekday = i32::from(weekday_from_ordinal(m.yearordinal));
        m.mrange = month_starts(is_leap(2023));
        assert_eq!(m.mmask(0), 1);
        assert_eq!(m.mdaymask(0), 1);
        assert_eq!(m.nmdaymask(0), -31);
        assert_eq!(m.mmask(58), 2);
        assert_eq!(m.mdaymask(58), 28);
        assert_eq!(m.nmdaymask(58), -1);
        assert_eq!(m.mmask(365), 1);
        assert_eq!(m.mdaymask(365), 1);
        assert_eq!(m.nmdaymask(365), -31);
        assert_eq!(m.nmdaymask(371), -25);
    }
}
