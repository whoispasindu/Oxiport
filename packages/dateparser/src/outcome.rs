//! Python boundary helpers for the Rust date parsing engine.

use pyo3::exceptions::{PyOverflowError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFrozenSet, PyInt, PyList, PyModule, PySet, PyTuple, PyType};

use crate::chars::{Text, string_of, text_of};
use crate::daypart::Part;
use crate::moment::Moment;
use crate::options::{Parts, check_word_settings, exact_str};
use crate::stop::{MAX_TEXT, Step, Stop};
use crate::zones::Zone;

static REFS: PyOnceLock<Refs> = PyOnceLock::new();

struct Refs {
    date_mod: Py<PyModule>,
    date_parser_mod: Py<PyModule>,
    freshness_mod: Py<PyModule>,
    parser_mod: Py<PyModule>,
    tz_mod: Py<PyModule>,
    utils_mod: Py<PyModule>,
    date_data_parser: Py<PyType>,
    date_data: Py<PyType>,
    locale: Py<PyType>,
    datetime: Py<PyType>,
    time: Py<PyType>,
    timedelta: Py<PyType>,
    parts_of_day: [Py<PyAny>; 5],
}

/// Completed parse result ready to wrap as a Python `DateData`.
pub struct Resolved {
    /// Final Python `datetime` object.
    pub date_obj: Py<PyAny>,
    /// Period string (`"day"`, `"month"`, `"year"`, `"week"`, `"time"`, `"quarter"`, `"part_of_day"`).
    pub period: &'static str,
    /// Parsed parts set.
    pub parts: Parts,
    /// Locale shortname.
    pub locale: String,
    /// Optional part of day matched from the translation.
    pub part_of_day: Option<Part>,
}

/// Initializes cached Python references.
pub fn prepare(py: Python<'_>) -> PyResult<()> {
    REFS.get_or_try_init(py, || build_refs(py))?;
    Ok(())
}

fn refs(py: Python<'_>) -> Step<&'static Refs> {
    Ok(REFS.get_or_try_init(py, || build_refs(py))?)
}

fn build_refs(py: Python<'_>) -> PyResult<Refs> {
    let date_mod = py.import("oxiport_dateparser.date")?;
    let date_parser_mod = py.import("oxiport_dateparser.date_parser")?;
    let freshness_mod = py.import("oxiport_dateparser.freshness_date_parser")?;
    let parser_mod = py.import("oxiport_dateparser.parser")?;
    let tz_mod = py.import("oxiport_dateparser.timezone_parser")?;
    let locale_mod = py.import("oxiport_dateparser.languages.locale")?;
    let pod_mod = py.import("oxiport_dateparser._parts_of_day")?;
    let dt_mod = py.import("datetime")?;
    let pod_enum = pod_mod.getattr("PartOfDay")?;
    let parts_of_day = [
        pod_enum.getattr("EARLY_MORNING")?.unbind(),
        pod_enum.getattr("MORNING")?.unbind(),
        pod_enum.getattr("AFTERNOON")?.unbind(),
        pod_enum.getattr("EVENING")?.unbind(),
        pod_enum.getattr("NIGHT")?.unbind(),
    ];
    Ok(Refs {
        date_data_parser: get_type(&date_mod, "DateDataParser")?,
        date_data: get_type(&date_mod, "DateData")?,
        locale: get_type(&locale_mod, "Locale")?,
        datetime: get_type(&dt_mod, "datetime")?,
        time: get_type(&dt_mod, "time")?,
        timedelta: get_type(&dt_mod, "timedelta")?,
        date_mod: date_mod.unbind(),
        date_parser_mod: date_parser_mod.unbind(),
        freshness_mod: freshness_mod.unbind(),
        parser_mod: parser_mod.unbind(),
        tz_mod: tz_mod.unbind(),
        utils_mod: py.import("oxiport_dateparser.utils")?.unbind(),
        parts_of_day,
    })
}

fn get_type(module: &Bound<'_, PyModule>, name: &str) -> PyResult<Py<PyType>> {
    Ok(module.getattr(name)?.cast_into::<PyType>()?.unbind())
}

/// Extracts an exact Python `str` without lone surrogates and at most `MAX_TEXT` characters.
pub fn extract_text(obj: &Bound<'_, PyAny>) -> Step<Text> {
    if obj.len().map_or(true, |length| length > MAX_TEXT) {
        return Err(Stop::Decline);
    }
    Ok(text_of(&exact_str(obj)?))
}

/// Extracts a non-negative exact Python `int` (not `bool`) as `usize`.
pub fn extract_usize(obj: &Bound<'_, PyAny>) -> Step<usize> {
    if !obj.is_exact_instance_of::<PyInt>() {
        return Err(Stop::Decline);
    }
    let value: i64 = obj.extract().map_err(|_| Stop::Decline)?;
    usize::try_from(value).map_err(|_| Stop::Decline)
}

/// Checks `DateDataParser.get_date_data` preconditions and returns `parser._settings`.
pub fn check_parser_call<'py>(
    parser: &Bound<'py, PyAny>,
    formats: &Bound<'py, PyAny>,
) -> Step<Bound<'py, PyAny>> {
    let py = parser.py();
    let r = refs(py)?;
    if !parser.get_type().is(r.date_data_parser.bind(py)) {
        return Err(Stop::Decline);
    }
    if !is_empty_formats(formats) {
        return Err(Stop::Decline);
    }
    if !parser
        .getattr(intern!(py, "detect_languages_function"))?
        .is_none()
    {
        return Err(Stop::Decline);
    }
    let try_prev = parser.getattr(intern!(py, "try_previous_locales"))?;
    if !try_prev.is(PyBool::new(py, false).as_any()) {
        return Err(Stop::Decline);
    }
    Ok(parser.getattr(intern!(py, "_settings"))?)
}

