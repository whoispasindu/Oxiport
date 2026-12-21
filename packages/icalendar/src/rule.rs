//! Parsing and serialization of iCalendar RRULE (vRecur) values.

use std::fmt::Write;

use pyo3::exceptions::{PyAttributeError, PyOverflowError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDate, PyDateTime, PyDict, PyInt, PyList, PyString, PyTuple};

use crate::output::{self, UtcZones};
use crate::state::State;
use crate::values::{self, Zones};

const FREQUENCIES: &[&str] = &[
    "SECONDLY", "MINUTELY", "HOURLY", "DAILY", "WEEKLY", "MONTHLY", "YEARLY",
];

const CANONICAL_ORDER: &[&str] = &[
    "RSCALE",
    "FREQ",
    "UNTIL",
    "COUNT",
    "INTERVAL",
    "BYSECOND",
    "BYMINUTE",
    "BYHOUR",
    "BYDAY",
    "BYWEEKDAY",
    "BYMONTHDAY",
    "BYYEARDAY",
    "BYWEEKNO",
    "BYMONTH",
    "BYSETPOS",
    "WKST",
    "SKIP",
];

struct RulePart<'a, 'py> {
    key: &'a str,
    items: Vec<ParsedItem<'a, 'py>>,
}

struct RuleEntry<'py> {
    rank: usize,
    key: String,
    value: Bound<'py, PyAny>,
}

enum ParsedItem<'a, 'py> {
    Freq(&'a str),
    Int(i64),
    Weekday(&'a str, Option<i64>, &'a str),
    Month(i64),
    Until(Bound<'py, PyAny>),
}

/// Builds a vRecur from the value of an RRULE, without params, or None to decline.
pub fn build<'py>(
    py: Python<'py>,
    state: &State,
    raw: &str,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(parts) = parse_parts(py, state, raw, zones)? else {
        return Ok(None);
    };
    let dict = state.dict_new(py, &state.types.recur)?;
    for part in parts {
        let mut py_items = Vec::with_capacity(part.items.len());
        for item in part.items {
            py_items.push(build_item(py, state, item)?);
        }
        let py_key = PyString::new(py, part.key);
        let py_list = PyList::new(py, py_items)?;
        state.set(&dict, py_key.as_any(), py_list.as_any())?;
    }
    Ok(Some(dict))
}

/// Appends the text of a vRecur, or returns false (out unchanged) to decline.
pub fn write<'py>(
    state: &State,
    rule: &Bound<'py, PyAny>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    let Some(entries) = collect_rule_entries(rule)? else {
        return Ok(false);
    };
    let start = out.len();
    for (idx, entry) in entries.into_iter().enumerate() {
        if idx > 0 {
            out.push(';');
        }
        out.push_str(&entry.key);
        out.push('=');
        if !write_values(state, &entry.key, &entry.value, zones, out)? {
            out.truncate(start);
            return Ok(false);
        }
    }
    Ok(true)
}

fn key_bit(key: &str) -> Option<u16> {
    let idx = match key {
        "FREQ" => 0,
        "UNTIL" => 1,
        "COUNT" => 2,
        "INTERVAL" => 3,
        "BYSECOND" => 4,
        "BYMINUTE" => 5,
        "BYHOUR" => 6,
        "BYDAY" => 7,
        "BYMONTHDAY" => 8,
        "BYYEARDAY" => 9,
        "BYWEEKNO" => 10,
        "BYMONTH" => 11,
        "BYSETPOS" => 12,
        "WKST" => 13,
        _ => return None,
    };
    Some(1_u16 << idx)
}

fn parse_parts<'a, 'py>(
    py: Python<'py>,
    state: &State,
    raw: &'a str,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Vec<RulePart<'a, 'py>>>> {
    let mut seen = 0_u16;
    let mut out = Vec::new();
    for part in raw.split(';') {
        let Some((key, vals_raw)) = part.split_once('=') else {
            return Ok(None);
        };
        if vals_raw.contains('=') {
            return Ok(None);
        }
        let Some(bit) = key_bit(key) else {
            return Ok(None);
        };
        if seen & bit != 0 {
            return Ok(None);
        }
        seen |= bit;
        let Some(items) = parse_key_values(py, state, key, vals_raw, zones)? else {
            return Ok(None);
        };
        out.push(RulePart { key, items });
    }
    Ok(Some(out))
}

