//! Cached Python types, methods, and monkeypatch guards for the Rust core.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyModule, PySet, PyString, PyType};

static STATE: PyOnceLock<State> = PyOnceLock::new();

/// Recorded attributes of one watched Python class.
pub struct Watched {
    proxy: Py<PyAny>,
    len: usize,
    present: Vec<(Py<PyString>, Py<PyAny>)>,
    absent: Vec<Py<PyString>>,
}

const WATCHED_ATTRS: &[&str] = &[
    "__new__",
    "__init__",
    "__setitem__",
    "__getitem__",
    "from_ical",
    "to_ical",
    "params",
    "encoding",
    "sorted_items",
    "to_property_type",
    "raw_parts",
    "parts",
    "from_parts",
    "get_value_from_content_line",
    "parse_type",
    "types",
    "always_quoted",
    "quote_also",
    "td",
    "format",
    "min",
    "max",
    "canonical_order",
    "frequencies",
    "week_days",
    "is_utc",
    "ignore_exceptions",
    "localize",
    "localize_utc",
];

/// Python classes used by the Rust reader and writer.
pub struct Types {
    /// `oxiport_icalendar.cal.component.Component`.
    pub component: Py<PyType>,
    /// `oxiport_icalendar.parser.parameter.Parameters`.
    pub parameters: Py<PyType>,
    /// `oxiport_icalendar.parser.content_line.Contentline`.
    pub content_line: Py<PyType>,
    /// `oxiport_icalendar.prop.vText`.
    pub text: Py<PyType>,
    /// `oxiport_icalendar.prop.vUri`.
    pub uri: Py<PyType>,
    /// `oxiport_icalendar.prop.vCalAddress`.
    pub address: Py<PyType>,
    /// `oxiport_icalendar.prop.vUnknown`.
    pub unknown: Py<PyType>,
    /// `oxiport_icalendar.prop.vInt`.
    pub integer: Py<PyType>,
    /// `oxiport_icalendar.prop.vDDDTypes`.
    pub moment: Py<PyType>,
    /// `oxiport_icalendar.prop.vDDDLists`.
    pub moments: Py<PyType>,
    /// `oxiport_icalendar.prop.vUTCOffset`.
    pub offset: Py<PyType>,
    /// `oxiport_icalendar.prop.vCategory`.
    pub category: Py<PyType>,
    /// `oxiport_icalendar.prop.vRecur`.
    pub recur: Py<PyType>,
    /// `oxiport_icalendar.prop.vFrequency`.
    pub frequency: Py<PyType>,
    /// `oxiport_icalendar.prop.vWeekday`.
    pub weekday: Py<PyType>,
    /// `oxiport_icalendar.prop.vMonth`.
    pub month: Py<PyType>,
    /// `zoneinfo.ZoneInfo`.
    pub zone: Py<PyType>,
    /// `datetime.timezone`.
    pub fixed_zone: Py<PyType>,
    /// `oxiport_icalendar.timezone.zoneinfo.ZONEINFO`.
    pub zone_provider: Py<PyType>,
}

/// Plain functions captured from `Component` when prepared.
pub struct Methods {
    /// `Component.add`.
    pub add: Py<PyAny>,
    /// `Component.add_component`.
    pub add_component: Py<PyAny>,
    /// `Component.__setitem__`.
    pub set: Py<PyAny>,
    /// `Component.__contains__`.
    pub contains: Py<PyAny>,
    /// `Component.__getitem__`.
    pub get: Py<PyAny>,
    /// `Component.content_line`.
    pub content_line: Py<PyAny>,
    /// `Component.content_lines`.
    pub content_lines: Py<PyAny>,
    /// `Component.property_items`.
    pub property_items: Py<PyAny>,
    /// `Component.sorted_keys`.
    pub sorted_keys: Py<PyAny>,
    /// `Component.keys`.
    pub keys: Py<PyAny>,
}

/// Prepared handles to Python objects used across calls.
pub struct State {
    /// Cached Python types.
    pub types: Types,
    /// Bound `object.__new__`.
    pub new_object: Py<PyAny>,
    /// Bound `str.__new__`.
    pub new_str: Py<PyAny>,
    /// Bound `int.__new__`.
    pub new_int: Py<PyAny>,
    /// Bound `collections.OrderedDict.__new__`.
    pub new_dict: Py<PyAny>,
    /// Unbound `collections.OrderedDict.__setitem__`.
    pub set_item: Py<PyAny>,
    /// `oxiport_icalendar.timezone.tzp`.
    pub tzp: Py<PyAny>,
    /// `oxiport_icalendar.timezone.tzid.is_utc`.
    pub is_utc: Py<PyAny>,
    /// `Component.types_factory`.
    pub types_factory: Py<PyAny>,
    /// `Parameters.always_quoted`.
    pub always_quoted: Py<PyAny>,
    /// `Parameters.quote_also`.
    pub quote_also: Py<PyAny>,
    /// Original methods on `Component`.
    pub methods: Methods,
    /// Watched classes and their recorded attributes.
    pub watched: Vec<Watched>,
    /// The names that a program replaced in the package's modules.
    replaced: Py<PySet>,
    /// `vRecur.types` and its recorded entries.
    rule_types: (Py<PyDict>, Py<PyDict>),
}

