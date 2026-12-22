//! Verifies that Python functions, methods, classes, and constants replaced by Rust are untouched.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString};

use crate::stop::{Step, Stop};

static GUARD: PyOnceLock<Guard> = PyOnceLock::new();

struct WatchedEntry {
    proxy: Py<PyAny>,
    items: Vec<(Py<PyString>, Option<Py<PyAny>>)>,
}

struct Guard {
    entries: Vec<WatchedEntry>,
    lists: Vec<(Py<PyList>, Py<PyList>)>,
    objects: Vec<Py<PyDict>>,
    parser_methods: Vec<Py<PyString>>,
}

/// The objects that do the work, which have no attributes of their own.
const OBJECTS: [(&str, &str); 3] = [
    ("oxiport_dateparser.date_parser", "date_parser"),
    (
        "oxiport_dateparser.freshness_date_parser",
        "freshness_date_parser",
    ),
    ("oxiport_dateparser.parser", "time_parser"),
];

const WATCHED: &[(&str, &str, &[&str])] = &[
    (
        "oxiport_dateparser.date",
        "",
        &[
            "sanitize_date",
            "sanitize_spaces",
            "_replace_quarter",
            "parse_with_formats",
            "freshness_date_parser",
            "date_parser",
            "pop_tz_offset_from_string",
            "_parse_absolute",
            "_replace_part_of_day",
            "DateData",
            "_DateLocaleParser",
            "_is_short_roman_year",
            "_roman_to_int",
            "_roman_year_to_digits",
            "_decimal_comma_to_point",
            "_RE_ROMAN_YEAR",
            "_RE_QUARTER",
            "RE_SEARCH_TIMESTAMP",
            "RE_SANITIZE_SKIP",
            "RE_SANITIZE_RUSSIAN",
            "RE_SANITIZE_CROATIAN",
            "RE_SANITIZE_PERIOD",
            "RE_SANITIZE_DECIMAL_COMMA",
            "RE_SANITIZE_ON",
            "RE_SANITIZE_APOSTROPHE",
            "RE_SANITIZE_DASH",
            "RE_NBSP",
            "RE_SPACES",
            "RE_TRIM_SPACES",
            "_RE_FOUR_DIGITS",
            "_RE_COPYRIGHT",
            "_ROMAN_NUMERAL_VALUES",
            "_MONTHS",
            "_MAX_TRANSLATIONS",
            "_VARIANT_LETTERS",
        ],
    ),
    (
        "oxiport_dateparser.date",
        "DateDataParser",
        &[
            "get_date_data",
            "_parse_using_applicable_locales",
            "_parse_using_locale",
            "_parse_with_short_roman_year",
            "_get_applicable_locales",
            "_is_applicable_locale",
        ],
    ),
    (
        "oxiport_dateparser.date",
        "_DateLocaleParser",
        &[
            "__init__",
            "_parse",
            "_parse_unless_failed",
            "_parse_translation",
            "_try_timestamp_parser",
            "_try_timestamp",
            "_try_freshness_parser",
            "_try_absolute_parser",
            "_outcome_key",
            "_date_order",
            "_try_parser",
            "_parsers",
            "_translate",
            "_set_translated_date",
            "_get_translated_date",
            "_is_valid_date_data",
        ],
    ),
    (
        "oxiport_dateparser.languages.locale",
        "",
        &[
            "normalize_unicode",
            "_compile_simplification",
            "_translate_letters",
            "_parse_bool",
            "_MAX_TRANSLATIONS",
            "_VARIANT_LETTERS",
            "_LETTER_VARIANTS",
            "_LETTER_VARIANT_LANGUAGES",
            "NUMERAL_PATTERN",
            "PUNCTUATION",
            "int",
        ],
    ),
    (
        "oxiport_dateparser.languages.locale",
        "Locale",
        &[
            "__init__",
            "_native",
            "is_applicable",
            "translate",
            "_translate",
            "_translate_numerals",
            "_get_relative_translations",
            "_generate_relative_translations",
            "_simplify",
            "_apply_simplifications",
            "_process_russian_compound_ordinals",
            "_get_simplifications",
            "_generate_simplifications",
            "_clear_future_words",
            "_join",
            "_get_dictionary",
            "_get_normalized_dictionary",
            "_bind_settings",
            "_get_splitters",
            "_set_splitters",
            "_get_wordchars",
            "_set_wordchars",
            "_generate_normalized_dictionary",
        ],
    ),
    (
        "oxiport_dateparser.languages.dictionary",
        "",
        &[
            "ALWAYS_KEEP_TOKENS",
            "KNOWN_WORD_TOKENS",
            "PARSER_HARDCODED_TOKENS",
            "PARSER_KNOWN_TOKENS",
            "PARENTHESES_PATTERN",
            "NUMERAL_PATTERN",
            "KEEP_TOKEN_PATTERN",
            "_WEEKDAY_TOKENS",
            "_MONTH_TOKENS",
            "_parse_bool",
            "normalize_unicode",
        ],
    ),
    (
        "oxiport_dateparser.languages.dictionary",
        "Dictionary",
        &[
            "__init__",
            "_is_unambiguous_month",
            "__contains__",
            "__getitem__",
            "__iter__",
            "_get_meanings",
            "are_tokens_valid",
            "_is_known_token",
            "split",
            "_split_by_known_words",
            "_split_by_numerals",
            "_should_capture",
            "_get_sorted_words_from_cache",
            "_get_split_regex_cache",
            "_construct_split_regex",
            "_get_sorted_relative_strings_from_cache",
            "_get_split_relative_regex_cache",
            "_construct_split_relative_regex",
            "_get_match_relative_regex_cache",
            "_construct_match_relative_regex",
        ],
    ),
    (
        "oxiport_dateparser.languages.dictionary",
        "NormalizedDictionary",
        &["__init__", "_normalize"],
    ),
    (
        "oxiport_dateparser.languages.loader",
        "",
        &["language_order", "_LANGUAGE_POSITIONS"],
    ),
    (
        "oxiport_dateparser.languages.loader",
        "LocaleDataLoader",
        &["get_locales", "_load_data"],
    ),
    (
        "oxiport_dateparser.date_parser",
        "",
        &[
            "date_parser",
            "strip_braces",
            "pop_tz_offset_from_string",
            "_finish",
            "_get_localzone",
        ],
    ),
    (
        "oxiport_dateparser.date_parser",
        "DateParser",
        &["parse", "_parse_with_parts"],
    ),
    (
        "oxiport_dateparser.freshness_date_parser",
        "",
        &[
            "freshness_date_parser",
            "PATTERN",
            "_GLUED_QUANTITY",
            "_DAY_OF_MONTH",
            "_finish",
            "_get_localzone",
            "_UNITS",
            "time_parser",
            "strip_braces",
            "pop_tz_offset_from_string",
        ],
    ),
    (
        "oxiport_dateparser.freshness_date_parser",
        "FreshnessDateDataParser",
        &[
            "_are_all_words_units",
            "_parse_time",
            "parse",
            "_parse_with_parts",
            "_parse_date",
            "get_kwargs",
            "get_date_data",
        ],
    ),
    (
        "oxiport_dateparser.parser",
        "",
        &[
            "_parse_absolute",
            "time_parser",
            "strptime",
            "MERIDIAN",
            "MICROSECOND",
            "HOUR_MINUTE_REGEX",
            "_RANGE_DASHES",
            "resolve_date_order",
            "_check_strict_parsing",
            "_get_missing_error",
            "get_unresolved_attrs",
        ],
    ),
    (
        "oxiport_dateparser.parser",
        "_parser",
        &[
            "__init__",
            "_is_range",
            "_has_month_name",
            "_month_number_becomes_day",
            "_unparsed_number_error",
            "_is_date_part",
            "_get_period",
            "_get_parts",
            "_get_datetime_obj",
            "_get_correct_leap_year",
            "_set_relative_base",
            "_get_datetime_obj_params",
            "_get_date_obj",
            "_results",
            "_correct_for_time_frame",
            "_correct_for_day",
            "_correct_for_month",
            "_parse_with_parts",
            "_parse",
            "alpha_directives",
            "num_directives",
        ],
    ),
    (
        "oxiport_dateparser.parser",
        "tokenizer",
        &[
            "__init__",
            "_isletter",
            "_isdigit",
            "_switch",
            "tokenize",
            "digits",
            "letters",
        ],
    ),
    (
        "oxiport_dateparser.timezone_parser",
        "",
        &[
            "_find_tz",
            "_search_and_pop_tz",
            "pop_tz_offset_from_string",
            "_MAX_EXTRA_TZ",
            "_tz_regexes",
            "_build_tz_regexes",
        ],
    ),
    (
        "oxiport_dateparser.utils",
        "",
        &[
            "_get_localzone",
            "normalize_unicode",
            "strip_braces",
            "set_correct_day_from_settings",
            "set_correct_month_from_settings",
            "get_last_day_of_month",
            "get_next_leap_year",
            "get_previous_leap_year",
        ],
    ),
    (
        "oxiport_dateparser._parts_of_day",
        "",
        &[
            "_replace_part_of_day",
            "_meridiem",
            "_PART_OF_DAY_PATTERN",
            "_TIME_PATTERN",
            "_TRAILING_NUMBER_PATTERN",
        ],
    ),
];

