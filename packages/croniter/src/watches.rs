//! Saved Python bindings, guards, and datetime checks for the fast paths.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::clock::WallTime;
use crate::guard::Guard;
use crate::stop::{Found, Stop};

const EXPAND_MODULE_NAMES: &[&str] = &[
    "croniter",
    "EXPANDERS",
    "VALID_LEN_EXPRESSION",
    "UNIX_CRON_LEN",
    "SECOND_CRON_LEN",
    "YEAR_CRON_LEN",
    "MINUTE_FIELD",
    "HOUR_FIELD",
    "DAY_FIELD",
    "MONTH_FIELD",
    "DOW_FIELD",
    "SECOND_FIELD",
    "YEAR_FIELD",
    "step_search_re",
    "star_step_re",
    "start_step_re",
    "only_int_re",
    "field_re",
    "star_or_int_re",
    "special_dow_re",
    "nearest_weekday_re",
    "re_star",
    "hash_expression_re",
    "HashExpander",
];

const EXPAND_CLASS_NAMES: &[&str] = &[
    "_expand",
    "value_alias",
    "_alphaconv",
    "_get_low_from_current_date_number",
    "RANGES",
    "LOWMAP",
    "LEN_MEANS_ALL",
    "ALPHACONV",
];

const SEARCH_MODULE_NAMES: &[&str] = &[
    "croniter",
    "datetime",
    "calendar",
    "UTC_DT",
    "EPOCH",
    "tzutc",
    "datetime_exists",
    "OVERFLOW32B_MODE",
    "DAYS",
    "MARKER",
    "MINUTE_FIELD",
    "HOUR_FIELD",
    "DAY_FIELD",
    "MONTH_FIELD",
    "DOW_FIELD",
    "SECOND_FIELD",
    "YEAR_FIELD",
    "UNIX_CRON_LEN",
    "YEAR_CRON_LEN",
    "re_star",
    "datetime_to_timestamp",
    "_is_leap",
    "_last_day_of_month",
    "_shift_months",
    "_is_successor",
    "_timezone_delta",
    "_add_tzinfo",
];

const SEARCH_CLASS_NAMES: &[&str] = &[
    "_calc_next",
    "_calc",
    "_calc_inner",
    "_get_next_nearest_diff",
    "_get_prev_nearest_diff",
    "_get_nth_weekday_of_month",
    "_get_nearest_weekday",
    "timestamp_to_datetime",
    "datetime_to_timestamp",
    "MONTHS_IN_YEAR",
];

const INIT_ATTR_COUNT: usize = 17;

/// Holds watched module/class references, saved mutable tables, and real datetime types.
#[derive(Debug)]
pub struct Watches {
    expand_guard: Guard,
    search_guard: Guard,
    pub croniter_cls: Py<PyAny>,
    dt_mod: Py<PyAny>,
    pub datetime_cls: Py<PyAny>,
    pub timedelta_cls: Py<PyAny>,
    pub timezone_cls: Py<PyAny>,
    pub utc_tz: Py<PyAny>,
    pub zoneinfo_cls: Py<PyAny>,
    pub tzutc_cls: Py<PyAny>,
    fold_one: Py<PyDict>,
    alphaconv: (Py<PyAny>, Py<PyAny>),
    lowmap: (Py<PyAny>, Py<PyAny>),
    expanders: (Py<PyAny>, Py<PyAny>),
    valid_lens: (Py<PyAny>, Py<PyAny>),
}

impl Watches {
    /// Captures all watched bindings and copies mutable tables at package startup.
    pub fn new(
        module: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
        dt_mod: &Bound<'_, PyAny>,
        zoneinfo_cls: &Bound<'_, PyAny>,
        tzutc_cls: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let py = module.py();
        let croniter_cls = module.getattr("croniter")?;
        let expand_guard = Guard::new(
            same,
            &[
                (module.clone(), EXPAND_MODULE_NAMES),
                (croniter_cls.clone(), EXPAND_CLASS_NAMES),
            ],
        )?;
        let search_guard = Guard::new(
            same,
            &[
                (module.clone(), SEARCH_MODULE_NAMES),
                (croniter_cls.clone(), SEARCH_CLASS_NAMES),
            ],
        )?;
        let deepcopy = py.import("copy")?.getattr("deepcopy")?;
        let timezone_cls = dt_mod.getattr("timezone")?;
        let fold_one = PyDict::new(py);
        fold_one.set_item(pyo3::intern!(py, "fold"), 1u8)?;
        Ok(Self {
            expand_guard,
            search_guard,
            alphaconv: saved_pair(&croniter_cls, "ALPHACONV", &deepcopy)?,
            lowmap: saved_pair(&croniter_cls, "LOWMAP", &deepcopy)?,
            expanders: saved_pair(module, "EXPANDERS", &deepcopy)?,
            valid_lens: saved_pair(module, "VALID_LEN_EXPRESSION", &deepcopy)?,
            croniter_cls: croniter_cls.unbind(),
            dt_mod: dt_mod.clone().unbind(),
            datetime_cls: dt_mod.getattr("datetime")?.unbind(),
            timedelta_cls: dt_mod.getattr("timedelta")?.unbind(),
            utc_tz: timezone_cls.getattr("utc")?.unbind(),
            timezone_cls: timezone_cls.unbind(),
            zoneinfo_cls: zoneinfo_cls.clone().unbind(),
            tzutc_cls: tzutc_cls.clone().unbind(),
            fold_one: fold_one.unbind(),
        })
    }

