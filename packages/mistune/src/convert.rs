//! What Python calls.

use std::sync::Arc;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::blocks::Stop;
use crate::env::{BlankLines, Dict, Env, Key, Reference};
use crate::interrupt;
use crate::objects::list;
use crate::plan::{Output, Plan};
use crate::render::{Calls, Found, Options, Renderer, options, pieces};
use crate::run::{Active, Document, normalize};
use crate::shared::Shared;

/// A renderer that is partly written in Python, `_plan.options` and a function that says whether nothing has changed.
pub type PythonSide<'py> = (Bound<'py, PyAny>, Bound<'py, PyAny>, Bound<'py, PyAny>);

impl Plan {
    /// `Plan.run`.
    pub fn run_text<'py>(
        &self,
        py: Python<'py>,
        text: &Bound<'py, PyString>,
        references: Option<Bound<'py, PyDict>>,
        found: Option<Found>,
        renderer: Option<PythonSide<'py>>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        let object = text;
        let Ok(text) = object.to_cow() else {
            return Ok(None);
        };
        let Some(_active) = Active::enter() else {
            return Ok(None);
        };
        let mut env = Env::default();
        if let Some(references) = &references {
            env.is_wanted = true;
            let Some(given) = given(references) else {
                return Ok(None);
            };
            env.references = given;
        }
        let count = env.references.items().len();
        let options = found.map(options).unwrap_or_default().0;
        let done = match renderer {
            Some((renderer, refresh, is_same)) => {
                let mut calls = Calls::new(renderer, refresh, &self.makers)?;
                let renderer = new_renderer(options, Some(&mut calls));
                let is_same = || is_same.call0()?.extract::<bool>();
                self.convert(normalize(&text), env, renderer, &is_same)
            }
            None => py.detach(|| {
                let renderer = new_renderer(options, None);
                self.convert(normalize(&text), env, renderer, &|| Ok(true))
            }),
        };
        if let Some(error) = interrupt::take() {
            return Err(error);
        }
        match done {
            Ok(document) => self
                .finish(object, document, references.as_ref(), count)
                .map(Some),
            Err(Stop::Decline) => Ok(None),
            Err(Stop::Raised(error)) => Err(error),
        }
    }
}

fn new_renderer<'c, 'py>(options: Options, calls: Option<&'c mut Calls<'py>>) -> Renderer<'c, 'py> {
    Renderer {
        options,
        calls,
        made: String::new(),
    }
}

impl Plan {
    fn finish<'py>(
        &self,
        object: &Bound<'py, PyString>,
        mut document: Document,
        references: Option<&Bound<'py, PyDict>>,
        count: usize,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let py = object.py();
        let none = || py.None().into_bound(py);
        let tokens = match (self.output, references) {
            (Output::Html, None) => none(),
            _ => list(py, &document.tokens)?.into_any(),
        };
        let rest = match document.rest.take() {
            Some(rest) => {
                let pieces = pieces(py, rest.next, rest.odd, &document.made)?;
                (rest.next, pieces).into_pyobject(py)?.into_any()
            }
            None => none(),
        };
        let result = match (self.output, document.odd.take()) {
            (Output::Html, Some(odd)) => odd.into_bound(py),
            (Output::Html, None) => PyString::new(py, &document.made).into_any(),
            _ => tokens
                .call_method0(intern!(py, "copy"))?
                .add(list(py, &document.notes)?)?,
        };
        let state = match references {
            Some(references) => {
                let src = if object.to_cow()? == document.src {
                    object.clone()
                } else {
                    PyString::new(py, &document.src)
                };
                add_references(references, &document.env, count)?;
                let env = env_items(&src, &document)?;
                let length = src.len()?;
                (src, length, tokens, env).into_pyobject(py)?.into_any()
            }
            None => none(),
        };
        (result, state, rest).into_pyobject(py)
    }
}

/// The references that are there already, unless they are unusual.
fn given(references: &Bound<'_, PyDict>) -> Option<Dict<Arc<Reference>>> {
    let mut given = Dict::default();
    for (key, value) in references {
        let value = value.cast_into_exact::<PyDict>().ok()?;
        let get = |name: &str| value.get_item(name).ok().flatten();
        let text =
            |value: Bound<'_, PyAny>| Shared::from_object(value.cast_exact::<PyString>().ok()?);
        let title = match get("title") {
            Some(title) if !title.is_none() => Some(text(title)?),
            _ => None,
        };
        let reference = Reference {
            url: text(get("url")?)?,
            label: String::new(),
            title,
        };
        let key = key.cast_exact::<PyString>().ok()?.extract().ok()?;
        given.set(key, Arc::new(reference));
    }
    Some(given)
}

