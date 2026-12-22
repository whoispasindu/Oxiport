//! Fast content-line parser loop for `ComponentIcalParser`.

use std::borrow::Cow;
use std::collections::HashMap;

use pyo3::exceptions::PyAttributeError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyType};

use crate::line::{self, Line, ParamValue};
use crate::params;
use crate::state::{self, State, has_own};
use crate::text;
use crate::values::{self, Kind, Zones};

#[derive(Clone, Copy)]
struct TypeFlags {
    fast_props: bool,
    fast_sub: bool,
}

#[derive(Clone, Copy)]
enum PropTarget {
    Kind(Kind),
    Category,
    Decline,
}

struct Current<'py> {
    component: Bound<'py, PyAny>,
    flags: TypeFlags,
}

struct Reader<'py> {
    state: &'static State,
    comp_factory: Bound<'py, PyAny>,
    types_factory: Bound<'py, PyAny>,
    stack: Bound<'py, PyList>,
    components: Bound<'py, PyList>,
    zones: Zones<'py>,
    current: Option<Current<'py>>,
    comp_classes: HashMap<String, Bound<'py, PyAny>>,
    type_flags: HashMap<usize, (Bound<'py, PyType>, TypeFlags)>,
    default_targets: HashMap<String, PropTarget>,
    typed_targets: HashMap<(String, String), PropTarget>,
    names: HashMap<String, Bound<'py, PyString>>,
}

/// Parses all remaining content lines of a `ComponentIcalParser`.
pub fn read(parser: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = parser.py();
    let iter = parser.getattr(intern!(py, "_content_lines_iterator"))?;
    let Some(state) = state::get(py) else {
        return fallback(parser, &iter);
    };
    let types_factory = parser.getattr(intern!(py, "_types_factory"))?;
    if !types_factory.is(state.types_factory.bind(py)) {
        return fallback(parser, &iter);
    }
    let stack_obj = parser.getattr(intern!(py, "_stack"))?;
    let Ok(stack) = stack_obj.cast_into_exact::<PyList>() else {
        return fallback(parser, &iter);
    };
    let comps_obj = parser.getattr(intern!(py, "_components"))?;
    let Ok(components) = comps_obj.cast_into_exact::<PyList>() else {
        return fallback(parser, &iter);
    };
    let comp_factory = parser.getattr(intern!(py, "_component_factory"))?;
    let mut reader = Reader::new(py, state, comp_factory, types_factory, stack, components)?;
    reader.run(parser, &iter)
}

fn fallback(parser: &Bound<'_, PyAny>, iter: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = parser.py();
    let method = intern!(py, "parse_content_line");
    for item in iter.try_iter()? {
        let line = item?;
        if !line.is_truthy()? {
            continue;
        }
        parser.call_method1(method, (line,))?;
    }
    Ok(())
}

impl<'py> Reader<'py> {
    fn new(
        py: Python<'py>,
        state: &'static State,
        comp_factory: Bound<'py, PyAny>,
        types_factory: Bound<'py, PyAny>,
        stack: Bound<'py, PyList>,
        components: Bound<'py, PyList>,
    ) -> PyResult<Self> {
        Ok(Self {
            state,
            comp_factory,
            types_factory,
            stack,
            components,
            zones: Zones::new(py, state)?,
            current: None,
            comp_classes: HashMap::new(),
            type_flags: HashMap::new(),
            default_targets: HashMap::new(),
            typed_targets: HashMap::new(),
            names: HashMap::new(),
        })
    }

    fn run(&mut self, parser: &Bound<'py, PyAny>, iter: &Bound<'py, PyAny>) -> PyResult<()> {
        let py = parser.py();
        let method = intern!(py, "parse_content_line");
        for item in iter.try_iter()? {
            let line = item?;
            if !line.is_truthy()? {
                continue;
            }
            if !self.handle_line(py, &line)? {
                self.current = None;
                parser.call_method1(method, (line,))?;
                self.zones.clear();
            }
        }
        Ok(())
    }

    fn handle_line(&mut self, py: Python<'py>, line: &Bound<'py, PyAny>) -> PyResult<bool> {
        if !line
            .get_type()
            .is(self.state.types.content_line.bind(py).as_any())
        {
            return Ok(false);
        }
        if line.getattr(intern!(py, "strict"))?.is_truthy()? {
            return Ok(false);
        }
        let Ok(py_str) = line.cast::<PyString>() else {
            return Ok(false);
        };
        let Ok(text) = py_str.to_cow() else {
            return Ok(false);
        };
        let Some(parsed) = line::parse(&text) else {
            return Ok(false);
        };
        if parsed.name.eq_ignore_ascii_case("BEGIN") {
            return self.handle_begin(py, parsed.value);
        }
        if parsed.name.eq_ignore_ascii_case("END") {
            return self.handle_end(py, parsed.value);
        }
        self.handle_property(py, &parsed)
    }