fn parse_key_values<'a, 'py>(
    py: Python<'py>,
    state: &State,
    key: &str,
    vals_raw: &'a str,
    zones: &mut Zones<'py>,
) -> PyResult<Option<Vec<ParsedItem<'a, 'py>>>> {
    let mut items = Vec::new();
    for val in vals_raw.split(',') {
        let Some(item) = parse_one_value(py, state, key, val, zones)? else {
            return Ok(None);
        };
        items.push(item);
    }
    Ok(Some(items))
}

fn parse_one_value<'a, 'py>(
    py: Python<'py>,
    state: &State,
    key: &str,
    val: &'a str,
    zones: &mut Zones<'py>,
) -> PyResult<Option<ParsedItem<'a, 'py>>> {
    let item = match key {
        "FREQ" => FREQUENCIES.contains(&val).then_some(ParsedItem::Freq(val)),
        "BYDAY" | "WKST" => parse_weekday(val).map(|(rel, wd)| ParsedItem::Weekday(val, rel, wd)),
        "BYMONTH" => parse_month(val).map(ParsedItem::Month),
        "UNTIL" => {
            let Some(dt) = values::moment(py, state, val, None, zones)? else {
                return Ok(None);
            };
            if !dt.is_exact_instance_of::<PyDate>() && !dt.is_exact_instance_of::<PyDateTime>() {
                return Ok(None);
            }
            Some(ParsedItem::Until(dt))
        }
        _ => parse_signed_int(val, 9).map(ParsedItem::Int),
    };
    Ok(item)
}

fn build_item<'py>(
    py: Python<'py>,
    state: &State,
    item: ParsedItem<'_, 'py>,
) -> PyResult<Bound<'py, PyAny>> {
    match item {
        ParsedItem::Until(dt) => Ok(dt),
        ParsedItem::Freq(freq) => {
            let obj = state.str_new(py, &state.types.frequency, freq)?;
            set_empty_params(py, state, &obj)?;
            Ok(obj)
        }
        ParsedItem::Int(num) => {
            let obj = state.int_new(py, &state.types.integer, num)?;
            set_empty_params(py, state, &obj)?;
            Ok(obj)
        }
        ParsedItem::Month(num) => {
            let obj = state.int_new(py, &state.types.month, num)?;
            obj.setattr(intern!(py, "_leap"), false)?;
            set_empty_params(py, state, &obj)?;
            Ok(obj)
        }
        ParsedItem::Weekday(raw, relative, wd) => {
            let obj = state.str_new(py, &state.types.weekday, raw)?;
            obj.setattr(intern!(py, "weekday"), PyString::new(py, wd))?;
            match relative {
                Some(n) => obj.setattr(intern!(py, "relative"), n)?,
                None => obj.setattr(intern!(py, "relative"), py.None())?,
            }
            set_empty_params(py, state, &obj)?;
            Ok(obj)
        }
    }
}

fn set_empty_params(py: Python<'_>, state: &State, obj: &Bound<'_, PyAny>) -> PyResult<()> {
    let params = state.dict_new(py, &state.types.parameters)?;
    obj.setattr(intern!(py, "params"), params)
}

fn parse_signed_int(s: &str, max_digits: usize) -> Option<i64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || digits.len() > max_digits || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    s.parse::<i64>().ok()
}

fn parse_month(s: &str) -> Option<i64> {
    if s.is_empty() || s.len() > 2 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok()
}

fn parse_weekday(s: &str) -> Option<(Option<i64>, &str)> {
    let len = s.len().checked_sub(2)?;
    let (prefix, wd) = s.split_at_checked(len)?;
    if !matches!(wd, "SU" | "MO" | "TU" | "WE" | "TH" | "FR" | "SA") {
        return None;
    }
    if prefix.is_empty() {
        return Some((None, wd));
    }
    let (neg, digits) = if let Some(rest) = prefix.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = prefix.strip_prefix('+') {
        (false, rest)
    } else {
        (false, prefix)
    };
    if digits.len() > 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if digits.is_empty() {
        return Some((None, wd));
    }
    let n = digits.parse::<i64>().ok()?;
    Some(((n != 0).then_some(if neg { -n } else { n }), wd))
}