    /// Verifies that no watched `_expand` binding or mutable table has changed.
    pub fn check_expand(&self, py: Python<'_>) -> Found<()> {
        self.expand_guard.check(py)?;
        check_eq(py, &self.alphaconv)?;
        check_eq(py, &self.lowmap)?;
        check_eq(py, &self.expanders)?;
        check_eq(py, &self.valid_lens)?;
        Ok(())
    }

    /// Verifies class, guards, datetime module, and instance dict for a search call.
    pub fn check_search_instance<'py>(&self, me: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
        let py = me.py();
        if !me.get_type().is(&self.croniter_cls) {
            return Err(Stop::NotMine);
        }
        self.search_guard.check(py)?;
        self.check_datetime(py)?;
        let dict_obj = me.getattr(pyo3::intern!(py, "__dict__"))?;
        let dict = dict_obj
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?
            .clone();
        if dict.len() != INIT_ATTR_COUNT || !has_exact_init_keys(&dict)? {
            return Err(Stop::NotMine);
        }
        Ok(dict)
    }

    /// Constructs a naive `datetime.datetime` with microsecond 0 and fold 0.
    pub fn make_naive_datetime<'py>(
        &self,
        py: Python<'py>,
        wall: WallTime,
    ) -> Found<Bound<'py, PyAny>> {
        Ok(self.datetime_cls.bind(py).call1((
            wall.year,
            wall.month,
            wall.day,
            wall.hour,
            wall.minute,
            wall.second,
        ))?)
    }

    /// Constructs an aware `datetime.datetime` with the given `tzinfo` and `fold`.
    pub fn make_datetime<'py>(
        &self,
        py: Python<'py>,
        wall: WallTime,
        usec: u32,
        tzinfo: &Bound<'py, PyAny>,
        fold_one: bool,
    ) -> Found<Bound<'py, PyAny>> {
        let cls = self.datetime_cls.bind(py);
        let args = (
            wall.year,
            wall.month,
            wall.day,
            wall.hour,
            wall.minute,
            wall.second,
            usec,
            tzinfo,
        );
        if fold_one {
            Ok(cls.call(args, Some(self.fold_one.bind(py)))?)
        } else {
            Ok(cls.call1(args)?)
        }
    }

    /// Visits every held Python object for cyclic garbage collection.
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        self.expand_guard.traverse(visit)?;
        self.search_guard.traverse(visit)?;
        for item in [
            &self.croniter_cls,
            &self.dt_mod,
            &self.datetime_cls,
            &self.timedelta_cls,
            &self.timezone_cls,
            &self.utc_tz,
            &self.zoneinfo_cls,
            &self.tzutc_cls,
        ] {
            visit.call(item)?;
        }
        visit.call(&self.fold_one)?;
        for (live, copy) in [
            &self.alphaconv,
            &self.lowmap,
            &self.expanders,
            &self.valid_lens,
        ] {
            visit.call(live)?;
            visit.call(copy)?;
        }
        Ok(())
    }

    fn check_datetime(&self, py: Python<'_>) -> Found<()> {
        let dt_mod = self.dt_mod.bind(py);
        if !dt_mod
            .getattr(pyo3::intern!(py, "datetime"))?
            .is(&self.datetime_cls)
            || !dt_mod
                .getattr(pyo3::intern!(py, "timedelta"))?
                .is(&self.timedelta_cls)
            || !dt_mod
                .getattr(pyo3::intern!(py, "timezone"))?
                .is(&self.timezone_cls)
        {
            return Err(Stop::NotMine);
        }
        Ok(())
    }
}

fn saved_pair(
    owner: &Bound<'_, PyAny>,
    name: &str,
    deepcopy: &Bound<'_, PyAny>,
) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
    let live = owner.getattr(name)?;
    let copy = deepcopy.call1((&live,))?;
    Ok((live.unbind(), copy.unbind()))
}

fn check_eq(py: Python<'_>, pair: &(Py<PyAny>, Py<PyAny>)) -> Found<()> {
    match pair.0.bind(py).eq(pair.1.bind(py)) {
        Ok(true) => Ok(()),
        _ => Err(Stop::NotMine),
    }
}

fn has_exact_init_keys(dict: &Bound<'_, PyDict>) -> Found<bool> {
    let py = dict.py();
    let keys = [
        pyo3::intern!(py, "_ret_type"),
        pyo3::intern!(py, "_day_or"),
        pyo3::intern!(py, "_implement_cron_bug"),
        pyo3::intern!(py, "second_at_beginning"),
        pyo3::intern!(py, "_expand_from_start_time"),
        pyo3::intern!(py, "_max_years_btw_matches_explicitly_set"),
        pyo3::intern!(py, "_max_years_between_matches"),
        pyo3::intern!(py, "tzinfo"),
        pyo3::intern!(py, "start_time"),
        pyo3::intern!(py, "dst_start_time"),
        pyo3::intern!(py, "cur"),
        pyo3::intern!(py, "expanded"),
        pyo3::intern!(py, "nth_weekday_of_month"),
        pyo3::intern!(py, "expressions"),
        pyo3::intern!(py, "nearest_weekday"),
        pyo3::intern!(py, "fields"),
        pyo3::intern!(py, "_is_prev"),
    ];
    for key in keys {
        if !dict.contains(key)? {
            return Ok(false);
        }
    }
    Ok(true)
}
