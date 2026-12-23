//! The table of public suffixes.

use std::borrow::Cow;
use std::collections::HashMap;

use pyo3::exceptions::{PyIndexError, PyUnicodeError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyFrozenSet, PyString};

use crate::punycode;

const PUNY: &str = "xn--";

/// The parts of the suffixes as a tree, from right to left.
#[pyclass(frozen, module = "oxiport_tldextract._core")]
pub struct Suffixes {
    nodes: Vec<Node>,
    decoder: PyOnceLock<Decoder>,
}

#[derive(Default)]
struct Node {
    children: HashMap<Box<str>, Child>,
    /// Whether Python has to find the children with names in ASCII code.
    is_odd: bool,
    is_public: bool,
    ends_public: bool,
    ends: bool,
    is_private: bool,
}

/// The library `idna`, and its function `decode` when it was first used.
struct Decoder {
    library: Py<PyAny>,
    decode: Py<PyAny>,
}

struct Child {
    node: usize,
    /// For a name in ASCII: the name that it stands for, and whether Python agrees.
    decoded: Option<(Box<str>, PyOnceLock<bool>)>,
}

/// Where the suffixes of a host start.
pub struct Found {
    /// The start of the public suffix. It is after the end of the host if the suffix is empty.
    pub public: usize,
    /// The start of the suffix that a registry manages.
    pub registry: usize,
    pub is_private: bool,
}

/// Why there is no answer.
pub enum Stop {
    LeaveToPython,
    Raise(PyErr),
}

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raise(error)
    }
}

/// Builds the table, or gives nothing if a suffix is not ordinary text.
#[pyfunction]
pub fn suffixes(
    public: &Bound<'_, PyFrozenSet>,
    private: &Bound<'_, PyFrozenSet>,
) -> Option<Suffixes> {
    let mut table = Suffixes {
        nodes: vec![Node {
            is_public: true,
            ..Node::default()
        }],
        decoder: PyOnceLock::new(),
    };
    for suffix in public {
        table.add(&suffix, false)?;
    }
    for suffix in private {
        table.add(&suffix, true)?;
    }
    Some(table)
}

impl Suffixes {
    fn add(&mut self, suffix: &Bound<'_, PyAny>, is_private: bool) -> Option<()> {
        let suffix = suffix.cast_exact::<PyString>().ok()?.to_cow().ok()?;
        let mut at = 0;
        for label in suffix.rsplit('.') {
            at = self.child(at, label);
            self.nodes[at].is_public |= !is_private;
        }
        let node = &mut self.nodes[at];
        node.ends = true;
        node.ends_public |= !is_private;
        node.is_private = is_private;
        Some(())
    }

    fn child(&mut self, at: usize, label: &str) -> usize {
        if let Some(child) = self.nodes[at].children.get(label)
            && child.decoded.is_none()
        {
            return child.node;
        }
        let new = self.nodes.len();
        self.nodes.push(Node::default());
        let parent = &mut self.nodes[at];
        let name = label.strip_prefix('!').unwrap_or(label);
        parent.is_odd |= name.starts_with(PUNY) || (name.len() < label.len() && !name.is_ascii());
        let ascii = if label.is_ascii() {
            None
        } else {
            punycode::encode(label)
        };
        parent.is_odd |= ascii.is_none() && !label.is_ascii();
        let mut insert =
            |key: Box<str>, decoded| parent.children.insert(key, Child { node: new, decoded });
        if let Some(ascii) = ascii {
            insert(ascii.into(), Some((label.into(), PyOnceLock::new())));
        }
        insert(label.into(), None);
        new
    }