fn is_empty_formats(formats: &Bound<'_, PyAny>) -> bool {
    if formats.is_none() {
        return true;
    }
    let is_container = formats.is_exact_instance_of::<PyList>()
        || formats.is_exact_instance_of::<PyTuple>()
        || formats.is_exact_instance_of::<PySet>()
        || formats.is_exact_instance_of::<PyFrozenSet>();
    is_container && formats.len().is_ok_and(|n| n == 0)
}

/// Checks `Locale` and the settings that matter to direct locale hooks.
pub fn check_locale_call(locale: &Bound<'_, PyAny>, settings: &Bound<'_, PyAny>) -> Step<()> {
    check_locale(locale)?;
    check_word_settings(settings)
}

/// Declines subclasses of `Locale`, which can change how it translates.
pub fn check_locale(locale: &Bound<'_, PyAny>) -> Step<()> {
    let py = locale.py();
    if locale.get_type().is(refs(py)?.locale.bind(py)) {
        Ok(())
    } else {
        Err(Stop::Decline)
    }
}

/// Returns the `"HH:MM:SS"` string configured in `settings.PARTS_OF_DAY` for `part`.
pub fn part_time(py: Python<'_>, settings: &Bound<'_, PyAny>, part: Part) -> Step<String> {
    let r = refs(py)?;
    let pod = settings.getattr(intern!(py, "PARTS_OF_DAY"))?;
    let val = pod.getattr(part.name())?;
    if !val.get_type().is(r.time.bind(py)) {
        return Err(Stop::Decline);
    }
    let hour: u32 = val.getattr(intern!(py, "hour"))?.extract()?;
    let minute: u32 = val.getattr(intern!(py, "minute"))?.extract()?;
    let second: u32 = val.getattr(intern!(py, "second"))?.extract()?;
    Ok(format!("{hour:02}:{minute:02}:{second:02}"))
}