fn add_references(references: &Bound<'_, PyDict>, env: &Env, count: usize) -> PyResult<()> {
    let py = references.py();
    for (key, reference) in env.references.items().iter().skip(count) {
        let made = PyDict::new(py);
        made.set_item(intern!(py, "url"), reference.url.object(py))?;
        made.set_item(intern!(py, "label"), &reference.label)?;
        if let Some(title) = &reference.title {
            made.set_item(intern!(py, "title"), title.object(py))?;
        }
        references.set_item(key, made)?;
    }
    Ok(())
}

/// What `state.env` has to get, in the right order.
fn env_items<'py>(src: &Bound<'py, PyString>, document: &Document) -> PyResult<Bound<'py, PyDict>> {
    let py = src.py();
    let env = &document.env;
    let made = PyDict::new(py);
    for key in &env.keys {
        match key {
            Key::BlankLines => {
                if let Some(lines) = &env.blank_lines {
                    made.set_item("__blank_line_starts__", blank_lines(src, document, lines)?)?;
                }
            }
            Key::NoteTexts => made.set_item("ref_footnotes", texts(py, &env.note_texts)?)?,
            Key::NoteIndexes => {
                let indexes = PyDict::new(py);
                for (key, number) in env.notes.items() {
                    indexes.set_item(key, number - 1)?;
                }
                made.set_item("footnote_indexes", indexes)?;
            }
            Key::Notes => {
                let keys = env.notes.items().iter().map(|(key, _)| key.as_str());
                made.set_item("footnotes", PyList::new(py, keys.collect::<Vec<_>>())?)?;
            }
            Key::Abbreviations => {
                let titles = PyDict::new(py);
                for (key, title) in env.abbreviations.items() {
                    titles.set_item(key, title.object(py))?;
                }
                made.set_item("ref_abbrs", titles)?;
            }
            Key::AbbreviationPattern => {
                if let Some(matcher) = &env.matcher {
                    made.set_item("abbrs_re", pattern(py, &matcher.keys)?)?;
                }
            }
            Key::TocItems => made.set_item("toc_items", toc_items(py, env)?)?,
        }
    }
    Ok(made)
}

fn texts<'py>(py: Python<'py>, texts: &Dict<String>) -> PyResult<Bound<'py, PyDict>> {
    let made = PyDict::new(py);
    for (key, text) in texts.items() {
        made.set_item(key, text)?;
    }
    Ok(made)
}

/// The value of `abbrs_re`.
fn pattern<'py>(py: Python<'py>, keys: &[String]) -> PyResult<Bound<'py, PyAny>> {
    let re = py.import("re")?;
    let escaped: Vec<String> = keys
        .iter()
        .map(|key| re.call_method1("escape", (key,))?.extract())
        .collect::<PyResult<_>>()?;
    re.call_method1("compile", (escaped.join("|"),))
}

fn toc_items<'py>(py: Python<'py>, env: &Env) -> PyResult<Bound<'py, PyList>> {
    let made = PyList::empty(py);
    for item in &env.toc {
        let text = match &item.text {
            Ok(text) => PyString::new(py, text).into_any(),
            Err(odd) => odd.bind(py).clone(),
        };
        made.append((item.level, &item.id, text))?;
    }
    Ok(made)
}

/// The value of `__blank_line_starts__`, which counts characters.
fn blank_lines<'py>(
    src: &Bound<'py, PyString>,
    document: &Document,
    lines: &BlankLines,
) -> PyResult<Bound<'py, PyTuple>> {
    let py = src.py();
    let (text, object) = match &lines.src {
        Some(text) => (text, PyString::new(py, text)),
        None => (&document.src, src.clone()),
    };
    let starts = if text.is_ascii() {
        PyList::new(py, &lines.starts)?
    } else {
        let mut wanted = lines.starts.iter().copied().peekable();
        let indexes = text.char_indices().enumerate();
        let numbers =
            indexes.filter_map(|(number, (index, _))| wanted.next_if_eq(&index).map(|_| number));
        PyList::new(py, numbers.collect::<Vec<_>>())?
    };
    (object, starts).into_pyobject(py)
}
