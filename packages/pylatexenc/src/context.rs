//! The original context dictionaries and per-call lookups.

use std::collections::HashMap;
use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::specs::{Arguments, Spec, Specs};
use crate::stop::{Found, Stop, Watch};
use crate::text::Text;
use crate::values;

#[derive(Debug)]
pub struct Special {
    pub chars: Py<PyString>,
    pub len: usize,
    pub args: Option<Arguments>,
}

#[derive(Debug)]
struct Candidate {
    key: String,
    len: usize,
    special: Arc<Special>,
}

#[derive(Debug)]
struct Names<'a> {
    tables: Vec<Py<PyDict>>,
    unknown: Py<PyAny>,
    found: HashMap<&'a str, Spec>,
}

#[derive(Debug)]
pub struct Context<'a> {
    macros: Names<'a>,
    environments: Names<'a>,
    specials: HashMap<char, Vec<Candidate>>,
}

impl<'a> Context<'a> {
    pub fn read(obj: &Bound<'_, PyAny>, specs: &Specs) -> Found<Self> {
        if !obj.get_type().is(&specs.context) {
            return Err(Stop::NotMine);
        }
        values::named(
            obj,
            &[
                "category_list",
                "d",
                "unknown_macro_spec",
                "unknown_environment_spec",
                "unknown_specials_spec",
            ],
        )?;
        let py = obj.py();
        let categories = obj.getattr(pyo3::intern!(py, "category_list"))?;
        let categories = categories
            .cast_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?;
        let tables = values::dict(&obj.getattr(pyo3::intern!(py, "d"))?)?;
        check_keys(&tables)?;
        let mut result = Self {
            macros: Names::new(obj.getattr(pyo3::intern!(py, "unknown_macro_spec"))?),
            environments: Names::new(obj.getattr(pyo3::intern!(py, "unknown_environment_spec"))?),
            specials: HashMap::new(),
        };
        let mut watch = Watch::default();
        for category in categories {
            watch.step()?;
            values::text(&category)?;
            let entry = tables.get_item(category)?.ok_or(Stop::NotMine)?;
            let entry = values::dict(&entry)?;
            check_keys(&entry)?;
            result
                .macros
                .tables
                .push(table(&entry, pyo3::intern!(py, "macros"))?.unbind());
            result
                .environments
                .tables
                .push(table(&entry, pyo3::intern!(py, "environments"))?.unbind());
            result.read_specials(&table(&entry, pyo3::intern!(py, "specials"))?, specs)?;
        }
        for candidates in result.specials.values_mut() {
            candidates.sort_by_key(|c| std::cmp::Reverse(c.len));
        }
        Ok(result)
    }

    fn read_specials(&mut self, table: &Bound<'_, PyDict>, specs: &Specs) -> Found<()> {
        let py = table.py();
        let mut watch = Watch::default();
        for (key, obj) in table {
            watch.step()?;
            let key = values::text(&key)?;
            let Some(first) = key.chars().next() else {
                continue;
            };
            if !obj.get_type().is(&specs.special_spec) {
                return Err(Stop::NotMine);
            }
            values::named(&obj, &["specials_chars", "args_parser"])?;
            let chars = obj.getattr(pyo3::intern!(py, "specials_chars"))?;
            let len = values::text(&chars)?.chars().count();
            if len == 0 {
                return Err(Stop::NotMine);
            }
            let chars = chars
                .cast_into_exact::<PyString>()
                .map_err(|_| Stop::NotMine)?;
            let parser = obj.getattr(pyo3::intern!(py, "args_parser"))?;
            let args = if parser.is_none() {
                Some(Arguments::None)
            } else {
                match specs.parser(&parser) {
                    Ok(args) => Some(args),
                    Err(Stop::NotMine) => None,
                    Err(error) => return Err(error),
                }
            };
            self.specials.entry(first).or_default().push(Candidate {
                key: key.to_string(),
                len: key.chars().count(),
                special: Arc::new(Special {
                    chars: chars.unbind(),
                    len,
                    args,
                }),
            });
        }
        Ok(())
    }

    pub fn special(
        &self,
        text: &Text<'_>,
        start: usize,
        ch: char,
        watch: &mut Watch,
    ) -> Found<Option<Arc<Special>>> {
        if let Some(candidates) = self.specials.get(&ch) {
            for candidate in candidates {
                watch.step()?;
                if text.starts(start, &candidate.key) {
                    return Ok(Some(Arc::clone(&candidate.special)));
                }
            }
        }
        Ok(None)
    }

    pub fn lookup(&mut self, name: &'a str, env: bool, specs: &Specs) -> Found<Spec> {
        let names = if env {
            &mut self.environments
        } else {
            &mut self.macros
        };
        if let Some(found) = names.found.get(name) {
            return Ok(found.clone());
        }
        let found = Python::attach(|py| names.find(py, name, env, specs))?;
        names.found.insert(name, found.clone());
        Ok(found)
    }
}

impl Names<'_> {
    fn new(unknown: Bound<'_, PyAny>) -> Self {
        Self {
            tables: Vec::new(),
            unknown: unknown.unbind(),
            found: HashMap::new(),
        }
    }

    fn find(&mut self, py: Python<'_>, name: &str, env: bool, specs: &Specs) -> Found<Spec> {
        let key = PyString::new(py, name);
        for table in &self.tables {
            if let Some(spec) = table.bind(py).get_item(&key)? {
                return specs.named(&spec, env);
            }
        }
        specs.named(self.unknown.bind(py), env)
    }
}

fn table<'py>(entry: &Bound<'py, PyDict>, key: &Bound<'py, PyString>) -> Found<Bound<'py, PyDict>> {
    values::dict(&values::get(entry, key)?)
}

fn check_keys(dict: &Bound<'_, PyDict>) -> Found<()> {
    let mut watch = Watch::default();
    for (key, _) in dict {
        watch.step()?;
        values::text(&key)?;
    }
    Ok(())
}