/// Builds a `StaticTzInfo` object or Python `None` for an optional `Zone`.
pub fn make_tz(py: Python<'_>, zone: Option<&Zone>) -> Step<Py<PyAny>> {
    let Some(z) = zone else {
        return Ok(py.None());
    };
    let r = refs(py)?;
    let delta = r.timedelta.bind(py).call1((0, z.offset))?;
    let cls = r.tz_mod.bind(py).getattr(intern!(py, "StaticTzInfo"))?;
    Ok(cls.call1((z.name.as_str(), delta))?.unbind())
}

/// Calls `oxiport_dateparser.date._now(settings)` and reads an exact `datetime`.
pub fn date_now(py: Python<'_>, settings: &Bound<'_, PyAny>) -> Step<Moment> {
    let r = refs(py)?;
    let func = r.date_mod.bind(py).getattr(intern!(py, "_now"))?;
    let dt = func.call1((settings,))?;
    read_moment(py, &dt)
}

/// Calls `oxiport_dateparser.parser._now(settings, ptz)` and reads an exact naive `datetime`.
pub fn absolute_now(py: Python<'_>, settings: &Bound<'_, PyAny>, ptz: &Py<PyAny>) -> Step<Moment> {
    let r = refs(py)?;
    let func = r.parser_mod.bind(py).getattr(intern!(py, "_now"))?;
    let dt = func.call1((settings, ptz.bind(py)))?;
    let moment = read_moment(py, &dt)?;
    if !dt.getattr(intern!(py, "tzinfo"))?.is_none() {
        return Err(Stop::Decline);
    }
    Ok(moment)
}

/// Calls `oxiport_dateparser.freshness_date_parser._relative_now(ptz, settings)`.
pub fn relative_now(
    py: Python<'_>,
    settings: &Bound<'_, PyAny>,
    ptz: &Py<PyAny>,
) -> Step<(Moment, Py<PyAny>)> {
    let r = refs(py)?;
    let func = r
        .freshness_mod
        .bind(py)
        .getattr(intern!(py, "_relative_now"))?;
    let dt = func.call1((ptz.bind(py), settings))?;
    let moment = read_moment(py, &dt)?;
    let tzinfo = dt.getattr(intern!(py, "tzinfo"))?.unbind();
    Ok((moment, tzinfo))
}

fn read_moment(py: Python<'_>, obj: &Bound<'_, PyAny>) -> Step<Moment> {
    let r = refs(py)?;
    if !obj.get_type().is(r.datetime.bind(py)) {
        return Err(Stop::Decline);
    }
    Ok(Moment {
        year: obj.getattr(intern!(py, "year"))?.extract()?,
        month: obj.getattr(intern!(py, "month"))?.extract()?,
        day: obj.getattr(intern!(py, "day"))?.extract()?,
        hour: obj.getattr(intern!(py, "hour"))?.extract()?,
        minute: obj.getattr(intern!(py, "minute"))?.extract()?,
        second: obj.getattr(intern!(py, "second"))?.extract()?,
        micro: obj.getattr(intern!(py, "microsecond"))?.extract()?,
    })
}

/// Builds a naive Python `datetime` from `moment`.
pub fn finish_plain(py: Python<'_>, m: Moment) -> Step<Py<PyAny>> {
    let r = refs(py)?;
    let dt = r
        .datetime
        .bind(py)
        .call1((m.year, m.month, m.day, m.hour, m.minute, m.second, m.micro))?;
    Ok(dt.unbind())
}

/// Declines unless the local time zone can be read, as the original warns and gives up otherwise.
pub fn check_local_zone(py: Python<'_>) -> Step<()> {
    let utils = refs(py)?.utils_mod.bind(py);
    utils
        .call_method0(intern!(py, "get_localzone"))
        .map_err(|_| Stop::Decline)?;
    Ok(())
}

