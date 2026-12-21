//! Reading and representing supported `dateparser.conf.Settings` values.

use std::borrow::Cow;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple, PyType};

use crate::moment::Moment;
use crate::stop::{Step, Stop};

static SETTINGS_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static DATETIME_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static MAPPING_PROXY_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();

/// Ordering of numeric date components.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Order {
    /// Day, month, year.
    Dmy,
    /// Day, year, month.
    Dym,
    /// Month, day, year.
    Mdy,
    /// Month, year, day.
    Myd,
    /// Year, day, month.
    Ydm,
    /// Year, month, day.
    Ymd,
}

impl Order {
    /// Parses a `DATE_ORDER` setting name.
    pub fn from_name(name: &str) -> Option<Order> {
        match name {
            "DMY" => Some(Self::Dmy),
            "DYM" => Some(Self::Dym),
            "MDY" => Some(Self::Mdy),
            "MYD" => Some(Self::Myd),
            "YDM" => Some(Self::Ydm),
            "YMD" => Some(Self::Ymd),
            _ => None,
        }
    }

    /// Returns the three date fields in this order.
    pub fn parts(self) -> [Field; 3] {
        match self {
            Self::Dmy => [Field::Day, Field::Month, Field::Year],
            Self::Dym => [Field::Day, Field::Year, Field::Month],
            Self::Mdy => [Field::Month, Field::Day, Field::Year],
            Self::Myd => [Field::Month, Field::Year, Field::Day],
            Self::Ydm => [Field::Year, Field::Day, Field::Month],
            Self::Ymd => [Field::Year, Field::Month, Field::Day],
        }
    }
}

/// One calendar component of a date.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    /// Calendar year.
    Year,
    /// Calendar month.
    Month,
    /// Day of month.
    Day,
}

/// Preference for missing day or month components.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prefer {
    /// Current day or month.
    Current,
    /// First day or month.
    First,
    /// Last day or month.
    Last,
}

/// Preference for resolving ambiguous dates relative to now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DatesFrom {
    /// Stay in the current period.
    Current,
    /// Prefer past dates.
    Past,
    /// Prefer future dates.
    Future,
}

/// Supported parsers from the `PARSERS` setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parser {
    /// Unix timestamp parser.
    Timestamp,
    /// Freshness / relative date parser.
    Relative,
    /// Custom format parser.
    Formats,
    /// Absolute date/time parser.
    Absolute,
}

/// Rust copy of the supported `Settings` fields.
#[derive(Clone, Debug)]
pub struct Options {
    /// Configured `DATE_ORDER`.
    pub order: Order,
    /// Whether `"DATE_ORDER"` is in `_mod_settings`.
    pub order_is_set: bool,
    /// Configured `PREFER_LOCALE_DATE_ORDER`.
    pub prefer_locale_order: bool,
    /// Configured `PREFER_MONTH_OF_YEAR`.
    pub month_of_year: Prefer,
    /// Configured `PREFER_DAY_OF_MONTH`.
    pub day_of_month: Prefer,
    /// Configured `PREFER_DATES_FROM`.
    pub dates_from: DatesFrom,
    /// Configured `STRICT_PARSING`.
    pub strict_parsing: bool,
    /// Configured `REQUIRE_PARTS`.
    pub require: Vec<Field>,
    /// Configured `RETURN_TIME_AS_PERIOD`.
    pub time_as_period: bool,
    /// Configured `PARSERS`.
    pub parsers: Vec<Parser>,
    /// Configured naive `RELATIVE_BASE`, if any.
    pub base: Option<Moment>,
    /// Configured `IGNORE_SURROUNDING_TEXT`.
    pub ignore_surrounding: bool,
    /// Whether local timezone, falsy `TO_TIMEZONE`, and default awareness all hold.
    pub plain_zone: bool,
}

