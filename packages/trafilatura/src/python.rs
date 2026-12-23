//! What Python sees: one function that extracts a page.

use pyo3::prelude::*;

use crate::dom::Id;
use crate::markdown::Warning;
use crate::run::{Focus, Options, Run};
use crate::{text, wire};

/// What the caller will use.
#[derive(Clone, Copy)]
struct Wanted {
    trees: bool,
    text: bool,
    formatting: bool,
}

/// A tree as XML, its tail, the places of its empty texts, which XML cannot tell from missing ones, and whether it has
/// HTML elements.
type Tree = (String, Option<String>, Vec<(usize, bool)>, bool);

/// A body: its text, the warnings of its links and its tree.
type Part = (
    Option<String>,
    Vec<(bool, String, Vec<(String, String)>)>,
    Option<Tree>,
);

/// The texts of the body and of the comments, and both parts.
type Found = (String, String, Part, Part);

impl Run<'_> {
    fn part(&mut self, body: Id, wanted: Wanted) -> Part {
        let (text, warnings) = match wanted.text {
            true => self.write_text(body, wanted.formatting),
            false => Default::default(),
        };
        let warnings = warnings.into_iter().map(
            |Warning {
                 no_target,
                 text,
                 attributes,
             }| (no_target, text, attributes),
        );
        let tree = wanted.trees.then(|| self.write_tree(body));
        (wanted.text.then_some(text), warnings.collect(), tree)
    }

    fn write_tree(&self, body: Id) -> Tree {
        if !self.dom.all(body).all(|id| self.has_plain_names(id)) {
            self.fail();
        }
        let nodes = self.dom.all(body).map(|id| self.dom.node(id)).enumerate();
        let empty = nodes.flat_map(|(place, node)| {
            let texts = [(true, &node.text), (false, &node.tail)].into_iter();
            texts
                .filter(|(_, text)| text.as_deref() == Some(""))
                .map(move |(is_text, _)| (place, is_text))
        });
        let tail = self.dom.tail(body).map(str::to_owned);
        (
            wire::write(&self.dom, body),
            tail,
            empty.collect(),
            self.html_bodies.contains(&body),
        )
    }
}

fn run(
    source: &str,
    options: Options,
    wanted: Wanted,
    python: &Py<PyAny>,
) -> PyResult<Option<Found>> {
    let mut run = Run::new(options, python);
    text::take_missed();
    let Some(tree) = wire::read(&mut run.dom, source) else {
        return Ok(None);
    };
    let found = run.extract(tree);
    let body = run.part(found.body.0, wanted);
    let comments = run.part(found.comments.0, wanted);
    match run.take_error() {
        Some(error) => Err(error),
        None if run.has_failed() || text::take_missed() => Ok(None),
        None => Ok(Some((found.body.1, found.comments.1, body, comments))),
    }
}

/// Extract a page that lxml wrote as text, nothing if the original code has to do it.
#[pyfunction]
#[pyo3(signature = (source, python, *, fast, focus, comments, formatting, links, images, tables, deduplicate, min_extracted, url, wanted))]
#[allow(clippy::too_many_arguments)]
fn extract(
    py: Python<'_>,
    source: &str,
    python: Py<PyAny>,
    fast: bool,
    focus: &str,
    comments: bool,
    formatting: bool,
    links: bool,
    images: bool,
    tables: bool,
    deduplicate: bool,
    min_extracted: i64,
    url: Option<String>,
    wanted: (bool, bool, bool),
) -> PyResult<Option<Found>> {
    let focus = match focus {
        "balanced" => Focus::Balanced,
        "precision" => Focus::Precision,
        "recall" => Focus::Recall,
        _ => return Ok(None),
    };
    let wanted = Wanted {
        trees: wanted.0,
        text: wanted.1,
        formatting: wanted.2,
    };
    let options = Options {
        fast,
        focus,
        comments,
        formatting,
        links,
        images,
        tables,
        deduplicate,
        min_extracted,
        url,
    };
    py.detach(|| run(source, options, wanted, &python))
}

/// The compiled core of oxiport-trafilatura.
#[pymodule(gil_used = false)]
pub fn _core(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    module.add_function(wrap_pyfunction!(extract, module)?)
}
