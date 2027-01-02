//! Guard setup and `parserinfo` / `kwargs` validation for `parser.parse`.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use crate::dt::{exact_ascii, exact_bool, exact_i32};
use crate::guard::Guard;
use crate::parse::parsed::ParseOpts;
use crate::stop::{Found, Stop};

/// Builds the module/class guard covering everything `parse` repeats in Rust.
pub fn build_guard(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Guard> {
    let parser_cls = module.getattr("parser")?;
    let parserinfo_cls = module.getattr("parserinfo")?;
    let result_cls = parser_cls.getattr("_result")?;
    let resultbase_cls = module.getattr("_resultbase")?;
    let timelex_cls = module.getattr("_timelex")?;
    let ymd_cls = module.getattr("_ymd")?;
    let rd_mod = module.getattr("relativedelta")?;
    let rd_cls = rd_mod.getattr("relativedelta")?;
    Guard::new(
        same,
        &[
            (
                module.clone(),
                &[
                    "datetime",
                    "monthrange",
                    "relativedelta",
                    "_timelex",
                    "_ymd",
                    "parser",
                    "parserinfo",
                    "ParserError",
                    "Decimal",
                    "string",
                ],
            ),
            (
                parser_cls,
                &[
                    "_parse",
                    "_parse_numeric_token",
                    "_find_hms_idx",
                    "_assign_hms",
                    "_could_be_tzname",
                    "_ampm_valid",
                    "_adjust_ampm",
                    "_parse_min_sec",
                    "_parse_hms",
                    "_parsems",
                    "_to_decimal",
                    "_build_naive",
                    "_recombine_skipped",
                    "_result",
                ],
            ),
            (result_cls, &["__slots__"]),
            (resultbase_cls, &["__init__", "__len__"]),
            (
                parserinfo_cls,
                &[
                    "jump",
                    "weekday",
                    "month",
                    "hms",
                    "ampm",
                    "pertain",
                    "utczone",
                    "tzoffset",
                    "convertyear",
                    "validate",
                    "UTCZONE",
                    "TZOFFSET",
                ],
            ),
            (
                timelex_cls,
                &[
                    "split",
                    "__init__",
                    "get_token",
                    "__iter__",
                    "__next__",
                    "isword",
                    "isnum",
                    "isspace",
                    "_split_decimal",
                ],
            ),
            (
                ymd_cls,
                &[
                    "__init__",
                    "has_year",
                    "has_month",
                    "has_day",
                    "could_be_day",
                    "append",
                    "_resolve_from_stridxs",
                    "resolve_ymd",
                ],
            ),
            (rd_mod, &["relativedelta"]),
            (rd_cls, &["__init__", "__add__", "__radd__", "_fix"]),
        ],
    )
}

/// Validates class-level `TZOFFSET` and `UTCZONE` and the seven default dicts on `info`.
pub fn check_info_tables(
    py: Python<'_>,
    parserinfo_cls: &Py<PyAny>,
    info_dict: &Bound<'_, PyDict>,
    default_dicts: &[Py<PyAny>; 7],
    default_utczone: &Py<PyAny>,
) -> Found<()> {
    let tzoffset_obj = parserinfo_cls.bind(py).getattr(intern!(py, "TZOFFSET"))?;
    let tzoffset_dict = tzoffset_obj
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    if !tzoffset_dict.is_empty() {
        return Err(Stop::NotMine);
    }
    let utczone_obj = parserinfo_cls.bind(py).getattr(intern!(py, "UTCZONE"))?;
    let utczone_list = utczone_obj
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    if !utczone_list.eq(default_utczone)? {
        return Err(Stop::NotMine);
    }
    let keys = [
        intern!(py, "_jump"),
        intern!(py, "_weekdays"),
        intern!(py, "_months"),
        intern!(py, "_hms"),
        intern!(py, "_ampm"),
        intern!(py, "_utczone"),
        intern!(py, "_pertain"),
    ];
    for (key, saved) in keys.iter().zip(default_dicts) {
        let item = info_dict.get_item(key)?.ok_or(Stop::NotMine)?;
        let dict = item.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        if !dict.eq(saved)? {
            return Err(Stop::NotMine);
        }
    }
    Ok(())
}

/// Extracts `dayfirst`, `yearfirst`, `_year`, and `_century` from a verified `info.__dict__`.
pub fn read_info_scalars(
    py: Python<'_>,
    info_dict: &Bound<'_, PyDict>,
) -> Found<(bool, bool, i32, i32)> {
    let df = exact_bool(
        &info_dict
            .get_item(intern!(py, "dayfirst"))?
            .ok_or(Stop::NotMine)?,
    )?;
    let yf = exact_bool(
        &info_dict
            .get_item(intern!(py, "yearfirst"))?
            .ok_or(Stop::NotMine)?,
    )?;
    let iy = exact_i32(
        &info_dict
            .get_item(intern!(py, "_year"))?
            .ok_or(Stop::NotMine)?,
    )?;
    let ic = exact_i32(
        &info_dict
            .get_item(intern!(py, "_century"))?
            .ok_or(Stop::NotMine)?,
    )?;
    Ok((df, yf, iy, ic))
}

/// Validates and extracts supported `**kwargs` into `ParseOpts`.
pub fn read_opts(
    kwargs_obj: &Bound<'_, PyAny>,
    scalars: (bool, bool, i32, i32),
) -> Found<ParseOpts> {
    let (mut dayfirst, mut yearfirst, info_year, info_century) = scalars;
    let kwargs = kwargs_obj
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    let mut fuzzy = false;
    let mut fuzzy_with_tokens = false;
    for (k, v) in kwargs.iter() {
        let key = exact_ascii(&k)?;
        let flag = if v.is_none() {
            None
        } else {
            Some(exact_bool(&v)?)
        };
        match key.as_ref() {
            "dayfirst" => {
                if let Some(b) = flag {
                    dayfirst = b;
                }
            }
            "yearfirst" => {
                if let Some(b) = flag {
                    yearfirst = b;
                }
            }
            "fuzzy" => fuzzy = flag.unwrap_or(false),
            "fuzzy_with_tokens" => fuzzy_with_tokens = flag.unwrap_or(false),
            _ => return Err(Stop::NotMine),
        }
    }
    Ok(ParseOpts {
        dayfirst,
        yearfirst,
        fuzzy,
        fuzzy_with_tokens,
        info_year,
        info_century,
    })
}