impl Options {
    /// Returns the library's default settings for unit tests.
    pub fn plain() -> Options {
        Options {
            order: Order::Mdy,
            order_is_set: false,
            prefer_locale_order: true,
            month_of_year: Prefer::Current,
            day_of_month: Prefer::Current,
            dates_from: DatesFrom::Current,
            strict_parsing: false,
            require: Vec::new(),
            time_as_period: false,
            parsers: vec![
                Parser::Timestamp,
                Parser::Relative,
                Parser::Formats,
                Parser::Absolute,
            ],
            base: None,
            ignore_surrounding: false,
            plain_zone: true,
        }
    }
}

const PART_YEAR: u8 = 1;
const PART_MONTH: u8 = 2;
const PART_DAY: u8 = 4;
const PART_TIME: u8 = 8;

/// Set of parsed parts among year, month, day, and time.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Parts(u8);

impl Parts {
    /// Returns a copy with `field` included.
    pub fn with(self, field: Field) -> Parts {
        let bit = match field {
            Field::Year => PART_YEAR,
            Field::Month => PART_MONTH,
            Field::Day => PART_DAY,
        };
        Parts(self.0 | bit)
    }

    /// Returns a copy with time included.
    pub fn with_time(self) -> Parts {
        Parts(self.0 | PART_TIME)
    }

    /// Converts the set into a Python tuple in `(year, month, day, time)` order.
    pub fn to_tuple<'py>(self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let mut items = Vec::with_capacity(4);
        if self.0 & PART_YEAR != 0 {
            items.push(intern!(py, "year").as_any());
        }
        if self.0 & PART_MONTH != 0 {
            items.push(intern!(py, "month").as_any());
        }
        if self.0 & PART_DAY != 0 {
            items.push(intern!(py, "day").as_any());
        }
        if self.0 & PART_TIME != 0 {
            items.push(intern!(py, "time").as_any());
        }
        PyTuple::new(py, items)
    }
}

/// Reads and validates a Python `conf.Settings` object into `Options`.
pub fn read_options(settings: &Bound<'_, PyAny>) -> Step<Options> {
    let py = settings.py();
    check_word_settings(settings)?;
    check_empty_dict(&attr(settings, intern!(py, "TIMEZONE_ABBREVIATIONS"))?)?;
    check_empty_list(&attr(settings, intern!(py, "DEFAULT_LANGUAGES"))?)?;
    if exact_str(&attr(settings, intern!(py, "STRICT_DATE_ORDER"))?)? != "none" {
        return Err(Stop::Decline);
    }
    let order_name = attr(settings, intern!(py, "DATE_ORDER"))?;
    let order = Order::from_name(&exact_str(&order_name)?).ok_or(Stop::Decline)?;
    let order_is_set = read_order_is_set(py, settings)?;
    let month_of_year = read_prefer(&attr(settings, intern!(py, "PREFER_MONTH_OF_YEAR"))?)?;
    let day_of_month = read_prefer(&attr(settings, intern!(py, "PREFER_DAY_OF_MONTH"))?)?;
    let dates_from = read_dates_from(&attr(settings, intern!(py, "PREFER_DATES_FROM"))?)?;
    let require = read_require(&attr(settings, intern!(py, "REQUIRE_PARTS"))?)?;
    let parsers = read_parsers(&attr(settings, intern!(py, "PARSERS"))?)?;
    let base = read_base(py, &attr(settings, intern!(py, "RELATIVE_BASE"))?)?;
    let plain_zone = read_plain_zone(py, settings)?;
    Ok(Options {
        order,
        order_is_set,
        prefer_locale_order: exact_bool(&attr(settings, intern!(py, "PREFER_LOCALE_DATE_ORDER"))?)?,
        month_of_year,
        day_of_month,
        dates_from,
        strict_parsing: exact_bool(&attr(settings, intern!(py, "STRICT_PARSING"))?)?,
        require,
        time_as_period: exact_bool(&attr(settings, intern!(py, "RETURN_TIME_AS_PERIOD"))?)?,
        parsers,
        base,
        ignore_surrounding: exact_bool(&attr(settings, intern!(py, "IGNORE_SURROUNDING_TEXT"))?)?,
        plain_zone,
    })
}