/// Records all watched Python objects once; called at package initialization.
pub fn record(py: Python<'_>) -> PyResult<()> {
    GUARD.get_or_try_init(py, || build(py))?;
    Ok(())
}

/// Declines unless every recorded object is still the one that Rust stands in for.
pub fn check(py: Python<'_>) -> Step<()> {
    let untouched = GUARD.get(py).is_some_and(|guard| {
        guard.entries.iter().all(|entry| entry_untouched(py, entry))
            && guard.objects.iter().all(|dict| dict.bind(py).is_empty())
            && guard
                .lists
                .iter()
                .all(|(list, copy)| list.bind(py).eq(copy).unwrap_or(false))
    });
    if untouched {
        Ok(())
    } else {
        Err(Stop::Decline)
    }
}

/// Declines if a method that Rust stands in for was replaced on this one `DateDataParser`.
pub fn check_parser(parser: &Bound<'_, PyAny>) -> Step<()> {
    let py = parser.py();
    let guard = GUARD.get(py).ok_or(Stop::Decline)?;
    let attributes = parser.getattr(intern!(py, "__dict__"))?;
    let attributes = attributes.cast::<PyDict>().map_err(|_| Stop::Decline)?;
    for name in &guard.parser_methods {
        if attributes.contains(name)? {
            return Err(Stop::Decline);
        }
    }
    Ok(())
}

