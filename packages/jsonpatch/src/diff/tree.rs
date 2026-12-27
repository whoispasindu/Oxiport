//! Owned JSON tree with interned strings.

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString};

use crate::diff::ids::{self, SameId};
use crate::stop::{Found, Stop, Watch};
use crate::text;

/// Maximum container nesting depth handled in Rust.
const MAX_DEPTH: usize = 200;
/// Dicts larger than this keep a sorted index for key lookup.
const SMALL_DICT: usize = 8;

/// Arena index for a node in either document.
pub type NodeId = u32;
/// Interned string identifier shared across both documents.
pub type StrId = u32;
/// Ordered dict entries with fast lookup for larger dicts.
#[derive(Debug)]
pub struct DictData {
    pub entries: Vec<(StrId, NodeId)>,
    by_key: Option<Vec<(StrId, NodeId)>>,
}

impl DictData {
    fn new(entries: Vec<(StrId, NodeId)>) -> Self {
        let by_key = if entries.len() > SMALL_DICT {
            let mut sorted = entries.clone();
            sorted.sort_unstable_by_key(|&(key, _)| key);
            Some(sorted)
        } else {
            None
        };
        Self { entries, by_key }
    }

    /// Finds the node stored under `key`.
    pub fn get(&self, key: StrId) -> Option<NodeId> {
        if let Some(sorted) = &self.by_key {
            let idx = sorted.binary_search_by_key(&key, |&(k, _)| k).ok()?;
            sorted.get(idx).map(|&(_, value)| value)
        } else {
            self.entries
                .iter()
                .find_map(|&(k, value)| (k == key).then_some(value))
        }
    }
}

/// One node in the owned arena.
#[derive(Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(StrId),
    List(Vec<NodeId>),
    Dict(DictData),
}

/// Owned representation of both documents, safe to process without the GIL.
#[derive(Debug)]
pub struct Tree {
    strings: Vec<Arc<str>>,
    values: Vec<Value>,
    same_ids: Vec<SameId>,
}

impl Tree {
    /// Reads `src` and `dst` into an arena, returning the tree, root ids, and parallel Python objects.
    pub fn ingest(
        src: &Bound<'_, PyAny>,
        dst: &Bound<'_, PyAny>,
        watch: &mut Watch,
    ) -> Found<(Self, NodeId, NodeId, Vec<Py<PyAny>>)> {
        let mut builder = Ingest::default();
        let src_id = builder.read(src, 0, watch)?;
        let dst_id = builder.read(dst, 0, watch)?;
        let tree = Self {
            strings: builder.strings,
            values: builder.values,
            same_ids: Vec::new(),
        };
        Ok((tree, src_id, dst_id, builder.objects))
    }

    /// Finds out which values have the same JSON text.
    pub fn build_ids(&mut self, watch: &mut Watch) -> Found<()> {
        self.same_ids = ids::build(&self.values, watch)?;
        Ok(())
    }

    /// Returns the node value for `id`.
    pub fn value(&self, id: NodeId) -> Found<&Value> {
        self.values.get(id as usize).ok_or(Stop::NotMine)
    }

    /// Returns the interned string for `id`.
    pub fn string(&self, id: StrId) -> Found<&str> {
        self.strings
            .get(id as usize)
            .map(AsRef::as_ref)
            .ok_or(Stop::NotMine)
    }

    /// Returns the `same` id (`json.dumps(..., sort_keys=True)`) of `id`.
    pub fn same_id(&self, id: NodeId) -> Found<SameId> {
        self.same_ids.get(id as usize).copied().ok_or(Stop::NotMine)
    }
}

#[derive(Default)]
struct Ingest {
    strings: Vec<Arc<str>>,
    string_ids: HashMap<Arc<str>, StrId>,
    values: Vec<Value>,
    objects: Vec<Py<PyAny>>,
    /// The containers read so far, by address, and how deep they were. Several others can have the same one.
    containers: HashMap<usize, (NodeId, usize)>,
}

impl Ingest {
    fn known(&self, address: usize, depth: usize) -> Option<NodeId> {
        let &(node, deepest) = self.containers.get(&address)?;
        (depth <= deepest).then_some(node)
    }

    fn intern_str(&mut self, text: &Bound<'_, PyString>) -> Found<StrId> {
        let cow = text::read(text)?;
        if let Some(&id) = self.string_ids.get(cow.as_ref()) {
            return Ok(id);
        }
        let id = u32::try_from(self.strings.len()).map_err(|_| Stop::NotMine)?;
        let owned: Arc<str> = cow.into();
        self.strings.push(Arc::clone(&owned));
        self.string_ids.insert(owned, id);
        Ok(id)
    }

    fn push(&mut self, value: Value, obj: &Bound<'_, PyAny>) -> Found<NodeId> {
        let id = u32::try_from(self.values.len()).map_err(|_| Stop::NotMine)?;
        self.values.push(value);
        self.objects.push(obj.clone().unbind());
        Ok(id)
    }

    fn read_list(
        &mut self,
        list: &Bound<'_, PyList>,
        depth: usize,
        watch: &mut Watch,
    ) -> Found<Value> {
        let mut items = Vec::with_capacity(list.len());
        for item in list.iter() {
            items.push(self.read(&item, depth + 1, watch)?);
        }
        Ok(Value::List(items))
    }

    fn read_dict(
        &mut self,
        dict: &Bound<'_, PyDict>,
        depth: usize,
        watch: &mut Watch,
    ) -> Found<Value> {
        let mut entries = Vec::with_capacity(dict.len());
        for (key, value) in dict.iter() {
            let key_str = key.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
            let key_id = self.intern_str(key_str)?;
            let value_id = self.read(&value, depth + 1, watch)?;
            entries.push((key_id, value_id));
        }
        Ok(Value::Dict(DictData::new(entries)))
    }

    fn read(&mut self, obj: &Bound<'_, PyAny>, depth: usize, watch: &mut Watch) -> Found<NodeId> {
        watch.step()?;
        if depth > MAX_DEPTH {
            return Err(Stop::NotMine);
        }
        let value = if obj.is_none() {
            Value::Null
        } else if let Ok(v) = obj.cast_exact::<PyBool>() {
            Value::Bool(v.is_true())
        } else if let Ok(v) = obj.cast_exact::<PyInt>() {
            Value::Int(v.extract::<i64>().map_err(|_| Stop::NotMine)?)
        } else if let Ok(v) = obj.cast_exact::<PyFloat>() {
            let f = v.value();
            if f.is_nan() {
                return Err(Stop::NotMine);
            }
            Value::Float(f)
        } else if let Ok(v) = obj.cast_exact::<PyString>() {
            Value::Str(self.intern_str(v)?)
        } else {
            return self.read_container(obj, depth, watch);
        };
        self.push(value, obj)
    }

    fn read_container(
        &mut self,
        obj: &Bound<'_, PyAny>,
        depth: usize,
        watch: &mut Watch,
    ) -> Found<NodeId> {
        let address = obj.as_ptr() as usize;
        if let Some(node) = self.known(address, depth) {
            return Ok(node);
        }
        let value = if let Ok(v) = obj.cast_exact::<PyList>() {
            self.read_list(v, depth, watch)?
        } else if let Ok(v) = obj.cast_exact::<PyDict>() {
            self.read_dict(v, depth, watch)?
        } else {
            return Err(Stop::NotMine);
        };
        let node = self.push(value, obj)?;
        self.containers.insert(address, (node, depth));
        Ok(node)
    }
}