    fn handle_begin(&mut self, py: Python<'py>, raw_value: &str) -> PyResult<bool> {
        py.check_signals()?;
        let unescaped = text::unescape(raw_value);
        if !unescaped.is_ascii() {
            return Ok(false);
        }
        let cname = upper_name(&unescaped);
        let class = match self.comp_classes.get(cname.as_ref()) {
            Some(cls) => cls.clone(),
            None => {
                let cls = self
                    .comp_factory
                    .call_method1(intern!(py, "get_component_class"), (cname.as_ref(),))?;
                self.comp_classes
                    .insert(cname.as_ref().to_owned(), cls.clone());
                cls
            }
        };
        let component = class.call0()?;
        let has_name = match component.getattr(intern!(py, "name")) {
            Ok(val) => val.is_truthy()?,
            Err(err) if err.is_instance_of::<PyAttributeError>(py) => false,
            Err(err) => return Err(err),
        };
        if !has_name {
            component.setattr(intern!(py, "name"), cname.as_ref())?;
        }
        self.stack.append(&component)?;
        let flags = self.flags_for(&component)?;
        self.current = Some(Current { component, flags });
        Ok(true)
    }

    fn handle_end(&mut self, py: Python<'py>, raw_value: &str) -> PyResult<bool> {
        if self.stack.is_empty() {
            return Ok(false);
        }
        if text::unescape(raw_value).eq_ignore_ascii_case("VTIMEZONE") {
            return Ok(false);
        }
        let component = self.stack.call_method0(intern!(py, "pop"))?;
        if self.stack.is_empty() {
            self.current = None;
            self.components.append(&component)?;
            return Ok(true);
        }
        let parent = self.load_top()?;
        let subs = if parent.flags.fast_sub {
            let attr = parent.component.getattr(intern!(py, "subcomponents"))?;
            attr.cast_into_exact::<PyList>().ok()
        } else {
            None
        };
        if let Some(subs) = subs {
            subs.append(&component)?;
            self.current = Some(parent);
        } else {
            self.current = None;
            parent
                .component
                .call_method1(intern!(py, "add_component"), (&component,))?;
        }
        Ok(true)
    }

    fn handle_property(&mut self, py: Python<'py>, parsed: &Line<'_>) -> PyResult<bool> {
        let uname = upper_name(parsed.name);
        if uname.as_ref() == "FREEBUSY" {
            return Ok(false);
        }
        let Some(component) = self.current_fast_component()? else {
            return Ok(false);
        };
        let Some(value_param) = extract_value_param(&parsed.params) else {
            return Ok(false);
        };
        let target = self.resolve_target(py, &uname, value_param.as_deref())?;
        let Some(value) = self.build_value(py, &uname, target, parsed)? else {
            return Ok(false);
        };
        let params = params::build(py, self.state, &parsed.params)?;
        value.setattr(intern!(py, "params"), params)?;
        let key = self.name_str(py, &uname);
        add_property(py, self.state, &component, &key, value)?;
        Ok(true)
    }

    fn build_value(
        &mut self,
        py: Python<'py>,
        uname: &str,
        target: PropTarget,
        parsed: &Line<'_>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        if uname == "CATEGORIES" {
            if !matches!(target, PropTarget::Category) {
                return Ok(None);
            }
            return values::categories(py, self.state, parsed.value).map(Some);
        }
        let PropTarget::Kind(kind) = target else {
            return Ok(None);
        };
        let Some(tzid) = extract_tzid(uname, &parsed.params) else {
            return Ok(None);
        };
        values::build(py, self.state, kind, parsed.value, tzid, &mut self.zones)
    }

    fn current_fast_component(&mut self) -> PyResult<Option<Bound<'py, PyAny>>> {
        if self.current.is_none() {
            if self.stack.is_empty() {
                return Ok(None);
            }
            self.current = Some(self.load_top()?);
        }
        match &self.current {
            Some(cur) if cur.flags.fast_props => Ok(Some(cur.component.clone())),
            _ => Ok(None),
        }
    }

    fn load_top(&mut self) -> PyResult<Current<'py>> {
        let last = self.stack.len().saturating_sub(1);
        let component = self.stack.get_item(last)?;
        let flags = self.flags_for(&component)?;
        Ok(Current { component, flags })
    }

    fn flags_for(&mut self, component: &Bound<'py, PyAny>) -> PyResult<TypeFlags> {
        let py = component.py();
        if has_own(
            component,
            &[intern!(py, "add"), intern!(py, "add_component")],
        )? {
            return Ok(TypeFlags {
                fast_props: false,
                fast_sub: false,
            });
        }
        let ty = component.get_type();
        let key = ty.as_ptr().addr();
        if let Some((_, flags)) = self.type_flags.get(&key) {
            return Ok(*flags);
        }
        let flags = check_type(py, self.state, &ty);
        self.type_flags.insert(key, (ty, flags));
        Ok(flags)
    }

    fn resolve_target(
        &mut self,
        py: Python<'py>,
        name: &str,
        value_param: Option<&str>,
    ) -> PyResult<PropTarget> {
        if let Some(vp) = value_param {
            let key = (name.to_owned(), vp.to_owned());
            if let Some(&target) = self.typed_targets.get(&key) {
                return Ok(target);
            }
            let cls = self
                .types_factory
                .call_method1(intern!(py, "for_property"), (name, vp))?;
            let target = classify_class(py, self.state, &cls);
            self.typed_targets.insert(key, target);
            return Ok(target);
        }
        if let Some(&target) = self.default_targets.get(name) {
            return Ok(target);
        }
        let cls = self
            .types_factory
            .call_method1(intern!(py, "for_property"), (name, py.None()))?;
        let target = classify_class(py, self.state, &cls);
        self.default_targets.insert(name.to_owned(), target);
        Ok(target)
    }

    fn name_str(&mut self, py: Python<'py>, name: &str) -> Bound<'py, PyString> {
        if let Some(cached) = self.names.get(name) {
            return cached.clone();
        }
        let created = PyString::new(py, name);
        self.names.insert(name.to_owned(), created.clone());
        created
    }
}

