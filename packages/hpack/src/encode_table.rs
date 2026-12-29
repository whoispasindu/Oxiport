//! Live dynamic table mirror updated header-by-header during encoding.

use std::collections::VecDeque;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyIterator, PyTuple};

use crate::names::{Names, entry_size, exact_usize};
use crate::stop::{Found, Stop};
use crate::table::{read_table_fields, unpack_entry};

/// Result of searching the static and dynamic tables for a header.
#[derive(Debug)]
pub enum Match<'py> {
    None,
    Indexed(usize),
    Name(usize, Bound<'py, PyBytes>),
}

/// Live mirror of a `HeaderTable` updated after each encoded header.
#[derive(Debug)]
pub struct EncodeTable<'py> {
    header_table: Bound<'py, PyAny>,
    deque: Bound<'py, PyAny>,
    entries: VecDeque<(Bound<'py, PyBytes>, Bound<'py, PyBytes>)>,
    first_entry: Option<Bound<'py, PyAny>>,
    maxsize: i64,
    current_size: i64,
}

impl<'py> EncodeTable<'py> {
    /// Reads the current `HeaderTable` entries into a Rust mirror.
    pub fn open(names: &Names, header_table: &Bound<'py, PyAny>) -> Found<Self> {
        let (deque, maxsize, current_size) = read_table_fields(names, header_table)?;
        let mut table = Self {
            header_table: header_table.clone(),
            deque,
            entries: VecDeque::new(),
            first_entry: None,
            maxsize,
            current_size,
        };
        table.reload()?;
        Ok(table)
    }

    /// Re-checks the Python table and reloads if external code changed it.
    pub fn sync(&mut self, names: &Names, header_table: &Bound<'py, PyAny>) -> Found<()> {
        let (deque, maxsize, current_size) = read_table_fields(names, header_table)?;
        let same_shape = header_table.is(&self.header_table)
            && deque.is(&self.deque)
            && maxsize == self.maxsize
            && current_size == self.current_size
            && deque.len()? == self.entries.len();
        if same_shape {
            match &self.first_entry {
                None => return Ok(()),
                Some(first) if deque.get_item(0)?.is(first) => return Ok(()),
                Some(_) => {}
            }
        }
        self.header_table = header_table.clone();
        self.deque = deque;
        self.maxsize = maxsize;
        self.current_size = current_size;
        self.reload()
    }

    fn reload(&mut self) -> Found<()> {
        self.entries.clear();
        self.first_entry = None;
        for item in PyIterator::from_object(&self.deque)? {
            let item = item?;
            if self.first_entry.is_none() {
                self.first_entry = Some(item.clone());
            }
            self.entries.push_back(unpack_entry(&item)?);
        }
        Ok(())
    }

    /// Searches the live static mapping and dynamic entries as `HeaderTable.search` does.
    pub fn search(
        &self,
        names: &Names,
        name: &Bound<'py, PyBytes>,
        value: &Bound<'py, PyBytes>,
    ) -> Found<Match<'py>> {
        let py = self.header_table.py();
        let mut partial: Option<(usize, Bound<'py, PyBytes>)> = None;
        if let Some(hit) = names.static_mapping.bind(py).get_item(name)? {
            let pair = hit.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
            if pair.len() != 2 {
                return Err(Stop::NotMine);
            }
            let min_idx = exact_usize(&pair.get_item(0)?)?;
            let values = pair
                .get_item(1)?
                .cast_into_exact::<PyDict>()
                .map_err(|_| Stop::NotMine)?;
            if let Some(idx) = values.get_item(value)? {
                return Ok(Match::Indexed(exact_usize(&idx)?));
            }
            partial = Some((min_idx, name.clone()));
        }
        let offset = names.static_table.len() + 1;
        let name_bytes = name.as_bytes();
        let value_bytes = value.as_bytes();
        for (i, (n, v)) in self.entries.iter().enumerate() {
            if n.as_bytes() == name_bytes {
                if v.as_bytes() == value_bytes {
                    return Ok(Match::Indexed(i + offset));
                }
                if partial.is_none() {
                    partial = Some((i + offset, n.clone()));
                }
            }
        }
        Ok(match partial {
            Some((idx, matched)) => Match::Name(idx, matched),
            None => Match::None,
        })
    }

    /// Adds `(name, value)` to both the Python deque and the Rust mirror.
    pub fn add(&mut self, name: Bound<'py, PyBytes>, value: Bound<'py, PyBytes>) -> Found<()> {
        let py = self.header_table.py();
        let size = entry_size(name.as_bytes().len(), value.as_bytes().len())?;
        if size > self.maxsize {
            if !self.entries.is_empty() {
                self.deque.call_method0(pyo3::intern!(py, "clear"))?;
            }
            self.entries.clear();
            self.first_entry = None;
            self.current_size = 0;
            self.header_table
                .setattr(pyo3::intern!(py, "_current_size"), 0i64)?;
            return Ok(());
        }
        let (pops, new_size) = self.plan_evictions(size)?;
        let pair = PyTuple::new(py, [name.clone(), value.clone()])?;
        self.deque
            .call_method1(pyo3::intern!(py, "appendleft"), (&pair,))?;
        self.entries.push_front((name, value));
        self.first_entry = Some(pair.into_any());
        for _ in 0..pops {
            self.deque.call_method0(pyo3::intern!(py, "pop"))?;
            self.entries.pop_back();
        }
        self.current_size = new_size;
        self.header_table
            .setattr(pyo3::intern!(py, "_current_size"), new_size)?;
        Ok(())
    }

    fn plan_evictions(&self, added_size: i64) -> Found<(usize, i64)> {
        let mut cur = self
            .current_size
            .checked_add(added_size)
            .ok_or(Stop::NotMine)?;
        let mut pops = 0usize;
        let mut idx = self.entries.len();
        while cur > self.maxsize {
            if idx == 0 {
                return Err(Stop::NotMine);
            }
            idx -= 1;
            let (name, value) = self.entries.get(idx).ok_or(Stop::NotMine)?;
            let evict = entry_size(name.as_bytes().len(), value.as_bytes().len())?;
            cur = cur.checked_sub(evict).ok_or(Stop::NotMine)?;
            pops += 1;
        }
        Ok((pops, cur))
    }
}
