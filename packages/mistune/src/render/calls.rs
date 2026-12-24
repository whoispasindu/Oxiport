//! Tokens that Python functions render.

use pyo3::exceptions::PyAttributeError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use super::{Odd, Options, Renderer};
use crate::blocks::Stop;
use crate::objects::attributes;
use crate::plan::Maker;
use crate::token::{Body, Kind, NAMES, Token};

/// A renderer with functions in Python.
pub struct Calls<'py> {
    renderer: Bound<'py, PyAny>,
    /// Gives the options and the makers again. Python calls it when a function may have changed them.
    refresh: Bound<'py, PyAny>,
    fields: Bound<'py, PyDict>,
    seen: Seen<'py>,
    makers: Vec<Maker>,
    /// Whether a function was called since somebody has asked.
    was_called: bool,
}

/// The options of a renderer, and how many attributes it has.
type Seen<'py> = ([Bound<'py, PyAny>; 4], usize);

/// The place of an odd result, the text before it, and the result.
pub type Piece = (usize, String, Py<PyAny>);

/// What `_plan.options` gives: whether to escape, the protocols and the names that need Python now.
pub type Found = (
    bool,
    Option<Vec<String>>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
);

impl<'py> Calls<'py> {
    pub fn new(
        renderer: Bound<'py, PyAny>,
        refresh: Bound<'py, PyAny>,
        makers: &[Maker],
    ) -> PyResult<Self> {
        let fields = renderer
            .getattr(intern!(renderer.py(), "__dict__"))?
            .cast_into::<PyDict>()?;
        let seen = look(&fields)?;
        Ok(Self {
            renderer,
            refresh,
            fields,
            seen,
            makers: makers.to_vec(),
            was_called: false,
        })
    }

    pub fn py(&self) -> Python<'py> {
        self.renderer.py()
    }

    pub fn maker(&self, kind: Kind) -> Maker {
        let maker = self.makers.get(kind as usize);
        maker.copied().unwrap_or(Maker::Registered)
    }

    pub fn was_called(&mut self) -> bool {
        std::mem::take(&mut self.was_called)
    }

    /// `BaseRenderer._get_method`.
    fn method(&self, kind: Kind) -> PyResult<Bound<'py, PyAny>> {
        let name = PyString::intern(self.py(), NAMES.get(kind as usize).unwrap_or(&""));
        if self.maker(kind) == Maker::Method {
            match self.renderer.getattr(&name) {
                Err(error) if error.is_instance_of::<PyAttributeError>(self.py()) => {}
                found => return found,
            }
        }
        self.renderer
            .call_method1(intern!(self.py(), "_get_method"), (name,))
    }

    /// Reads the options again if a function has changed the renderer.
    fn update(&mut self) -> PyResult<Option<Options>> {
        self.was_called = true;
        let now = look(&self.fields)?;
        let is_same = |(now, seen): (&Bound<'py, PyAny>, &Bound<'py, PyAny>)| now.is(seen);
        if now.1 == self.seen.1 && now.0.iter().zip(&self.seen.0).all(is_same) {
            return Ok(None);
        }
        self.seen = now;
        let found: Found = self.refresh.call1((&self.renderer,))?.extract()?;
        let (options, names) = options(found);
        for (maker, name) in self.makers.iter_mut().zip(NAMES) {
            if names.iter().any(|each| each == name) {
                *maker = Maker::Registered;
            }
        }
        Ok(Some(options))
    }
}

/// Turns what Python says about a renderer into options.
pub fn options(found: Found) -> (Options, Vec<String>) {
    let (escapes, allowed, safe, good_data, names) = found;
    let options = Options {
        escapes,
        protocols: crate::url::Protocols {
            allows_all: allowed.is_none(),
            allowed: allowed.unwrap_or_default(),
            safe,
            good_data,
        },
    };
    (options, names)
}

fn look<'py>(fields: &Bound<'py, PyDict>) -> PyResult<Seen<'py>> {
    let py = fields.py();
    let get = |name| -> PyResult<Bound<'py, PyAny>> {
        Ok(fields
            .get_item(name)?
            .unwrap_or_else(|| py.None().into_bound(py)))
    };
    let options = [
        get(intern!(py, "_escape"))?,
        get(intern!(py, "_allow_harmful_protocols"))?,
        get(intern!(py, "SAFE_PROTOCOLS"))?,
        get(intern!(py, "GOOD_DATA_PROTOCOLS"))?,
    ];
    Ok((options, fields.len()))
}

impl Renderer<'_, '_> {
    /// Renders a token with a Python function.
    pub(super) fn call(&mut self, token: &Token) -> Result<Odd, Stop> {
        let Some(calls) = &self.calls else {
            return Err(Stop::Decline);
        };
        let py = calls.py();
        let method = calls.method(token.kind)?;
        let text = match &token.body {
            Body::Raw(raw) => Some(PyString::new(py, raw).into_any()),
            Body::Children(children) => {
                let start = self.made.len();
                let odd = self.all(children)?;
                let text = self.made.split_off(start);
                Some(match odd {
                    Some(odd) => odd.into_bound(py),
                    None => PyString::new(py, &text).into_any(),
                })
            }
            _ => None,
        };
        self.finish(token, &method, text)
    }

    /// Renders a token whose text is no usual string.
    pub(super) fn call_with(&mut self, token: &Token, text: Py<PyAny>) -> Result<Odd, Stop> {
        let Some(calls) = &self.calls else {
            return Err(Stop::Decline);
        };
        let text = text.into_bound(calls.py());
        let method = calls.method(token.kind)?;
        self.finish(token, &method, Some(text))
    }

    fn finish(
        &mut self,
        token: &Token,
        method: &Bound<'_, PyAny>,
        text: Option<Bound<'_, PyAny>>,
    ) -> Result<Odd, Stop> {
        let py = method.py();
        let attrs = attributes(py, token)?;
        let args = match text {
            Some(text) => PyTuple::new(py, [text])?,
            None => PyTuple::empty(py),
        };
        let result = method.call(args, attrs.as_ref())?;
        if let Some(calls) = &mut self.calls
            && let Some(options) = calls.update()?
        {
            self.options = options;
        }
        if let Ok(text) = result.cast_exact::<PyString>()
            && let Ok(text) = text.to_cow()
        {
            self.made.push_str(&text);
            return Ok(None);
        }
        Ok(Some(result.unbind()))
    }
}

/// `"".join` for results of which some are no usual strings.
pub fn join(count: usize, odd: Vec<Piece>, rest: &str) -> Result<Py<PyAny>, Stop> {
    Python::attach(|py| {
        let list = pieces(py, count, odd, rest)?;
        let empty = PyString::new(py, "");
        Ok(empty.call_method1("join", (list,))?.unbind())
    })
}

/// A list with one string or odd result for each token.
pub fn pieces<'py>(
    py: Python<'py>,
    count: usize,
    odd: Vec<Piece>,
    rest: &str,
) -> PyResult<Bound<'py, PyList>> {
    let empty = PyString::new(py, "").into_any();
    let list = PyList::empty(py);
    for (index, text, found) in odd {
        fill(&list, index, &text, &empty)?;
        list.append(found)?;
    }
    fill(&list, count, rest, &empty)?;
    Ok(list)
}

/// Adds a text in several pieces, so that the list gets a certain length.
fn fill(
    list: &Bound<'_, PyList>,
    length: usize,
    text: &str,
    empty: &Bound<'_, PyAny>,
) -> PyResult<()> {
    if list.len() < length {
        list.append(text)?;
    }
    while list.len() < length {
        list.append(empty)?;
    }
    Ok(())
}