fn collect_rule_entries<'py>(rule: &Bound<'py, PyAny>) -> PyResult<Option<Vec<RuleEntry<'py>>>> {
    let dict = rule.cast::<PyDict>()?;
    let mut entries = Vec::with_capacity(dict.len());
    for (key, value) in dict.iter() {
        if !key.is_instance_of::<PyString>() {
            return Ok(None);
        }
        let Ok(key_cow) = key.cast::<PyString>()?.to_cow() else {
            return Ok(None);
        };
        let Some(rank) = CANONICAL_ORDER.iter().position(|&k| k == key_cow.as_ref()) else {
            return Ok(None);
        };
        entries.push(RuleEntry {
            rank,
            key: key_cow.into_owned(),
            value,
        });
    }
    entries.sort_by_key(|entry| entry.rank);
    Ok(Some(entries))
}

fn write_values<'py>(
    state: &State,
    key: &str,
    value: &Bound<'py, PyAny>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    if value.is_exact_instance_of::<PyList>() {
        return write_iter(state, key, value.cast::<PyList>()?.iter(), zones, out);
    }
    if value.is_exact_instance_of::<PyTuple>() {
        return write_iter(state, key, value.cast::<PyTuple>()?.iter(), zones, out);
    }
    write_one(state, key, value, zones, out)
}

fn write_iter<'py>(
    state: &State,
    key: &str,
    iter: impl Iterator<Item = Bound<'py, PyAny>>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    for (idx, item) in iter.enumerate() {
        if idx > 0 {
            out.push(',');
        }
        if !write_one(state, key, &item, zones, out)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn write_one<'py>(
    state: &State,
    key: &str,
    item: &Bound<'py, PyAny>,
    zones: &mut UtcZones<'py>,
    out: &mut String,
) -> PyResult<bool> {
    match key {
        "FREQ" => write_freq(state, item, out),
        "BYDAY" | "BYWEEKDAY" | "WKST" => write_weekday(state, item, out),
        "BYMONTH" => write_month(state, item, out),
        "UNTIL" => {
            if !item.is_exact_instance_of::<PyDate>() && !item.is_exact_instance_of::<PyDateTime>()
            {
                return Ok(false);
            }
            output::write_when(state, item, false, zones, out)
        }
        "COUNT" | "INTERVAL" | "BYSECOND" | "BYMINUTE" | "BYHOUR" | "BYMONTHDAY" | "BYYEARDAY"
        | "BYWEEKNO" | "BYSETPOS" => write_i32(state, item, out),
        _ => Ok(false),
    }
}

fn write_freq(state: &State, item: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = item.py();
    if !item.get_type().is(state.types.frequency.bind(py))
        && !item.is_exact_instance_of::<PyString>()
    {
        return Ok(false);
    }
    let Ok(text) = item.cast::<PyString>()?.to_cow() else {
        return Ok(false);
    };
    let Some(canon) = FREQUENCIES.iter().find(|f| f.eq_ignore_ascii_case(&text)) else {
        return Ok(false);
    };
    out.push_str(canon);
    Ok(true)
}

fn write_weekday(state: &State, item: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = item.py();
    if !item.get_type().is(state.types.weekday.bind(py)) && !item.is_exact_instance_of::<PyString>()
    {
        return Ok(false);
    }
    let Ok(text) = item.cast::<PyString>()?.to_cow() else {
        return Ok(false);
    };
    if parse_weekday(&text).is_none() {
        return Ok(false);
    }
    out.push_str(&text);
    Ok(true)
}

fn write_i32(state: &State, item: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = item.py();
    if !item.get_type().is(state.types.integer.bind(py)) && !item.is_exact_instance_of::<PyInt>() {
        return Ok(false);
    }
    let n = match item.extract::<i32>() {
        Ok(n) => n,
        Err(err) if err.is_instance_of::<PyOverflowError>(py) => return Ok(false),
        Err(err) => return Err(err),
    };
    let _ = write!(out, "{n}");
    Ok(true)
}

fn write_month(state: &State, item: &Bound<'_, PyAny>, out: &mut String) -> PyResult<bool> {
    let py = item.py();
    let is_month = item.get_type().is(state.types.month.bind(py));
    if !is_month && !item.is_exact_instance_of::<PyInt>() {
        return Ok(false);
    }
    let leap = if is_month {
        match item.getattr(intern!(py, "_leap")) {
            Ok(val) => val.is_truthy()?,
            Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(false),
            Err(err) => return Err(err),
        }
    } else {
        false
    };
    let n = match item.extract::<i64>() {
        Ok(n) if n >= 0 => n,
        Ok(_) => return Ok(false),
        Err(err) if err.is_instance_of::<PyOverflowError>(py) => return Ok(false),
        Err(err) => return Err(err),
    };
    let _ = write!(out, "{n}");
    if leap {
        out.push('L');
    }
    Ok(true)
}