/// Finalizes an absolute parsed `Moment` via `date_parser._finish`.
pub fn finish_absolute(
    py: Python<'_>,
    m: Moment,
    ptz: &Py<PyAny>,
    settings: &Bound<'_, PyAny>,
) -> Step<Py<PyAny>> {
    let r = refs(py)?;
    let dt = finish_plain(py, m)?;
    let func = r.date_parser_mod.bind(py).getattr(intern!(py, "_finish"))?;
    Ok(func.call1((dt.bind(py), ptz.bind(py), settings))?.unbind())
}

/// Finalizes a relative parsed `Moment`, directly or via `freshness_date_parser._finish`.
pub fn finish_relative(
    py: Python<'_>,
    m: Moment,
    now_tz: &Py<PyAny>,
    ptz: &Py<PyAny>,
    settings: &Bound<'_, PyAny>,
    plain: bool,
) -> Step<Py<PyAny>> {
    let dt = finish_plain(py, m)?;
    if plain {
        return Ok(dt);
    }
    let r = refs(py)?;
    let func = r.freshness_mod.bind(py).getattr(intern!(py, "_finish"))?;
    Ok(func
        .call1((dt.bind(py), now_tz.bind(py), ptz.bind(py), settings))?
        .unbind())
}

/// Calls `oxiport_dateparser.date.get_date_from_timestamp(text, settings)`.
pub fn timestamp_date(
    py: Python<'_>,
    text: &[char],
    settings: &Bound<'_, PyAny>,
) -> Step<Option<Py<PyAny>>> {
    let r = refs(py)?;
    let func = r
        .date_mod
        .bind(py)
        .getattr(intern!(py, "get_date_from_timestamp"))?;
    let s = string_of(text);
    let dt = func.call1((s.as_str(), settings))?;
    if dt.is_none() || !dt.is_instance(r.datetime.bind(py).as_any())? {
        return Ok(None);
    }
    Ok(Some(dt.unbind()))
}

/// Builds a populated Python `DateData` instance.
pub fn build_date_data(py: Python<'_>, resolved: Resolved) -> Step<Py<PyAny>> {
    let r = refs(py)?;
    let kwargs = PyDict::new(py);
    kwargs.set_item(intern!(py, "date_obj"), resolved.date_obj.bind(py))?;
    kwargs.set_item(intern!(py, "period"), resolved.period)?;
    kwargs.set_item(intern!(py, "locale"), resolved.locale.as_str())?;
    kwargs.set_item(intern!(py, "parts"), resolved.parts.to_tuple(py)?)?;
    let data = r.date_data.bind(py).call((), Some(&kwargs))?;
    if let Some(part) = resolved.part_of_day {
        let idx = part_index(part);
        if let Some(value) = r.parts_of_day.get(idx) {
            data.setattr(intern!(py, "part_of_day"), value.bind(py))?;
        }
    }
    Ok(data.unbind())
}

/// Builds an empty Python `DateData(date_obj=None, period="day", locale=None)`.
pub fn build_empty_date_data(py: Python<'_>) -> Step<Py<PyAny>> {
    let r = refs(py)?;
    let kwargs = PyDict::new(py);
    kwargs.set_item(intern!(py, "date_obj"), py.None())?;
    kwargs.set_item(intern!(py, "period"), "day")?;
    kwargs.set_item(intern!(py, "locale"), py.None())?;
    Ok(r.date_data.bind(py).call((), Some(&kwargs))?.unbind())
}

fn part_index(part: Part) -> usize {
    match part {
        Part::EarlyMorning => 0,
        Part::Morning => 1,
        Part::Afternoon => 2,
        Part::Evening => 3,
        Part::Night => 4,
    }
}

/// Returns whether `err` is a Python `ValueError` or `OverflowError`.
pub fn is_value_or_overflow(py: Python<'_>, err: &PyErr) -> bool {
    err.is_instance_of::<PyValueError>(py) || err.is_instance_of::<PyOverflowError>(py)
}

/// Returns whether `err` is a Python `ValueError`.
pub fn is_value_error(py: Python<'_>, err: &PyErr) -> bool {
    err.is_instance_of::<PyValueError>(py)
}
