//! Dynamic table view for all-or-nothing decoding and shared table helpers.

use std::collections::VecDeque;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

use crate::names::{Names, entry_size, exact_i64, instance_dict};
use crate::stop::{Found, Stop};

/// Planned mutations on a `HeaderTable` during one `Decoder.decode` call.
#[derive(Debug)]
pub struct DecodeTable<'py> {
    header_table: Bound<'py, PyAny>,
    deque: Bound<'py, PyAny>,
    orig_len: usize,
    old_len: usize,
    cleared: bool,
    added: VecDeque<(Bound<'py, PyBytes>, Bound<'py, PyBytes>)>,
    maxsize: i64,
    current_size: i64,
    resized: Option<bool>,
}

impl<'py> DecodeTable<'py> {
    /// Opens a read-only view of `header_table` after validating its types.
    pub fn open(names: &Names, header_table: &Bound<'py, PyAny>) -> Found<Self> {
        let (deque, maxsize, current_size) = read_table_fields(names, header_table)?;
        let orig_len = deque.len()?;
        Ok(Self {
            header_table: header_table.clone(),
            deque,
            orig_len,
            old_len: orig_len,
            cleared: false,
            added: VecDeque::new(),
            maxsize,
            current_size,
            resized: None,
        })
    }

    /// Returns the planned maximum table size.
    pub fn maxsize(&self) -> i64 {
        self.maxsize
    }

    /// Looks up a 1-based HPACK table index in the static or planned dynamic table.
    pub fn get_by_index(
        &self,
        names: &Names,
        index: u64,
    ) -> Found<(Bound<'py, PyBytes>, Bound<'py, PyBytes>)> {
        if index == 0 {
            return Err(Stop::NotMine);
        }
        let idx = usize::try_from(index - 1).map_err(|_| Stop::NotMine)?;
        if let Some((name, value)) = names.static_table.get(idx) {
            let py = self.header_table.py();
            return Ok((name.bind(py).clone(), value.bind(py).clone()));
        }
        let dyn_idx = idx - names.static_table.len();
        if let Some((name, value)) = self.added.get(dyn_idx) {
            return Ok((name.clone(), value.clone()));
        }
        let old_idx = dyn_idx - self.added.len();
        if old_idx >= self.old_len {
            return Err(Stop::NotMine);
        }
        let item = self.deque.get_item(old_idx)?;
        unpack_entry(&item)
    }

    /// Plans adding `(name, value)` to the dynamic table.
    pub fn add(&mut self, name: Bound<'py, PyBytes>, value: Bound<'py, PyBytes>) -> Found<()> {
        let size = entry_size(name.as_bytes().len(), value.as_bytes().len())?;
        if size > self.maxsize {
            self.clear();
        } else {
            self.added.push_front((name, value));
            self.current_size = self.current_size.checked_add(size).ok_or(Stop::NotMine)?;
            self.shrink()?;
        }
        Ok(())
    }

    /// Plans a dynamic table size update.
    pub fn resize(&mut self, new_size: i64) -> Found<()> {
        let old = self.maxsize;
        self.maxsize = new_size;
        self.resized = Some(new_size != old);
        if new_size <= 0 {
            self.clear();
        } else if old > new_size {
            self.shrink()?;
        }
        Ok(())
    }

    fn clear(&mut self) {
        self.cleared = true;
        self.old_len = 0;
        self.added.clear();
        self.current_size = 0;
    }

    fn shrink(&mut self) -> Found<()> {
        while self.current_size > self.maxsize {
            let (name, value) = if self.old_len > 0 {
                let item = self.deque.get_item(self.old_len - 1)?;
                let entry = unpack_entry(&item)?;
                self.old_len -= 1;
                entry
            } else {
                self.added.pop_back().ok_or(Stop::NotMine)?
            };
            let size = entry_size(name.as_bytes().len(), value.as_bytes().len())?;
            self.current_size = self.current_size.checked_sub(size).ok_or(Stop::NotMine)?;
        }
        Ok(())
    }

    /// Applies all planned changes to the Python `HeaderTable`.
    pub fn commit(self) -> PyResult<()> {
        let py = self.header_table.py();
        let mutated = self.cleared || self.old_len != self.orig_len || !self.added.is_empty();
        if self.cleared {
            if self.orig_len > 0 {
                self.deque.call_method0(pyo3::intern!(py, "clear"))?;
            }
        } else {
            let pops = self.orig_len - self.old_len;
            for _ in 0..pops {
                self.deque.call_method0(pyo3::intern!(py, "pop"))?;
            }
        }
        for (name, value) in self.added.into_iter().rev() {
            let pair = PyTuple::new(py, [name, value])?;
            self.deque
                .call_method1(pyo3::intern!(py, "appendleft"), (pair,))?;
        }
        if mutated {
            self.header_table
                .setattr(pyo3::intern!(py, "_current_size"), self.current_size)?;
        }
        if let Some(resized) = self.resized {
            self.header_table
                .setattr(pyo3::intern!(py, "_maxsize"), self.maxsize)?;
            self.header_table
                .setattr(pyo3::intern!(py, "resized"), resized)?;
        }
        Ok(())
    }
}

/// Validates a `HeaderTable` instance and returns `(deque, maxsize, current_size)`.
pub fn read_table_fields<'py>(
    names: &Names,
    header_table: &Bound<'py, PyAny>,
) -> Found<(Bound<'py, PyAny>, i64, i64)> {
    let py = header_table.py();
    if !header_table.get_type().is(&names.header_table) {
        return Err(Stop::NotMine);
    }
    let dict = instance_dict(header_table, 4)?;
    let maxsize = exact_i64(
        &dict
            .get_item(pyo3::intern!(py, "_maxsize"))?
            .ok_or(Stop::NotMine)?,
    )?;
    let current_size = exact_i64(
        &dict
            .get_item(pyo3::intern!(py, "_current_size"))?
            .ok_or(Stop::NotMine)?,
    )?;
    let _resized = dict
        .get_item(pyo3::intern!(py, "resized"))?
        .ok_or(Stop::NotMine)?;
    let deque = dict
        .get_item(pyo3::intern!(py, "dynamic_entries"))?
        .ok_or(Stop::NotMine)?;
    if !deque.get_type().is(&names.deque) {
        return Err(Stop::NotMine);
    }
    Ok((deque, maxsize, current_size))
}

/// Unpacks an exact 2-tuple of exact `bytes` from `dynamic_entries`.
pub fn unpack_entry<'py>(
    item: &Bound<'py, PyAny>,
) -> Found<(Bound<'py, PyBytes>, Bound<'py, PyBytes>)> {
    let pair = item.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    if pair.len() != 2 {
        return Err(Stop::NotMine);
    }
    let name = pair
        .get_item(0)?
        .cast_into_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?;
    let value = pair
        .get_item(1)?
        .cast_into_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?;
    Ok((name, value))
}