fn build(py: Python<'_>) -> PyResult<Guard> {
    let mut entries = Vec::with_capacity(WATCHED.len() + 1);
    let mut lists = Vec::new();
    let mut parser_methods = Vec::new();
    for &(module_name, class_name, names) in WATCHED {
        let entry = load_entry(py, module_name, class_name, names)?;
        if class_name == "DateDataParser" {
            parser_methods.extend(entry.items.iter().map(|(name, _)| name.clone_ref(py)));
        } else if class_name.is_empty() {
            lists.extend(public_lists(py, &entry)?);
        }
        entries.push(entry);
    }
    entries.push(load_parsers(py)?);
    let mut objects = Vec::with_capacity(OBJECTS.len());
    for (module_name, name) in OBJECTS {
        let object = py.import(module_name)?.getattr(name)?;
        let attributes = object.getattr(intern!(py, "__dict__"))?;
        objects.push(attributes.cast_into::<PyDict>()?.unbind());
    }
    Ok(Guard {
        entries,
        lists,
        objects,
        parser_methods,
    })
}

/// Finds the lists that a program can change, and copies them.
fn public_lists(py: Python<'_>, entry: &WatchedEntry) -> PyResult<Vec<(Py<PyList>, Py<PyList>)>> {
    let mut lists = Vec::new();
    for (name, value) in &entry.items {
        let Some(value) = value else { continue };
        if name.bind(py).to_cow()?.starts_with('_') {
            continue;
        }
        if let Ok(list) = value.bind(py).cast_exact::<PyList>() {
            let copy = list.get_slice(0, list.len());
            lists.push((list.clone().unbind(), copy.unbind()));
        }
    }
    Ok(lists)
}

/// Records `names` in a module or class. A built-in that the module does not redefine must stay so.
fn load_entry(
    py: Python<'_>,
    module_name: &str,
    class_name: &str,
    names: &[&str],
) -> PyResult<WatchedEntry> {
    let builtins = py.import("builtins")?;
    let module = py.import(module_name)?;
    let target = if class_name.is_empty() {
        module.into_any()
    } else {
        module.getattr(class_name)?
    };
    let proxy = target.getattr(intern!(py, "__dict__"))?;
    let mut items = Vec::with_capacity(names.len());
    for &name in names {
        let key = PyString::intern(py, name);
        let value = proxy.get_item(&key).ok().map(Bound::unbind);
        if value.is_none() {
            builtins.getattr(&key)?;
        }
        items.push((key.unbind(), value));
    }
    Ok(WatchedEntry {
        proxy: proxy.unbind(),
        items,
    })
}

fn load_parsers(py: Python<'_>) -> PyResult<WatchedEntry> {
    let parsers = py
        .import("oxiport_dateparser.date")?
        .getattr("_DateLocaleParser")?
        .getattr("_parsers")?
        .cast_into::<PyDict>()?;
    let mut items = Vec::with_capacity(parsers.len());
    for (key, value) in &parsers {
        items.push((key.cast_into::<PyString>()?.unbind(), Some(value.unbind())));
    }
    Ok(WatchedEntry {
        proxy: parsers.into_any().unbind(),
        items,
    })
}

fn entry_untouched(py: Python<'_>, entry: &WatchedEntry) -> bool {
    let proxy = entry.proxy.bind(py);
    entry
        .items
        .iter()
        .all(|(key, value)| match (proxy.get_item(key.bind(py)), value) {
            (Ok(current), Some(recorded)) => current.is(recorded.bind(py)),
            (Err(_), None) => true,
            _ => false,
        })
}