/// Declines unless `settings` is a plain `Settings` object that leaves word handling at its defaults.
pub fn check_word_settings(settings: &Bound<'_, PyAny>) -> Step<()> {
    let py = settings.py();
    let expected = imported(py, &SETTINGS_TYPE, "oxiport_dateparser.conf", "Settings")?;
    if !settings.get_type().is(expected) || !exact_bool(&attr(settings, intern!(py, "NORMALIZE"))?)?
    {
        return Err(Stop::Decline);
    }
    let skipped = exact_list(&attr(settings, intern!(py, "SKIP_TOKENS"))?)?;
    match skipped.get_item(0) {
        Ok(token) if skipped.len() == 1 && exact_str(&token)? == "t" => Ok(()),
        _ => Err(Stop::Decline),
    }
}

fn imported<'py>(
    py: Python<'py>,
    cell: &'static PyOnceLock<Py<PyType>>,
    module: &str,
    name: &str,
) -> Step<&'py Bound<'py, PyType>> {
    cell.import(py, module, name).map_err(|_| Stop::Decline)
}

fn attr<'py>(obj: &Bound<'py, PyAny>, name: &Bound<'py, PyString>) -> Step<Bound<'py, PyAny>> {
    obj.getattr(name).map_err(|_| Stop::Decline)
}

/// Reads a Python `bool`, and nothing else that can be true or false.
pub fn exact_bool(obj: &Bound<'_, PyAny>) -> Step<bool> {
    obj.cast::<PyBool>()
        .map(|b| b.is_true())
        .map_err(|_| Stop::Decline)
}

/// Reads an exact Python `str` without lone surrogates.
pub fn exact_str<'a>(obj: &'a Bound<'_, PyAny>) -> Step<Cow<'a, str>> {
    if !obj.is_exact_instance_of::<PyString>() {
        return Err(Stop::Decline);
    }
    obj.cast::<PyString>()
        .map_err(|_| Stop::Decline)?
        .to_cow()
        .map_err(|_| Stop::Decline)
}

fn exact_list<'py>(obj: &Bound<'py, PyAny>) -> Step<Bound<'py, PyList>> {
    if !obj.is_exact_instance_of::<PyList>() {
        return Err(Stop::Decline);
    }
    obj.cast::<PyList>().cloned().map_err(|_| Stop::Decline)
}

fn check_empty_dict(obj: &Bound<'_, PyAny>) -> Step<()> {
    if !obj.is_exact_instance_of::<PyDict>() {
        return Err(Stop::Decline);
    }
    let dict = obj.cast::<PyDict>().map_err(|_| Stop::Decline)?;
    if dict.is_empty() {
        Ok(())
    } else {
        Err(Stop::Decline)
    }
}

fn check_empty_list(obj: &Bound<'_, PyAny>) -> Step<()> {
    if exact_list(obj)?.is_empty() {
        Ok(())
    } else {
        Err(Stop::Decline)
    }
}

fn read_order_is_set(py: Python<'_>, settings: &Bound<'_, PyAny>) -> Step<bool> {
    let mod_settings = attr(settings, intern!(py, "_mod_settings"))?;
    let is_dict = mod_settings.is_exact_instance_of::<PyDict>();
    let is_proxy = !is_dict
        && mod_settings.get_type().is(imported(
            py,
            &MAPPING_PROXY_TYPE,
            "types",
            "MappingProxyType",
        )?);
    if !is_dict && !is_proxy {
        return Err(Stop::Decline);
    }
    mod_settings
        .contains(intern!(py, "DATE_ORDER"))
        .map_err(|_| Stop::Decline)
}

fn read_prefer(obj: &Bound<'_, PyAny>) -> Step<Prefer> {
    match exact_str(obj)?.as_ref() {
        "current" => Ok(Prefer::Current),
        "first" => Ok(Prefer::First),
        "last" => Ok(Prefer::Last),
        _ => Err(Stop::Decline),
    }
}

