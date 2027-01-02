//! Process PDF stream bytes while retaining the caller's Arcfour state list.
use crate::stop::{Found, Stop, Watch, finish};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyInt, PyList};

type Table = [u8; 256];

fn at(table: &Table, i: u8) -> Found<u8> {
    table.get(usize::from(i)).copied().ok_or(Stop::NotMine)
}

fn exchange(table: &mut Table, i: u8, j: u8) -> Found<()> {
    let a = at(table, i)?;
    let b = at(table, j)?;
    *table.get_mut(usize::from(i)).ok_or(Stop::NotMine)? = b;
    *table.get_mut(usize::from(j)).ok_or(Stop::NotMine)? = a;
    Ok(())
}

fn schedule(key: &[u8]) -> Found<Table> {
    if key.is_empty() {
        return Err(Stop::NotMine);
    }
    let mut table = std::array::from_fn(|n| n as u8);
    let mut j = 0u8;
    for (i, &c) in (0..=u8::MAX).zip(key.iter().cycle()) {
        j = j.wrapping_add(at(&table, i)?).wrapping_add(c);
        exchange(&mut table, i, j)?;
    }
    Ok(table)
}

#[pyfunction]
pub fn schedule_key<'py>(
    py: Python<'py>,
    key: &Bound<'py, PyBytes>,
) -> PyResult<Option<Bound<'py, PyList>>> {
    match finish(schedule(key.as_bytes()))? {
        Some(table) => Ok(Some(PyList::new(py, table)?)),
        None => Ok(None),
    }
}

struct State {
    table: Table,
    i: u8,
    j: u8,
}

impl State {
    fn process(&mut self, data: &[u8]) -> Found<Vec<u8>> {
        let mut watch = Watch::default();
        let mut output = Vec::with_capacity(data.len());
        for &byte in data {
            watch.step()?;
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(at(&self.table, self.i)?);
            exchange(&mut self.table, self.i, self.j)?;
            let index = at(&self.table, self.i)?.wrapping_add(at(&self.table, self.j)?);
            output.push(byte ^ at(&self.table, index)?);
        }
        Ok(output)
    }
}

fn transform<'py>(
    list: &Bound<'py, PyList>,
    data: &[u8],
    i: u8,
    j: u8,
) -> Found<(Bound<'py, PyBytes>, u8, u8)> {
    if list.len() != 256 {
        return Err(Stop::NotMine);
    }
    let mut state = State {
        table: [0; 256],
        i,
        j,
    };
    for (slot, value) in state.table.iter_mut().zip(list.iter()) {
        if !value.is_exact_instance_of::<PyInt>() {
            return Err(Stop::NotMine);
        }
        *slot = value.extract().map_err(|_| Stop::NotMine)?;
    }
    let py = list.py();
    let result = py.detach(|| state.process(data))?;
    let updated = PyList::new(py, state.table)?;
    list.set_slice(0, 256, &updated)?;
    Ok((PyBytes::new(py, &result), state.i, state.j))
}

#[pyfunction]
pub fn arcfour<'py>(
    list: &Bound<'py, PyList>,
    data: &Bound<'py, PyBytes>,
    i: u8,
    j: u8,
) -> PyResult<Option<(Bound<'py, PyBytes>, u8, u8)>> {
    finish(transform(list, data.as_bytes(), i, j))
}
