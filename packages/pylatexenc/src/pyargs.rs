//! Materializes parsed arguments and their legacy aliases.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyString, PyTuple};

use crate::build::Builder;
use crate::stop::{Found, Stop};
use crate::tree::Parsed;
use crate::values;

pub struct Aliases<'py> {
    pub object: Bound<'py, PyAny>,
    pub optional: Bound<'py, PyAny>,
    pub legacy: Bound<'py, PyAny>,
}

impl<'a, 'py> Builder<'a, 'py, '_> {
    pub fn arguments(&mut self, parsed: Option<&Parsed<'a>>) -> Found<Aliases<'py>> {
        let py = self.py;
        let none = py.None().into_bound(py);
        match parsed {
            None => Ok(Aliases {
                object: none.clone(),
                optional: none.clone(),
                legacy: none,
            }),
            Some(Parsed::Default) => self.default_arguments(),
            Some(Parsed::Standard(spec, nodes)) => {
                let list = PyList::empty(py);
                for node in nodes {
                    self.watch.step()?;
                    if let Some(node) = node {
                        list.append(self.node(node)?)?;
                    } else {
                        list.append(&none)?;
                    }
                }
                self.parsed(
                    &self.classes.parsed,
                    &list,
                    spec.spelling.bind(py),
                    legacy_optional(&spec.kinds),
                )
            }
            Some(Parsed::Verbatim(node, delimiter)) => {
                let node = self.node(node)?;
                let list = PyList::new(py, [&node])?;
                let args = self.parsed(
                    &self.classes.verbatim,
                    &list,
                    &PyString::intern(py, "{"),
                    None,
                )?;
                let dict = values::attrs(&args.object)?;
                dict.set_item(
                    pyo3::intern!(py, "verbatim_text"),
                    node.getattr(pyo3::intern!(py, "chars"))?,
                )?;
                let delimiters = if let Some(delimiter) = delimiter {
                    let value = PyString::new(py, &delimiter.to_string());
                    PyTuple::new(py, [&value, &value])?.into_any()
                } else {
                    none
                };
                dict.set_item(pyo3::intern!(py, "verbatim_delimiters"), delimiters)?;
                Ok(args)
            }
        }
    }

    fn parsed(
        &self,
        class: &Py<PyAny>,
        list: &Bound<'py, PyList>,
        spelling: &Bound<'py, PyString>,
        split: Option<usize>,
    ) -> Found<Aliases<'py>> {
        let py = self.py;
        let (object, dict) = self.make(class)?;
        let (optional, legacy) = if let Some(index) = split {
            (
                list.get_item(index)?,
                list.get_slice(index.saturating_add(1), list.len())
                    .into_any(),
            )
        } else {
            (py.None().into_bound(py), list.clone().into_any())
        };
        dict.set_item(pyo3::intern!(py, "argnlist"), list)?;
        dict.set_item(pyo3::intern!(py, "argspec"), spelling)?;
        dict.set_item(
            pyo3::intern!(py, "legacy_nodeoptarg_nodeargs"),
            (&optional, &legacy),
        )?;
        Ok(Aliases {
            object,
            optional,
            legacy,
        })
    }

    fn default_arguments(&self) -> Found<Aliases<'py>> {
        let py = self.py;
        let defaults = self
            .classes
            .parsed
            .bind(py)
            .getattr(pyo3::intern!(py, "__init__"))?
            .getattr(pyo3::intern!(py, "__defaults__"))?;
        let defaults = defaults
            .cast_exact::<PyTuple>()
            .map_err(|_| Stop::NotMine)?;
        let list = defaults.get_item(0).map_err(|_| Stop::NotMine)?;
        let spelling = defaults.get_item(1).map_err(|_| Stop::NotMine)?;
        let list = list.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
        let spelling = spelling
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?;
        if !spelling.to_cow().map_err(|_| Stop::NotMine)?.is_empty() {
            return Err(Stop::NotMine);
        }
        let mut args = self.parsed(&self.classes.parsed, list, spelling, None)?;
        args.legacy = py.None().into_bound(py);
        Ok(args)
    }
}

fn legacy_optional(kinds: &[u8]) -> Option<usize> {
    let start = kinds.iter().take_while(|&&kind| kind == b'*').count();
    match kinds.get(start..)?.split_first()? {
        (b'[', rest) if rest.iter().all(|&kind| kind == b'{') => Some(start),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_optional_splits_only_one_optional() {
        assert_eq!(legacy_optional(b"**[{{"), Some(2));
        assert_eq!(legacy_optional(b"["), Some(0));
        assert_eq!(legacy_optional(b"[[{"), None);
        assert_eq!(legacy_optional(b"**{{"), None);
    }
}