impl State {
    /// Creates an empty instance of an `OrderedDict` subclass.
    pub fn dict_new<'py>(
        &self,
        py: Python<'py>,
        class: &Py<PyType>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.new_dict.bind(py).call1((class.bind(py),))
    }

    /// Creates a new instance of a `str` subclass.
    pub fn str_new<'py>(
        &self,
        py: Python<'py>,
        class: &Py<PyType>,
        text: &str,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.new_str.bind(py).call1((class.bind(py), text))
    }

    /// Creates a new instance of an `int` subclass.
    pub fn int_new<'py>(
        &self,
        py: Python<'py>,
        class: &Py<PyType>,
        number: i64,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.new_int.bind(py).call1((class.bind(py), number))
    }

    /// Creates an uninitialized instance of an `object` subclass.
    pub fn object_new<'py>(
        &self,
        py: Python<'py>,
        class: &Py<PyType>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.new_object.bind(py).call1((class.bind(py),))
    }

    /// Inserts `key` and `value` into an `OrderedDict` subclass.
    pub fn set<'py>(
        &self,
        dict: &Bound<'py, PyAny>,
        key: &Bound<'py, PyAny>,
        value: &Bound<'py, PyAny>,
    ) -> PyResult<()> {
        self.set_item.bind(dict.py()).call1((dict, key, value))?;
        Ok(())
    }
}

/// Builds and stores the global `State` once.
pub fn prepare(replaced: &Bound<'_, PySet>) -> PyResult<()> {
    let py = replaced.py();
    STATE.get_or_try_init(py, || build(replaced))?;
    Ok(())
}

