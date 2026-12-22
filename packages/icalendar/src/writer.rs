//! Iterative serialization of Component trees to iCalendar bytes.

use std::collections::hash_map::{Entry, HashMap};

use pyo3::exceptions::{PyAttributeError, PyKeyError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString, PyTuple, PyType};

use crate::output::{self, UtcZones};
use crate::state::{State, has_own};
use crate::{params, text};

const MAX_DEPTH: usize = 10_000;

enum Frame<'py> {
    Open(Bound<'py, PyAny>, usize),
    Close(String),
}

enum LineEntry<'py> {
    Begin(String),
    Property(Bound<'py, PyAny>, String, Bound<'py, PyAny>),
    End(String),
}

enum OrderKey {
    Unordered,
    Cached(usize),
}

struct CachedOrder<'py> {
    _tuple: Bound<'py, PyTuple>,
    ranks: HashMap<String, usize>,
}

struct PropItem<'py> {
    rank: usize,
    key: Bound<'py, PyAny>,
    name: String,
    value: Bound<'py, PyAny>,
}

struct Writer<'py> {
    state: &'static State,
    root: Bound<'py, PyAny>,
    sorted: bool,
    zones: UtcZones<'py>,
    checked_types: HashMap<usize, Bound<'py, PyType>>,
    orders: HashMap<usize, CachedOrder<'py>>,
    line: String,
    out: String,
}

/// The iCalendar text of a component, or None to decline.
pub fn write(component: &Bound<'_, PyAny>, sorted: bool) -> PyResult<Option<Py<PyBytes>>> {
    let py = component.py();
    let Some(state) = crate::state::get(py) else {
        return Ok(None);
    };
    if !can_write_root(state, component)? {
        return Ok(None);
    }
    let mut writer = Writer {
        state,
        root: component.clone(),
        sorted,
        zones: UtcZones::new(),
        checked_types: HashMap::new(),
        orders: HashMap::new(),
        line: String::with_capacity(128),
        out: String::with_capacity(1024),
    };
    let Some(entries) = writer.collect(component.clone())? else {
        return Ok(None);
    };
    if !writer.write_entries(entries)? {
        return Ok(None);
    }
    Ok(Some(PyBytes::new(py, writer.out.as_bytes()).unbind()))
}