fn check_type(py: Python<'_>, state: &State, ty: &Bound<'_, PyType>) -> TypeFlags {
    let m = &state.methods;
    let same = |attr: &Bound<'_, PyString>, expected: &Py<PyAny>| {
        ty.getattr(attr)
            .is_ok_and(|actual| actual.is(expected.bind(py)))
    };
    let is_component = ty
        .is_subclass(state.types.component.bind(py).as_any())
        .unwrap_or(false);
    let fast_props = is_component
        && same(intern!(py, "add"), &m.add)
        && same(intern!(py, "__setitem__"), &m.set)
        && same(intern!(py, "__contains__"), &m.contains)
        && same(intern!(py, "__getitem__"), &m.get);
    let fast_sub = same(intern!(py, "add_component"), &m.add_component);
    TypeFlags {
        fast_props,
        fast_sub,
    }
}

fn classify_class(py: Python<'_>, state: &State, cls: &Bound<'_, PyAny>) -> PropTarget {
    if cls.is(state.types.category.bind(py).as_any()) {
        PropTarget::Category
    } else if let Some(kind) = values::kind_of(state, cls) {
        PropTarget::Kind(kind)
    } else {
        PropTarget::Decline
    }
}

fn upper_name(name: &str) -> Cow<'_, str> {
    if name.bytes().any(|b| b.is_ascii_lowercase()) {
        Cow::Owned(name.to_ascii_uppercase())
    } else {
        Cow::Borrowed(name)
    }
}

fn extract_value_param(params: &[(&str, ParamValue<'_>)]) -> Option<Option<String>> {
    let mut found: Option<&ParamValue<'_>> = None;
    for (key, val) in params {
        if key.eq_ignore_ascii_case("VALUE") {
            found = Some(val);
        }
    }
    match found {
        None => Some(None),
        Some(ParamValue::Many(_)) => None,
        Some(ParamValue::One(v)) if !v.is_ascii() => None,
        Some(ParamValue::One("")) => Some(None),
        Some(ParamValue::One(v)) => Some(Some(v.to_ascii_uppercase())),
    }
}

fn extract_tzid<'a>(name: &str, params: &[(&str, ParamValue<'a>)]) -> Option<Option<&'a str>> {
    if !matches!(
        name,
        "DTSTART" | "DTEND" | "RECURRENCE-ID" | "DUE" | "RDATE" | "EXDATE"
    ) {
        return Some(None);
    }
    let mut found: Option<&ParamValue<'a>> = None;
    for (key, val) in params {
        if key.eq_ignore_ascii_case("TZID") {
            found = Some(val);
        }
    }
    match found {
        None => Some(None),
        Some(ParamValue::Many(_)) => None,
        Some(ParamValue::One("")) => Some(None),
        Some(ParamValue::One(v)) => Some(Some(*v)),
    }
}

fn add_property<'py>(
    py: Python<'py>,
    state: &State,
    component: &Bound<'py, PyAny>,
    key: &Bound<'py, PyString>,
    value: Bound<'py, PyAny>,
) -> PyResult<()> {
    let dict = component.cast::<PyDict>()?;
    let Some(old) = dict.get_item(key)? else {
        return state.set(component, key.as_any(), &value);
    };
    if let Ok(list) = old.cast_exact::<PyList>() {
        list.append(value)?;
    } else if old.is_instance_of::<PyList>() {
        old.call_method1(intern!(py, "append"), (value,))?;
    } else {
        let pair = PyList::new(py, [old, value])?;
        state.set(component, key.as_any(), pair.as_any())?;
    }
    Ok(())
}