    /// Finds the longest suffix of a host.
    pub fn find(
        &self,
        py: Python<'_>,
        host: &str,
        with_private: bool,
    ) -> Result<Option<Found>, Stop> {
        let end = host.len() + 1;
        let mut node = &self.nodes[0];
        let mut found = Found {
            public: end,
            registry: end,
            is_private: false,
        };
        let mut start = end;
        for label in host.rsplit('.') {
            let label = lower(py, label)?;
            if let Some(child) = self.step(py, node, &label, with_private)? {
                node = child;
                start -= label_length(host, start) + 1;
                if if with_private {
                    node.ends
                } else {
                    node.ends_public
                } {
                    found.public = start;
                    found.is_private = with_private && node.is_private;
                    if !found.is_private {
                        found.registry = start;
                    }
                }
                continue;
            }
            let Some(wildcard) = self.step(py, node, "*", with_private)? else {
                break;
            };
            let is_exception = self
                .step(py, node, &format!("!{label}"), with_private)?
                .is_some();
            if !is_exception {
                start -= label_length(host, start) + 1;
            }
            found.public = start;
            found.is_private = with_private && wildcard.is_private;
            return Ok(Some(found));
        }
        Ok((found.public < end).then_some(found))
    }

    fn step<'a>(
        &'a self,
        py: Python<'_>,
        node: &'a Node,
        label: &str,
        with_private: bool,
    ) -> Result<Option<&'a Node>, Stop> {
        if label.starts_with(PUNY) {
            let is_odd = node.is_odd || !label.is_ascii() || label.ends_with('-');
            if is_odd || self.is_decoder_replaced(py)? {
                return Err(Stop::LeaveToPython);
            }
        }
        let Some(child) = node.children.get(label) else {
            return Ok(None);
        };
        let found = &self.nodes[child.node];
        let is_ours = (with_private || found.is_public) && self.is_valid(py, label, child)?;
        Ok(is_ours.then_some(found))
    }

    fn is_valid(&self, py: Python<'_>, label: &str, child: &Child) -> Result<bool, Stop> {
        let Some((name, known)) = &child.decoded else {
            return Ok(true);
        };
        if let Some(is_valid) = known.get(py) {
            return Ok(*is_valid);
        }
        let is_valid = self.decodes_to(py, label, name)?;
        Ok(*known.get_or_init(py, || is_valid))
    }

    fn decodes_to(&self, py: Python<'_>, label: &str, name: &str) -> Result<bool, Stop> {
        match self.decoder(py)?.decode.bind(py).call1((label,)) {
            Ok(decoded) => Ok(decoded.eq(name)?),
            Err(error) if is_caught_by_the_original(py, &error) => Err(Stop::LeaveToPython),
            Err(error) => Err(error.into()),
        }
    }

    fn decoder(&self, py: Python<'_>) -> PyResult<&Decoder> {
        if let Some(decoder) = self.decoder.get(py) {
            return Ok(decoder);
        }
        let library = py.import(intern!(py, "idna"))?.into_any();
        let decoder = Decoder {
            decode: library.getattr(intern!(py, "decode"))?.unbind(),
            library: library.unbind(),
        };
        Ok(self.decoder.get_or_init(py, || decoder))
    }

    fn is_decoder_replaced(&self, py: Python<'_>) -> PyResult<bool> {
        let decoder = self.decoder(py)?;
        let decode = decoder.library.bind(py).getattr(intern!(py, "decode"))?;
        Ok(!decode.is(&decoder.decode))
    }
}

fn is_caught_by_the_original(py: Python<'_>, error: &PyErr) -> bool {
    error.is_instance_of::<PyUnicodeError>(py) || error.is_instance_of::<PyIndexError>(py)
}

/// The length of the part of the host that ends before `end`, which is one after a dot or the end.
fn label_length(host: &str, end: usize) -> usize {
    let before = &host[..end - 1];
    before.len() - before.rfind('.').map_or(0, |dot| dot + 1)
}

fn lower<'a>(py: Python<'_>, label: &'a str) -> PyResult<Cow<'a, str>> {
    if !label.is_ascii() {
        let lowered = PyString::new(py, label).call_method0(intern!(py, "lower"))?;
        return Ok(Cow::Owned(lowered.extract()?));
    }
    if label.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Ok(Cow::Owned(label.to_ascii_lowercase()));
    }
    Ok(Cow::Borrowed(label))
}
