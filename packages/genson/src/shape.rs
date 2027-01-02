//! Merges the shapes of ordinary Python values.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

use crate::names::Kind;
use crate::stop::{Found, Stop, Watch};

/// The merged kinds in a group of values at the same position.
#[derive(Debug, Default)]
pub struct Shape<'py> {
    order: [Option<Kind>; Kind::ALL.len()],
    pub float_seen: bool,
    pub list: Option<Box<Self>>,
    pub object: Option<ObjectShape<'py>>,
}

/// One property, named by the first key object that introduced it.
#[derive(Debug)]
pub struct Prop<'py> {
    pub key: Bound<'py, PyString>,
    pub shape: Shape<'py>,
    seen: usize,
}

/// Properties in first-seen order and rows for the required-key intersections.
#[derive(Debug)]
pub struct ObjectShape<'py> {
    pub props: Vec<Prop<'py>>,
    pub has_common_key: bool,
    pub rows: Vec<Bound<'py, PyList>>,
    count: usize,
    index: Bound<'py, PyDict>,
    first_width: usize,
    last_was_first: bool,
}

/// Bounds the stack used to read an input or walk a tree.
pub fn depth_limit(depth: usize) -> Found<()> {
    if depth > 100 {
        return Err(Stop::NotMine);
    }
    Ok(())
}

/// Checks for an exact string that Rust can read.
pub fn text(value: &Bound<'_, PyAny>) -> Found<()> {
    let string = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    string.to_cow().map_err(|_| Stop::NotMine)?;
    Ok(())
}

impl<'py> Shape<'py> {
    pub fn read(obj: &Bound<'py, PyAny>, watch: &mut Watch) -> Found<Self> {
        let mut shape = Self::default();
        shape.merge(obj, watch, 0)?;
        Ok(shape)
    }

    /// Yields each kind at its first position.
    pub fn kinds(&self) -> impl Iterator<Item = Kind> + '_ {
        self.order.iter().map_while(|kind| *kind)
    }

    fn enter(&mut self, kind: Kind) {
        for slot in &mut self.order {
            if *slot == Some(kind) {
                break;
            }
            if slot.is_none() {
                *slot = Some(kind);
                break;
            }
        }
    }

    fn merge(&mut self, obj: &Bound<'py, PyAny>, watch: &mut Watch, depth: usize) -> Found<()> {
        depth_limit(depth)?;
        watch.step()?;
        let kind = if obj.is_none() {
            Kind::Null
        } else if let Ok(dict) = obj.cast_exact::<PyDict>() {
            let shape = self.object.get_or_insert_with(|| ObjectShape::new(dict));
            shape.merge(dict, watch, depth + 1)?;
            Kind::Object
        } else if let Ok(list) = obj.cast_exact::<PyList>() {
            let shape = self.list.get_or_insert_with(Box::default);
            for item in list.iter() {
                shape.merge(&item, watch, depth + 1)?;
            }
            Kind::List
        } else if obj.cast_exact::<PyBool>().is_ok() {
            Kind::Boolean
        } else if obj.cast_exact::<PyInt>().is_ok() {
            obj.extract::<i64>().map_err(|_| Stop::NotMine)?;
            Kind::Number
        } else if obj.cast_exact::<PyFloat>().is_ok() {
            self.float_seen = true;
            Kind::Number
        } else {
            text(obj)?;
            Kind::String
        };
        self.enter(kind);
        Ok(())
    }
}

impl<'py> ObjectShape<'py> {
    fn new(first: &Bound<'py, PyDict>) -> Self {
        Self {
            props: Vec::new(),
            count: 0,
            has_common_key: false,
            rows: Vec::new(),
            index: PyDict::new(first.py()),
            first_width: first.len(),
            last_was_first: false,
        }
    }

    fn merge(&mut self, dict: &Bound<'py, PyDict>, watch: &mut Watch, depth: usize) -> Found<()> {
        let mut is_first = self.first_width == dict.len();
        let mut has_common_key = false;
        let entries = dict.items();
        for (position, entry) in entries.iter().enumerate() {
            let entry = entry.cast_into::<PyTuple>().map_err(|_| Stop::NotMine)?;
            let key = entry
                .get_item(0)?
                .cast_into_exact::<PyString>()
                .map_err(|_| Stop::NotMine)?;
            let index = if self
                .props
                .get(position)
                .is_some_and(|prop| prop.key.is(&key))
            {
                position
            } else {
                is_first &= self.count == 0;
                self.index_for(key)?
            };
            let prop = self.props.get_mut(index).ok_or(Stop::NotMine)?;
            has_common_key |= prop.seen == self.count;
            prop.seen = prop.seen.checked_add(1).ok_or(Stop::NotMine)?;
            prop.shape.merge(&entry.get_item(1)?, watch, depth)?;
        }
        if !is_first || !self.last_was_first {
            self.rows.push(entries);
        }
        self.last_was_first = is_first;
        self.has_common_key = has_common_key;
        self.count = self.count.checked_add(1).ok_or(Stop::NotMine)?;
        Ok(())
    }

    fn index_for(&mut self, key: Bound<'py, PyString>) -> Found<usize> {
        if let Some(found) = self.index.get_item(&key)? {
            return Ok(found.extract()?);
        }
        text(key.as_any())?;
        let index = self.props.len();
        self.index.set_item(&key, index)?;
        self.props.push(Prop {
            key,
            shape: Shape::default(),
            seen: 0,
        });
        Ok(index)
    }
}

#[cfg(test)]
mod tests {
    use super::{Shape, depth_limit};
    use crate::names::Kind;

    #[test]
    fn depth_boundary() {
        assert!(depth_limit(100).is_ok());
        assert!(depth_limit(101).is_err());
    }

    #[test]
    fn keeps_the_order_of_first_occurrence() {
        let mut shape = Shape::default();
        for kind in [Kind::Boolean, Kind::String, Kind::Boolean, Kind::Number] {
            shape.enter(kind);
        }
        assert!(
            shape
                .kinds()
                .eq([Kind::Boolean, Kind::String, Kind::Number])
        );
    }
}