impl<'py> Writer<'py> {
    fn collect(&mut self, root: Bound<'py, PyAny>) -> PyResult<Option<Vec<LineEntry<'py>>>> {
        let mut entries = Vec::new();
        let mut stack = vec![Frame::Open(root, 0)];
        while let Some(frame) = stack.pop() {
            match frame {
                Frame::Close(name) => entries.push(LineEntry::End(name)),
                Frame::Open(comp, depth) => {
                    if !self.collect_component(&comp, depth, &mut stack, &mut entries)? {
                        return Ok(None);
                    }
                }
            }
        }
        Ok(Some(entries))
    }

    fn collect_component(
        &mut self,
        comp: &Bound<'py, PyAny>,
        depth: usize,
        stack: &mut Vec<Frame<'py>>,
        entries: &mut Vec<LineEntry<'py>>,
    ) -> PyResult<bool> {
        if depth > MAX_DEPTH {
            return Ok(false);
        }
        comp.py().check_signals()?;
        if !comp.is_instance_of::<PyDict>() || !self.check_comp_type(&comp.get_type())? {
            return Ok(false);
        }
        let py = comp.py();
        if has_own(comp, &[intern!(py, "sorted_keys"), intern!(py, "keys")])? {
            return Ok(false);
        }
        let Some(name) = read_comp_name(comp)? else {
            return Ok(false);
        };
        let Some(subs) = read_subcomponents(comp)? else {
            return Ok(false);
        };
        entries.push(LineEntry::Begin(name.clone()));
        if !self.collect_properties(comp, entries)? {
            return Ok(false);
        }
        stack.push(Frame::Close(name));
        for idx in (0..subs.len()).rev() {
            stack.push(Frame::Open(subs.get_item(idx)?, depth + 1));
        }
        Ok(true)
    }

    fn check_comp_type(&mut self, cls: &Bound<'py, PyType>) -> PyResult<bool> {
        let key = cls.as_ptr() as usize;
        match self.checked_types.entry(key) {
            Entry::Occupied(_) => Ok(true),
            Entry::Vacant(slot) => {
                let py = cls.py();
                let m = &self.state.methods;
                let ok = same_method(cls, intern!(py, "sorted_keys"), &m.sorted_keys)?
                    && same_method(cls, intern!(py, "keys"), &m.keys)?
                    && same_method(cls, intern!(py, "__getitem__"), &m.get)?;
                if ok {
                    slot.insert(cls.clone());
                }
                Ok(ok)
            }
        }
    }

    fn load_order(&mut self, comp: &Bound<'py, PyAny>) -> PyResult<Option<OrderKey>> {
        let py = comp.py();
        let order = match comp.getattr(intern!(py, "canonical_order")) {
            Ok(val) => val,
            Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(None),
            Err(err) => return Err(err),
        };
        if order.is_none() {
            return Ok(Some(OrderKey::Unordered));
        }
        let Ok(tuple) = order.cast_into_exact::<PyTuple>() else {
            return Ok(None);
        };
        let key = tuple.as_ptr() as usize;
        if let Entry::Vacant(slot) = self.orders.entry(key) {
            let Some(ranks) = build_order_map(&tuple) else {
                return Ok(None);
            };
            slot.insert(CachedOrder {
                _tuple: tuple,
                ranks,
            });
        }
        Ok(Some(OrderKey::Cached(key)))
    }

    fn collect_properties(
        &mut self,
        comp: &Bound<'py, PyAny>,
        entries: &mut Vec<LineEntry<'py>>,
    ) -> PyResult<bool> {
        let dict = comp.cast::<PyDict>()?;
        if self.sorted {
            self.collect_sorted_props(comp, dict, entries)
        } else {
            collect_unsorted_props(comp, dict, entries)
        }
    }

    fn collect_sorted_props(
        &mut self,
        comp: &Bound<'py, PyAny>,
        dict: &Bound<'py, PyDict>,
        entries: &mut Vec<LineEntry<'py>>,
    ) -> PyResult<bool> {
        let Some(order_key) = self.load_order(comp)? else {
            return Ok(false);
        };
        let ranks = match order_key {
            OrderKey::Unordered => None,
            OrderKey::Cached(key) => self.orders.get(&key).map(|cached| &cached.ranks),
        };
        let mut items = Vec::with_capacity(dict.len());
        for (key, value) in dict.iter() {
            let Some(name) = extract_ascii_name(&key, false) else {
                return Ok(false);
            };
            let rank = ranks
                .and_then(|map| map.get(&name).copied())
                .unwrap_or(usize::MAX);
            items.push(PropItem {
                rank,
                key,
                name,
                value,
            });
        }
        items.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.name.cmp(&b.name)));
        for item in items {
            push_property_entries(item.key, item.name, item.value, entries)?;
        }
        Ok(true)
    }

    fn write_entries(&mut self, entries: Vec<LineEntry<'py>>) -> PyResult<bool> {
        for entry in entries {
            match entry {
                LineEntry::Begin(name) => self.write_marker("BEGIN:", &name),
                LineEntry::End(name) => self.write_marker("END:", &name),
                LineEntry::Property(key, name, value) => {
                    if !self.write_property_line(&key, &name, &value)? {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }

    fn write_property_line(
        &mut self,
        py_key: &Bound<'py, PyAny>,
        name: &str,
        value: &Bound<'py, PyAny>,
    ) -> PyResult<bool> {
        let py = value.py();
        self.line.clear();
        self.line.push_str(name);
        let ok = match value.getattr(intern!(py, "params")) {
            Ok(p) => params::write(self.state, &p, self.sorted, &mut self.line)?,
            Err(err) if err.is_instance_of::<PyAttributeError>(py) => false,
            Err(err) => return Err(err),
        };
        let ok = if ok {
            self.line.push(':');
            let start = self.line.len();
            output::write(self.state, value, &mut self.zones, &mut self.line)?
                && !starts_with_mark(&self.line, start)
        } else {
            false
        };
        if ok && !self.line.contains('\n') {
            text::fold_into(&self.line, &mut self.out);
            self.out.push_str("\r\n");
            return Ok(true);
        }
        self.write_fallback_line(py_key, value)
    }

    fn write_fallback_line(
        &mut self,
        py_key: &Bound<'py, PyAny>,
        value: &Bound<'py, PyAny>,
    ) -> PyResult<bool> {
        let py = value.py();
        let kwargs = PyDict::new(py);
        kwargs.set_item(intern!(py, "sorted"), self.sorted)?;
        let cl = self
            .state
            .methods
            .content_line
            .bind(py)
            .call((&self.root, py_key, value), Some(&kwargs))?;
        let raw = cl.call_method0(intern!(py, "to_ical"))?;
        let Ok(bytes) = raw.cast::<PyBytes>() else {
            return Ok(false);
        };
        let slice = bytes.as_bytes();
        if slice.is_empty() {
            return Ok(true);
        }
        let Ok(text) = std::str::from_utf8(slice) else {
            return Ok(false);
        };
        self.out.push_str(text);
        self.out.push_str("\r\n");
        Ok(true)
    }

    fn write_marker(&mut self, prefix: &str, name: &str) {
        self.line.clear();
        self.line.push_str(prefix);
        self.line.push_str(name);
        text::fold_into(&self.line, &mut self.out);
        self.out.push_str("\r\n");
    }
}

fn collect_unsorted_props<'py>(
    comp: &Bound<'py, PyAny>,
    dict: &Bound<'py, PyDict>,
    entries: &mut Vec<LineEntry<'py>>,
) -> PyResult<bool> {
    for key in comp.try_iter()? {
        let key = key?;
        let Some(name) = extract_ascii_name(&key, false) else {
            return Ok(false);
        };
        let Some(value) = dict.get_item(&key)? else {
            return Ok(false);
        };
        push_property_entries(key, name, value, entries)?;
    }
    Ok(true)
}

fn push_property_entries<'py>(
    key: Bound<'py, PyAny>,
    name: String,
    value: Bound<'py, PyAny>,
    entries: &mut Vec<LineEntry<'py>>,
) -> PyResult<()> {
    if let Ok(list) = value.cast_exact::<PyList>() {
        for item in list.iter() {
            entries.push(LineEntry::Property(key.clone(), name.clone(), item));
        }
    } else if value.is_instance_of::<PyList>() {
        for item in value.try_iter()? {
            entries.push(LineEntry::Property(key.clone(), name.clone(), item?));
        }
    } else {
        entries.push(LineEntry::Property(key, name, value));
    }
    Ok(())
}

fn starts_with_mark(line: &str, start: usize) -> bool {
    line.get(start..)
        .is_some_and(|value| value.starts_with('\u{feff}'))
}

fn can_write_root(state: &State, component: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = component.py();
    let cls = component.get_type();
    let m = &state.methods;
    if !same_method(&cls, intern!(py, "content_line"), &m.content_line)?
        || !same_method(&cls, intern!(py, "content_lines"), &m.content_lines)?
        || !same_method(&cls, intern!(py, "property_items"), &m.property_items)?
        || has_own(
            component,
            &[
                intern!(py, "content_line"),
                intern!(py, "content_lines"),
                intern!(py, "property_items"),
            ],
        )?
    {
        return Ok(false);
    }
    let factory = match component.getattr(intern!(py, "types_factory")) {
        Ok(val) => val,
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(false),
        Err(err) => return Err(err),
    };
    if !factory.is(state.types_factory.bind(py)) {
        return Ok(false);
    }
    match factory.get_item(intern!(py, "text")) {
        Ok(text_cls) => Ok(text_cls.is(state.types.text.bind(py).as_any())),
        Err(err) if err.is_instance_of::<PyKeyError>(py) => Ok(false),
        Err(err) => Err(err),
    }
}

fn same_method(
    cls: &Bound<'_, PyType>,
    name: &Bound<'_, PyString>,
    expected: &Py<PyAny>,
) -> PyResult<bool> {
    let py = cls.py();
    match cls.getattr(name) {
        Ok(attr) => Ok(attr.is(expected.bind(py))),
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => Ok(false),
        Err(err) => Err(err),
    }
}

fn build_order_map(tuple: &Bound<'_, PyTuple>) -> Option<HashMap<String, usize>> {
    let mut ranks = HashMap::with_capacity(tuple.len());
    for (idx, item) in tuple.iter().enumerate() {
        let Ok(py_str) = item.cast_exact::<PyString>() else {
            return None;
        };
        let Ok(text) = py_str.to_cow() else {
            return None;
        };
        ranks.insert(text.into_owned(), idx);
    }
    Some(ranks)
}

fn read_comp_name(comp: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
    let py = comp.py();
    let val = match comp.getattr(intern!(py, "name")) {
        Ok(v) => v,
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(None),
        Err(err) => return Err(err),
    };
    Ok(extract_ascii_name(&val, true))
}

fn extract_ascii_name(val: &Bound<'_, PyAny>, allow_lower: bool) -> Option<String> {
    let Ok(py_str) = val.cast::<PyString>() else {
        return None;
    };
    let Ok(text) = py_str.to_cow() else {
        return None;
    };
    let ok = !text.is_empty() && text.bytes().all(|b| is_name_byte(b, allow_lower));
    ok.then(|| text.into_owned())
}

fn is_name_byte(b: u8, allow_lower: bool) -> bool {
    b.is_ascii_uppercase()
        || b.is_ascii_digit()
        || b == b'-'
        || (allow_lower && b.is_ascii_lowercase())
}

fn read_subcomponents<'py>(comp: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyList>>> {
    let py = comp.py();
    let subs = match comp.getattr(intern!(py, "subcomponents")) {
        Ok(v) => v,
        Err(err) if err.is_instance_of::<PyAttributeError>(py) => return Ok(None),
        Err(err) => return Err(err),
    };
    Ok(subs.cast_into_exact::<PyList>().ok())
}
