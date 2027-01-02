//! Entry point called by `HTMLParser.mainLoop`.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::entities::Entities;
use crate::input::Input;
use crate::later::Later;
use crate::output::{ensure_elements, write_parser_state};
use crate::parser::{EncodingHook, ParseResult, Parser};
use crate::python::{Checked, check_parser};
use crate::saved::{EtreeEntry, Saved};
use crate::stop::{Found, Stop, finish};

/// Minimum input size in bytes before releasing the GIL.
const DETACH_LEN: usize = 4096;
/// Maximum number of dynamic ElementTree builder classes kept in cache.
const MAX_ETREES: usize = 16;

#[derive(Debug)]
struct Core {
    saved: Saved,
    entities: Entities,
    etrees: Mutex<Vec<Arc<EtreeEntry>>>,
}

/// The compiled parser core and its saved Python bindings.
#[pyclass(module = "oxiport_html5lib._core")]
#[derive(Debug)]
pub struct Library(Option<Core>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        package: &Bound<'_, PyModule>,
        same: &Bound<'_, PyAny>,
        et_module: &Bound<'_, PyModule>,
        input_helpers: &Bound<'_, PyModule>,
    ) -> PyResult<Self> {
        let py = package.py();
        let constants_any = package.getattr(pyo3::intern!(py, "constants"))?;
        let constants = constants_any.cast::<PyModule>()?;
        let entities = Entities::load(constants)?;
        let saved = Saved::new(package, same, et_module, input_helpers)?;
        Ok(Self(Some(Core {
            saved,
            entities,
            etrees: Mutex::new(Vec::new()),
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.saved.traverse(&visit)?;
            if let Ok(entries) = core.etrees.try_lock() {
                for entry in entries.iter() {
                    entry.traverse(&visit)?;
                }
            }
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Registers an `etree.TreeBuilder` class created for `xml.etree.ElementTree`.
    fn add_etree(&self, cls: &Bound<'_, PyAny>) -> PyResult<()> {
        let Some(core) = &self.0 else {
            return Ok(());
        };
        let py = cls.py();
        let et_mod = core.saved.et_module.bind(py);
        if !et_mod
            .getattr(pyo3::intern!(py, "Element"))?
            .is(&core.saved.et_element)
            || !et_mod
                .getattr(pyo3::intern!(py, "Comment"))?
                .is(&core.saved.et_comment)
        {
            return Ok(());
        }
        if core.entries().iter().any(|e| cls.is(&e.builder_class)) {
            return Ok(());
        }
        let entry = EtreeEntry::new(cls, core.saved.same.bind(py), &core.saved)?;
        core.remember(entry);
        Ok(())
    }

    /// Runs `HTMLParser.mainLoop` in Rust when all guards and conditions match.
    fn parse(&self, parser_obj: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        finish(self.core().and_then(|core| core.parse(parser_obj)))
    }
}

impl Library {
    fn core(&self) -> Found<&Core> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl Core {
    fn entries(&self) -> Vec<Arc<EtreeEntry>> {
        self.etrees
            .lock()
            .map_or_else(|_| Vec::new(), |entries| entries.clone())
    }

    fn remember(&self, entry: EtreeEntry) {
        let mut oldest = None;
        if let Ok(mut entries) = self.etrees.lock() {
            if entries.len() >= MAX_ETREES {
                oldest = Some(entries.remove(0));
            }
            entries.push(Arc::new(entry));
        }
        drop(oldest);
    }

    fn parse(&self, parser_obj: &Bound<'_, PyAny>) -> Found<bool> {
        let py = parser_obj.py();
        let checked = check_parser(&self.saved, parser_obj, &self.entries())?;
        let read_any = self
            .saved
            .read_chunks
            .bind(py)
            .call1((&checked.stream_obj,))?;
        let read_tuple = read_any
            .cast_exact::<PyTuple>()
            .map_err(|_| Stop::NotMine)?;
        if read_tuple.len() != 3 {
            return Err(Stop::NotMine);
        }
        let chunks_any = read_tuple.get_item(0)?;
        let chunks_list = chunks_any
            .cast_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?;
        let data_stream = read_tuple.get_item(1)?;
        let eof_val = read_tuple.get_item(2)?;
        let Some(input) = build_input(chunks_list)? else {
            self.install_replay(py, &checked, chunks_list, &data_stream, &eof_val)?;
            return Err(Stop::NotMine);
        };
        let stream_py = checked.stream_obj.clone().unbind();
        let hook = EncodingHook {
            stream: &stream_py,
            change_fn: &self.saved.change_encoding,
        };
        let input_len = input.text().len();
        let parser = Parser::new(&input, &self.entities, checked.config.clone(), Some(hook));
        let result = if input_len >= DETACH_LEN {
            py.detach(|| parser.run())
        } else {
            parser.run()
        };
        let parsed = match result {
            Ok(parsed) => parsed,
            Err(Stop::NotMine) => {
                self.install_replay(py, &checked, chunks_list, &data_stream, &eof_val)?;
                return Err(Stop::NotMine);
            }
            Err(err) => return Err(err),
        };
        finish_python(py, parser_obj, &checked, parsed)?;
        Ok(true)
    }

    fn install_replay(
        &self,
        py: Python<'_>,
        checked: &Checked<'_>,
        chunks_list: &Bound<'_, PyList>,
        data_stream: &Bound<'_, PyAny>,
        eof_val: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let replay = self
            .saved
            .replay_class
            .bind(py)
            .call1((chunks_list, data_stream, eof_val))?;
        checked
            .stream_obj
            .setattr(pyo3::intern!(py, "dataStream"), replay)?;
        checked.stream_obj.setattr(
            pyo3::intern!(py, "charEncoding"),
            &checked.orig_char_encoding,
        )?;
        Ok(())
    }
}

fn build_input(chunks_list: &Bound<'_, PyList>) -> Found<Option<Input>> {
    let items: Vec<_> = chunks_list.iter().collect();
    let mut owned: Vec<Cow<'_, str>> = Vec::with_capacity(items.len());
    for item in &items {
        let Ok(s) = item.cast_exact::<PyString>() else {
            return Ok(None);
        };
        let Ok(cow) = s.to_cow() else {
            return Ok(None);
        };
        owned.push(cow);
    }
    let refs: Vec<&str> = owned.iter().map(Cow::as_ref).collect();
    Ok(Some(Input::new(&refs)))
}

fn finish_python(
    py: Python<'_>,
    parser_obj: &Bound<'_, PyAny>,
    checked: &Checked<'_>,
    parsed: ParseResult,
) -> Found<()> {
    let mut roots = vec![parsed.tree.document];
    roots.extend_from_slice(&parsed.tree.open_elements);
    let mut elements = Vec::new();
    let et = (
        checked.classes.et_element.bind(py),
        checked.classes.et_comment.bind(py),
    );
    let _ = ensure_elements(py, &parsed.tree, &roots, &mut elements, et, false)?;
    write_parser_state(
        py,
        parser_obj,
        &checked.phases_dict,
        &checked.errors_list,
        &parsed,
        checked.config.drop_newline,
    )?;
    let tdict_any = checked.tree_obj.getattr(pyo3::intern!(py, "__dict__"))?;
    let tdict = tdict_any.cast::<PyDict>().map_err(PyErr::from)?;
    for key in [
        "document",
        "openElements",
        "activeFormattingElements",
        "headPointer",
        "formPointer",
    ] {
        let k = PyString::intern(py, key);
        if tdict.contains(&k)? {
            tdict.del_item(k)?;
        }
    }
    let later = Py::new(
        py,
        Later::new(parsed.tree, elements, checked.classes.clone_ref(py)),
    )?;
    tdict.set_item(pyo3::intern!(py, "_later"), later)?;
    Ok(())
}