fn read_dates_from(obj: &Bound<'_, PyAny>) -> Step<DatesFrom> {
    match exact_str(obj)?.as_ref() {
        "current_period" => Ok(DatesFrom::Current),
        "past" => Ok(DatesFrom::Past),
        "future" => Ok(DatesFrom::Future),
        _ => Err(Stop::Decline),
    }
}

fn read_require(obj: &Bound<'_, PyAny>) -> Step<Vec<Field>> {
    let list = exact_list(obj)?;
    let mut out = Vec::with_capacity(list.len());
    for item in list.iter() {
        let field = match exact_str(&item)?.as_ref() {
            "year" => Field::Year,
            "month" => Field::Month,
            "day" => Field::Day,
            _ => return Err(Stop::Decline),
        };
        out.push(field);
    }
    Ok(out)
}

fn read_parsers(obj: &Bound<'_, PyAny>) -> Step<Vec<Parser>> {
    let list = exact_list(obj)?;
    let mut out = Vec::with_capacity(list.len());
    for item in list.iter() {
        let parser = match exact_str(&item)?.as_ref() {
            "timestamp" => Parser::Timestamp,
            "relative-time" => Parser::Relative,
            "custom-formats" => Parser::Formats,
            "absolute-time" => Parser::Absolute,
            _ => return Err(Stop::Decline),
        };
        out.push(parser);
    }
    Ok(out)
}

fn i32_attr(obj: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Step<i32> {
    attr(obj, name)?.extract::<i32>().map_err(|_| Stop::Decline)
}

fn u32_attr(obj: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Step<u32> {
    attr(obj, name)?.extract::<u32>().map_err(|_| Stop::Decline)
}

fn read_base(py: Python<'_>, obj: &Bound<'_, PyAny>) -> Step<Option<Moment>> {
    if obj.is_none() {
        return Ok(None);
    }
    if let Ok(flag) = obj.cast::<PyBool>() {
        return if flag.is_true() {
            Err(Stop::Decline)
        } else {
            Ok(None)
        };
    }
    if !obj
        .get_type()
        .is(imported(py, &DATETIME_TYPE, "datetime", "datetime")?)
    {
        return Err(Stop::Decline);
    }
    if !attr(obj, intern!(py, "tzinfo"))?.is_none() {
        return Err(Stop::Decline);
    }
    if i32_attr(obj, intern!(py, "fold"))? != 0 {
        return Err(Stop::Decline);
    }
    let moment = Moment {
        year: i32_attr(obj, intern!(py, "year"))?,
        month: u32_attr(obj, intern!(py, "month"))?,
        day: u32_attr(obj, intern!(py, "day"))?,
        hour: u32_attr(obj, intern!(py, "hour"))?,
        minute: u32_attr(obj, intern!(py, "minute"))?,
        second: u32_attr(obj, intern!(py, "second"))?,
        micro: u32_attr(obj, intern!(py, "microsecond"))?,
    };
    if !moment.is_valid() {
        return Err(Stop::Decline);
    }
    Ok(Some(moment))
}

fn read_plain_zone(py: Python<'_>, settings: &Bound<'_, PyAny>) -> Step<bool> {
    let zone = attr(settings, intern!(py, "TIMEZONE"))?;
    let zone = exact_str(&zone)?;
    let to_tz_obj = attr(settings, intern!(py, "TO_TIMEZONE"))?;
    let to_tz_falsy = if to_tz_obj.is_none() {
        true
    } else if let Ok(flag) = to_tz_obj.cast::<PyBool>() {
        if flag.is_true() {
            return Err(Stop::Decline);
        }
        true
    } else {
        exact_str(&to_tz_obj)?.is_empty()
    };
    let aware_obj = attr(settings, intern!(py, "RETURN_AS_TIMEZONE_AWARE"))?;
    let aware_default = if aware_obj.is_exact_instance_of::<PyString>() {
        if exact_str(&aware_obj)? != "default" {
            return Err(Stop::Decline);
        }
        true
    } else if aware_obj.cast::<PyBool>().is_ok() {
        false
    } else {
        return Err(Stop::Decline);
    };
    Ok(zone.to_lowercase().contains("local") && to_tz_falsy && aware_default)
}
