//! `Container.unwrap`: a document as plain Python objects.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};

use crate::library::Library;
use crate::live::{Class, flag, get, list, map, pair, place};
use crate::stop::{Stop, Watch};

/// How deep things may be inside each other. The original code unwraps deeper documents.
const MOST_DEEP: usize = 40;
/// From how many items on a container is large.
const MANY: usize = 24;

/// Counts the items of a container and of the tables in it until there are many.
pub fn is_large(container: &Bound<'_, PyAny>) -> Result<bool, Stop> {
    let py = container.py();
    let mut waiting = vec![container.clone()];
    let mut count = 0;
    while let Some(container) = waiting.pop() {
        let body = list(&container, intern!(py, "_body"))?;
        count += body.len();
        if count >= MANY {
            return Ok(true);
        }
        for entry in body.iter() {
            let (_, item) = pair(entry)?;
            if item.is_instance_of::<PyDict>() {
                waiting.push(get(&item, intern!(py, "_value"))?);
            } else if let Ok(items) = item.cast::<PyList>() {
                count += items.len() * 2;
            }
        }
    }
    Ok(count >= MANY)
}

struct Reader<'l, 'py> {
    py: Python<'py>,
    library: &'l Library,
    watch: Watch,
}

/// Unwraps a document or another container.
pub fn document<'py>(
    library: &Library,
    container: &Bound<'py, PyAny>,
) -> Result<Bound<'py, PyDict>, Stop> {
    let mut reader = Reader {
        py: container.py(),
        library,
        watch: Watch::default(),
    };
    reader.container(container, 0)
}

impl<'py> Reader<'_, 'py> {
    fn container(
        &mut self,
        container: &Bound<'py, PyAny>,
        depth: usize,
    ) -> Result<Bound<'py, PyDict>, Stop> {
        let py = self.py;
        if depth > MOST_DEEP {
            return Err(Stop::NotMine);
        }
        let body = list(container, intern!(py, "_body"))?;
        let mut entries = Vec::new();
        for entry in map(container)?.items() {
            let (key, at) = pair(entry)?;
            let first = match at.cast_exact::<PyTuple>() {
                Ok(places) => place(places.get_item(0)?)?,
                Err(_) => place(at.clone())?,
            };
            entries.push((first, key, at));
        }
        entries.sort_by_key(|(first, _, _)| *first);
        let made = PyDict::new(py);
        for (first, key, at) in entries {
            self.watch.step(py)?;
            if !key.get_type().is(&self.library.key) {
                return Err(Stop::NotMine);
            }
            let value = if let Ok(places) = at.cast_exact::<PyTuple>() {
                self.parts(container, &body, places, depth)?
            } else {
                let (_, item) = pair(body.get_item(first)?)?;
                self.item(&item, depth)?
            };
            made.set_item(get(&key, intern!(py, "key"))?, value)?;
        }
        Ok(made)
    }

    /// `OutOfOrderTableProxy.unwrap`. Python has to do it if a key is in several parts of the table.
    fn parts(
        &mut self,
        container: &Bound<'py, PyAny>,
        body: &Bound<'py, PyList>,
        places: &Bound<'py, PyTuple>,
        depth: usize,
    ) -> Result<Bound<'py, PyAny>, Stop> {
        let py = self.py;
        let made = PyDict::new(py);
        let mut count = 0;
        for at in places.iter() {
            let (_, table) = pair(body.get_item(place(at)?)?)?;
            if self.library.class(&table)? != Class::Table {
                return Err(Stop::NotMine);
            }
            let part = self.container(&self.library.inner(&table)?, depth + 1)?;
            count += part.len();
            made.update(part.as_mapping())?;
        }
        if made.len() == count {
            return Ok(made.into_any());
        }
        let proxy = self.library.proxy.bind(py).call1((container, places))?;
        Ok(proxy.call_method0(intern!(py, "unwrap"))?)
    }

    fn item(&mut self, item: &Bound<'py, PyAny>, depth: usize) -> Result<Bound<'py, PyAny>, Stop> {
        let (py, library) = (self.py, self.library);
        match library.class(item)? {
            Class::String => Ok(item.str()?.into_any()),
            Class::Bool => {
                flag(item, intern!(py, "_value"))?;
                get(item, intern!(py, "_value"))
            }
            Class::Raw
                if item.get_type().is(&library.integer) || item.get_type().is(&library.float) =>
            {
                get(item, intern!(py, "_original"))
            }
            Class::Raw => Ok(item.call_method0(intern!(py, "unwrap"))?),
            Class::Table | Class::InlineTable => {
                Ok(self.container(&library.inner(item)?, depth + 1)?.into_any())
            }
            Class::Aot => self.all(&list(item, intern!(py, "_body"))?, depth + 1),
            Class::Array => self.all(item.cast::<PyList>().map_err(PyErr::from)?, depth + 1),
            Class::Null | Class::Whitespace | Class::Comment => Err(Stop::NotMine),
        }
    }

    fn all(&mut self, items: &Bound<'py, PyList>, depth: usize) -> Result<Bound<'py, PyAny>, Stop> {
        if depth > MOST_DEEP {
            return Err(Stop::NotMine);
        }
        let made = PyList::empty(self.py);
        for item in items.iter() {
            self.watch.step(self.py)?;
            made.append(self.item(&item, depth)?)?;
        }
        Ok(made.into_any())
    }
}
