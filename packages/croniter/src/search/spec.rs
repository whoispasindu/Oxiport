//! Reads a Python croniter instance's schedule into compact Rust types.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt, PyList, PySet, PyString};

use crate::fields::{DAY_FIELD, DOW_FIELD, RANGES, SECOND_FIELD, YEAR_FIELD};
use crate::stop::{Found, Stop};

const MAX_YEARS_ENTRIES: usize = 256;

/// Fixed-capacity sorted values for fields 0..=5.
#[derive(Debug, Clone)]
pub enum SmallField<const N: usize> {
    Any,
    Values { items: [u8; N], len: usize },
}

impl<const N: usize> SmallField<N> {
    /// Returns the sorted slice of allowed values when restricted.
    pub fn as_slice(&self) -> Option<&[u8]> {
        match self {
            Self::Any => None,
            Self::Values { items, len } => items.get(..*len),
        }
    }
}

/// Day-of-month field supporting sorted days and the `"l"` last-day marker.
#[derive(Debug, Clone)]
pub enum DayField {
    Any,
    Values {
        items: [u8; 31],
        len: usize,
        has_last: bool,
    },
}

/// Year field supporting arbitrary sorted years within 1..=9999.
#[derive(Debug, Clone)]
pub enum YearField {
    Any,
    Values(Vec<i32>),
}

/// Compiled schedule snapshot for one search call.
#[derive(Debug, Clone)]
pub struct Schedule {
    pub minute: SmallField<60>,
    pub hour: SmallField<24>,
    pub day: DayField,
    pub month: SmallField<12>,
    pub dow: SmallField<7>,
    pub second: Option<SmallField<60>>,
    pub year: Option<YearField>,
    pub day_first_star: bool,
    pub dow_first_star: bool,
    pub nth_weekday: [u8; 7],
    pub has_nth: bool,
    pub nearest_weekday: u32,
}

impl Schedule {
    /// Whether this schedule has a seconds field (6 or 7 columns).
    pub fn has_second(&self) -> bool {
        self.second.is_some()
    }
}

/// Reads `expanded`, `nth_weekday_of_month` and `nearest_weekday` from Python objects.
pub fn read_schedule(
    expanded: &Bound<'_, PyAny>,
    nth_obj: &Bound<'_, PyAny>,
    nearest_obj: &Bound<'_, PyAny>,
) -> Found<Schedule> {
    let list = expanded.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    let count = list.len();
    if !matches!(count, 5..=7) {
        return Err(Stop::NotMine);
    }
    let (minute, _) = read_small_field::<60>(&list.get_item(0)?, 0)?;
    let (hour, _) = read_small_field::<24>(&list.get_item(1)?, 1)?;
    let (day, day_first_star) = read_day_field(&list.get_item(DAY_FIELD)?)?;
    let (month, _) = read_small_field::<12>(&list.get_item(3)?, 3)?;
    let (dow, dow_first_star) = read_small_field::<7>(&list.get_item(DOW_FIELD)?, DOW_FIELD)?;
    let second = (count >= 6)
        .then(|| read_small_field::<60>(&list.get_item(SECOND_FIELD)?, SECOND_FIELD).map(|r| r.0))
        .transpose()?;
    let year = (count == 7)
        .then(|| read_year_field(&list.get_item(YEAR_FIELD)?))
        .transpose()?;
    let (nth_weekday, has_nth) = read_nth_weekday(nth_obj)?;
    let nearest_weekday = read_nearest_weekday(nearest_obj)?;
    Ok(Schedule {
        minute,
        hour,
        day,
        month,
        dow,
        second,
        year,
        day_first_star,
        dow_first_star,
        nth_weekday,
        has_nth,
        nearest_weekday,
    })
}

/// Determines whether `_calc_next` splits day-of-month and day-of-week into a union.
pub fn should_union(
    schedule: &Schedule,
    day_or: bool,
    implement_cron_bug: bool,
    expressions: &Bound<'_, PyAny>,
) -> Found<bool> {
    if schedule.day_first_star
        || schedule.dow_first_star
        || !day_or
        || schedule.has_nth
        || schedule.nearest_weekday != 0
    {
        return Ok(false);
    }
    if implement_cron_bug {
        let list = expressions
            .cast_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?;
        if list.len() < 5 {
            return Err(Stop::NotMine);
        }
        let day_obj = list.get_item(DAY_FIELD)?;
        let dow_obj = list.get_item(DOW_FIELD)?;
        let day_s = day_obj
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?
            .to_cow()
            .map_err(|_| Stop::NotMine)?;
        let dow_s = dow_obj
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?
            .to_cow()
            .map_err(|_| Stop::NotMine)?;
        if day_s.starts_with('*') || dow_s.starts_with('*') {
            return Ok(false);
        }
    }
    Ok(true)
}

fn read_exact_int(obj: &Bound<'_, PyAny>) -> Found<i32> {
    if obj.is_instance_of::<PyBool>() {
        return Err(Stop::NotMine);
    }
    obj.cast_exact::<PyInt>()
        .map_err(|_| Stop::NotMine)?
        .extract::<i32>()
        .map_err(|_| Stop::NotMine)
}