/// Returns the prepared `State`, or `None` before `prepare` or after monkeypatching.
pub fn get(py: Python<'_>) -> Option<&'static State> {
    let state = STATE.get(py)?;
    unchanged(py, state).then_some(state)
}

fn build(replaced: &Bound<'_, PySet>) -> PyResult<State> {
    let py = replaced.py();
    let types = load_types(py)?;
    let builtins = py.import("builtins")?;
    let collections = py.import("collections")?;
    let ordered_dict = collections.getattr("OrderedDict")?;
    let tz_mod = py.import("oxiport_icalendar.timezone")?;
    let tzid_mod = py.import("oxiport_icalendar.timezone.tzid")?;
    let tzp = tz_mod.getattr("tzp")?;
    let component = types.component.bind(py);
    let parameters = types.parameters.bind(py);
    let types_factory = component.getattr("types_factory")?.unbind();
    let always_quoted = parameters.getattr("always_quoted")?.unbind();
    let quote_also = parameters.getattr("quote_also")?.unbind();
    let methods = load_methods(component)?;
    let watched = load_watched(py, &types, &tzp.get_type())?;
    let rule_types = types.recur.bind(py).getattr("types")?;
    let rule_types = rule_types.cast_into::<PyDict>()?;
    let recorded = PyDict::new(py);
    for (name, class) in &rule_types {
        recorded.set_item(name, class)?;
    }
    Ok(State {
        new_object: builtins.getattr("object")?.getattr("__new__")?.unbind(),
        new_str: builtins.getattr("str")?.getattr("__new__")?.unbind(),
        new_int: builtins.getattr("int")?.getattr("__new__")?.unbind(),
        new_dict: ordered_dict.getattr("__new__")?.unbind(),
        set_item: ordered_dict.getattr("__setitem__")?.unbind(),
        tzp: tzp.unbind(),
        is_utc: tzid_mod.getattr("is_utc")?.unbind(),
        types_factory,
        always_quoted,
        quote_also,
        types,
        methods,
        watched,
        replaced: replaced.clone().unbind(),
        rule_types: (rule_types.unbind(), recorded.unbind()),
    })
}

fn load_types(py: Python<'_>) -> PyResult<Types> {
    let cal_component = py.import("oxiport_icalendar.cal.component")?;
    let parser_param = py.import("oxiport_icalendar.parser.parameter")?;
    let parser_line = py.import("oxiport_icalendar.parser.content_line")?;
    let prop = py.import("oxiport_icalendar.prop")?;
    let zoneinfo = py.import("zoneinfo")?;
    let datetime = py.import("datetime")?;
    let tz_zoneinfo = py.import("oxiport_icalendar.timezone.zoneinfo")?;
    Ok(Types {
        component: get_type(&cal_component, "Component")?,
        parameters: get_type(&parser_param, "Parameters")?,
        content_line: get_type(&parser_line, "Contentline")?,
        text: get_type(&prop, "vText")?,
        uri: get_type(&prop, "vUri")?,
        address: get_type(&prop, "vCalAddress")?,
        unknown: get_type(&prop, "vUnknown")?,
        integer: get_type(&prop, "vInt")?,
        moment: get_type(&prop, "vDDDTypes")?,
        moments: get_type(&prop, "vDDDLists")?,
        offset: get_type(&prop, "vUTCOffset")?,
        category: get_type(&prop, "vCategory")?,
        recur: get_type(&prop, "vRecur")?,
        frequency: get_type(&prop, "vFrequency")?,
        weekday: get_type(&prop, "vWeekday")?,
        month: get_type(&prop, "vMonth")?,
        zone: get_type(&zoneinfo, "ZoneInfo")?,
        fixed_zone: get_type(&datetime, "timezone")?,
        zone_provider: get_type(&tz_zoneinfo, "ZONEINFO")?,
    })
}

fn load_methods(component: &Bound<'_, PyType>) -> PyResult<Methods> {
    Ok(Methods {
        add: component.getattr("add")?.unbind(),
        add_component: component.getattr("add_component")?.unbind(),
        set: component.getattr("__setitem__")?.unbind(),
        contains: component.getattr("__contains__")?.unbind(),
        get: component.getattr("__getitem__")?.unbind(),
        content_line: component.getattr("content_line")?.unbind(),
        content_lines: component.getattr("content_lines")?.unbind(),
        property_items: component.getattr("property_items")?.unbind(),
        sorted_keys: component.getattr("sorted_keys")?.unbind(),
        keys: component.getattr("keys")?.unbind(),
    })
}

fn load_watched(
    py: Python<'_>,
    types: &Types,
    tzp_type: &Bound<'_, PyType>,
) -> PyResult<Vec<Watched>> {
    let prop = py.import("oxiport_icalendar.prop")?;
    let caseless = py.import("oxiport_icalendar.caselessdict")?;
    let mut watched = Vec::new();
    let stored = [
        &types.parameters,
        &types.content_line,
        &types.text,
        &types.uri,
        &types.address,
        &types.unknown,
        &types.integer,
        &types.moment,
        &types.moments,
        &types.offset,
        &types.category,
        &types.recur,
        &types.frequency,
        &types.weekday,
        &types.month,
        &types.zone_provider,
    ];
    for class in stored {
        watched.push(watch_class(py, class.bind(py).as_any())?);
    }
    for name in ["vDatetime", "vDate", "vDuration"] {
        watched.push(watch_class(py, &prop.getattr(name)?)?);
    }
    watched.push(watch_class(py, &caseless.getattr("CaselessDict")?)?);
    watched.push(watch_class(py, tzp_type.as_any())?);
    Ok(watched)
}

fn watch_class(py: Python<'_>, class: &Bound<'_, PyAny>) -> PyResult<Watched> {
    let dict = class.getattr(intern!(py, "__dict__"))?;
    let len = dict.len()?;
    let mut present = Vec::new();
    let mut absent = Vec::new();
    for &attr in WATCHED_ATTRS {
        let key = PyString::intern(py, attr);
        if dict.contains(&key)? {
            let value = dict.get_item(&key)?;
            present.push((key.unbind(), value.unbind()));
        } else {
            absent.push(key.unbind());
        }
    }
    Ok(Watched {
        proxy: dict.unbind(),
        len,
        present,
        absent,
    })
}

fn unchanged(py: Python<'_>, state: &State) -> bool {
    state.replaced.bind(py).is_empty()
        && state.watched.iter().all(|w| class_unchanged(py, w))
        && same_entries(state.rule_types.0.bind(py), state.rule_types.1.bind(py))
}

fn same_entries(dict: &Bound<'_, PyDict>, recorded: &Bound<'_, PyDict>) -> bool {
    dict.len() == recorded.len()
        && recorded
            .iter()
            .all(|(key, value)| matches!(dict.get_item(key), Ok(Some(found)) if found.is(&value)))
}

/// Tells whether an object has an attribute of its own with one of these names.
pub fn has_own(object: &Bound<'_, PyAny>, names: &[&Bound<'_, PyString>]) -> PyResult<bool> {
    let Ok(attributes) = object.getattr(intern!(object.py(), "__dict__")) else {
        return Ok(false);
    };
    for name in names {
        if attributes.contains(name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn class_unchanged(py: Python<'_>, entry: &Watched) -> bool {
    let proxy = entry.proxy.bind(py);
    for (name, expected) in &entry.present {
        let Ok(current) = proxy.get_item(name.bind(py)) else {
            return false;
        };
        if !current.is(expected.bind(py)) {
            return false;
        }
    }
    let Ok(len) = proxy.len() else {
        return false;
    };
    if len == entry.len {
        return true;
    }
    for name in &entry.absent {
        if !matches!(proxy.contains(name.bind(py)), Ok(false)) {
            return false;
        }
    }
    true
}

fn get_type(module: &Bound<'_, PyModule>, name: &str) -> PyResult<Py<PyType>> {
    Ok(module.getattr(name)?.cast_into::<PyType>()?.unbind())
}