fn is_exact_str(obj: &Bound<'_, PyAny>, expected: &str) -> Found<bool> {
    let Ok(s) = obj.cast_exact::<PyString>() else {
        return Ok(false);
    };
    Ok(s.to_cow().map_err(|_| Stop::NotMine)? == expected)
}

fn push_sorted_u8<const N: usize>(items: &mut [u8; N], len: &mut usize, byte: u8) -> Found<()> {
    if let Some(&prev) = len.checked_sub(1).and_then(|i| items.get(i)) {
        if byte < prev {
            return Err(Stop::NotMine);
        }
        if byte == prev {
            return Ok(());
        }
    }
    let slot = items.get_mut(*len).ok_or(Stop::NotMine)?;
    *slot = byte;
    *len += 1;
    Ok(())
}

fn read_small_field<const N: usize>(
    obj: &Bound<'_, PyAny>,
    field_index: usize,
) -> Found<(SmallField<N>, bool)> {
    let list = obj.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    if list.is_empty() {
        return Err(Stop::NotMine);
    }
    let &(lo, hi) = RANGES.get(field_index).ok_or(Stop::NotMine)?;
    let (mut items, mut len, mut has_star, mut first_star) = ([0u8; N], 0usize, false, false);
    for (idx, item) in list.iter().enumerate() {
        if is_exact_str(&item, "*")? {
            has_star = true;
            first_star |= idx == 0;
            continue;
        }
        let val = read_exact_int(&item)?;
        if val < lo || val > hi {
            return Err(Stop::NotMine);
        }
        if !has_star {
            push_sorted_u8(&mut items, &mut len, val as u8)?;
        }
    }
    if has_star {
        Ok((SmallField::Any, first_star))
    } else {
        Ok((SmallField::Values { items, len }, false))
    }
}

fn read_day_field(obj: &Bound<'_, PyAny>) -> Found<(DayField, bool)> {
    let list = obj.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    if list.is_empty() {
        return Err(Stop::NotMine);
    }
    let (mut items, mut len) = ([0u8; 31], 0usize);
    let (mut has_star, mut first_star, mut has_last) = (false, false, false);
    for (idx, item) in list.iter().enumerate() {
        if is_exact_str(&item, "*")? {
            has_star = true;
            first_star |= idx == 0;
            continue;
        }
        if is_exact_str(&item, "l")? {
            has_last = true;
            continue;
        }
        if has_last && !has_star {
            return Err(Stop::NotMine);
        }
        let val = read_exact_int(&item)?;
        if !(1..=31).contains(&val) {
            return Err(Stop::NotMine);
        }
        if !has_star {
            push_sorted_u8(&mut items, &mut len, val as u8)?;
        }
    }
    if has_star {
        Ok((DayField::Any, first_star))
    } else {
        Ok((
            DayField::Values {
                items,
                len,
                has_last,
            },
            false,
        ))
    }
}

fn read_year_field(obj: &Bound<'_, PyAny>) -> Found<YearField> {
    let list = obj.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    if list.is_empty() || list.len() > MAX_YEARS_ENTRIES {
        return Err(Stop::NotMine);
    }
    let mut vals = Vec::with_capacity(list.len());
    let mut has_star = false;
    for item in list.iter() {
        if is_exact_str(&item, "*")? {
            has_star = true;
            continue;
        }
        let val = read_exact_int(&item)?;
        if !(1..=9999).contains(&val) {
            return Err(Stop::NotMine);
        }
        if !has_star {
            if let Some(&prev) = vals.last() {
                if val < prev {
                    return Err(Stop::NotMine);
                }
                if val == prev {
                    continue;
                }
            }
            vals.push(val);
        }
    }
    if has_star {
        Ok(YearField::Any)
    } else {
        Ok(YearField::Values(vals))
    }
}

fn read_nth_weekday(obj: &Bound<'_, PyAny>) -> Found<([u8; 7], bool)> {
    let dict = obj.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
    let mut masks = [0u8; 7];
    if dict.is_empty() {
        return Ok((masks, false));
    }
    for (key, value) in dict.iter() {
        let wday = read_exact_int(&key)?;
        if !(0..=6).contains(&wday) {
            return Err(Stop::NotMine);
        }
        let set = value.cast_exact::<PySet>().map_err(|_| Stop::NotMine)?;
        let slot = masks.get_mut(wday as usize).ok_or(Stop::NotMine)?;
        for elem in set.iter() {
            if is_exact_str(&elem, "l")? {
                *slot |= 1;
            } else {
                let nth = read_exact_int(&elem)?;
                if !(1..=5).contains(&nth) {
                    return Err(Stop::NotMine);
                }
                *slot |= 1u8 << nth;
            }
        }
    }
    Ok((masks, true))
}

fn read_nearest_weekday(obj: &Bound<'_, PyAny>) -> Found<u32> {
    let set = obj.cast_exact::<PySet>().map_err(|_| Stop::NotMine)?;
    let mut mask = 0u32;
    for elem in set.iter() {
        let day = read_exact_int(&elem)?;
        if !(1..=31).contains(&day) {
            return Err(Stop::NotMine);
        }
        mask |= 1u32 << day;
    }
    Ok(mask)
}
