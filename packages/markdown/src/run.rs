//! Runs the steps of a plan as far as Rust knows them.

use std::cell::OnceCell;

use pyo3::prelude::*;

use crate::blocks::Parser;
use crate::doc::Doc;
use crate::fence::{Info, fences};
use crate::html::extract;
use crate::inline::{Delimiters, Inline, Remainder};
use crate::normalize::normalize;
use crate::plan::{Plan, PreStep, Step, TreeStep};
use crate::post;
use crate::serialize::serialize;
use crate::steps::{self, Toc};
use crate::text::{Decline, part, strip};
use crate::tree::Tree;

/// What a conversion has at some point: text in the beginning and at the end, elements in between.
#[derive(Debug)]
pub enum Data {
    Text(String),
    Tree(Tree),
}

/// What the original code goes on from if a later step fails.
#[derive(Debug)]
pub struct Checkpoint {
    pub position: usize,
    pub text: String,
    /// How many blocks of raw HTML there were.
    pub blocks: usize,
}

/// A conversion that is going on.
#[derive(Debug)]
pub struct State {
    pub data: Data,
    pub doc: Doc,
    /// The number of the next step.
    pub position: usize,
    /// The text after the preprocessors, if they ran.
    pub lines: Option<String>,
    /// The elements after their HTML was written.
    pub tree: Option<Tree>,
    /// The number that the last ordered list started with.
    pub start: String,
    pub remainder: Option<Remainder>,
    pub toc: Option<Toc>,
    pub checkpoint: Option<Checkpoint>,
    /// What a Python function raised.
    pub error: OnceCell<PyErr>,
}

/// Runs all steps from the current one up to the first that Rust does not know.
pub fn run(plan: &Plan, state: &mut State) -> Result<(), Decline> {
    let start = state.position;
    while let Some(&step) = plan.steps.get(state.position) {
        if state.position > start && matches!(step, Step::Pre(_) | Step::Blocks) {
            state.checkpoint = checkpoint(state);
        }
        match (step, &mut state.data) {
            (Step::Pre(step), Data::Text(text)) => {
                let text = std::mem::take(text);
                state.data = Data::Text(pre(plan, state, step, text)?);
                keep_lines(plan, state);
            }
            (Step::Blocks, Data::Text(text)) => {
                let mut tree = Tree::new(plan.root.clone());
                let start = std::mem::take(&mut state.start);
                let mut parser = Parser::new(&mut tree, &mut state.doc, &plan.rules, start);
                parser.parse(Tree::ROOT, text)?;
                state.start = parser.start;
                state.data = Data::Tree(tree);
            }
            (Step::Tree(step), Data::Tree(_)) => tree_step(plan, state, step)?,
            (Step::Serialize, Data::Tree(tree)) => {
                let html = serialize(tree, Tree::ROOT, plan.is_xhtml);
                let tree = std::mem::replace(tree, Tree::new(""));
                state.data = Data::Text(if plan.is_stripped {
                    without_root(&html, &plan.root)?
                } else {
                    html
                });
                state.tree = Some(tree);
            }
            (Step::Post(step), Data::Text(text)) => {
                let text = std::mem::take(text);
                state.data = Data::Text(post::run(&[step], &state.doc, text)?);
            }
            _ => return Ok(()),
        }
        state.position += 1;
    }
    Ok(())
}

fn checkpoint(state: &State) -> Option<Checkpoint> {
    let Data::Text(text) = &state.data else {
        return None;
    };
    Some(Checkpoint {
        position: state.position,
        text: text.clone(),
        blocks: state.doc.stash.blocks.len(),
    })
}

/// Remembers the text when no other preprocessor comes.
fn keep_lines(plan: &Plan, state: &mut State) {
    let is_last = !matches!(plan.steps.get(state.position + 1), Some(Step::Pre(_)));
    if let Data::Text(text) = &state.data
        && is_last
    {
        state.lines = Some(text.clone());
    }
}

fn without_root(html: &str, root: &str) -> Result<String, Decline> {
    let start = html.find(&format!("<{root}>")).ok_or(Decline)? + root.len() + 2;
    let end = html.rfind(&format!("</{root}>")).ok_or(Decline)?;
    Ok(strip(part(html, start..end)).to_owned())
}

fn pre(plan: &Plan, state: &mut State, step: PreStep, text: String) -> Result<String, Decline> {
    let State { doc, error, .. } = state;
    match step {
        PreStep::Normalize => Ok(normalize(&text, plan.tab)),
        PreStep::Html { is_extra } => extract(doc, text, is_extra),
        PreStep::Fences => {
            let highlighter = |info: &Info<'_>, code: &str| match *info {
                Info::Attributes(list) => call(
                    plan.callbacks.fence.as_ref(),
                    (code, Some(list), "", None::<&str>),
                    error,
                ),
                Info::Words { language, lines } => call(
                    plan.callbacks.fence.as_ref(),
                    (code, None::<&str>, language, lines),
                    error,
                ),
            };
            fences(doc, text, &plan.fences, &highlighter)
        }
    }
}

fn tree_step(plan: &Plan, state: &mut State, step: TreeStep) -> Result<(), Decline> {
    let Data::Tree(tree) = &mut state.data else {
        return Err(Decline);
    };
    let doc = &mut state.doc;
    match step {
        TreeStep::Inline => {
            let mut delimiters = Delimiters::new(&plan.delimiters, state.remainder.take());
            Inline::new(tree, doc, &plan.patterns, &mut delimiters).run()?;
            if !delimiters.is_clean() {
                return Err(Decline);
            }
            state.remainder = delimiters.remainder;
        }
        TreeStep::Prettify => steps::prettify(tree, doc, Tree::ROOT),
        TreeStep::Unescape => steps::unescape_tree(tree)?,
        TreeStep::Attributes => steps::attributes(tree, doc),
        TreeStep::Notes => {
            state.start =
                steps::add_notes(tree, doc, &plan.rules, std::mem::take(&mut state.start))?
        }
        TreeStep::Reorder => steps::reorder(tree, doc)?,
        TreeStep::Duplicates => steps::duplicates(tree, doc)?,
        TreeStep::Abbreviations => steps::abbreviations(tree, doc)?,
        TreeStep::Highlight => steps::highlight(tree, doc, &|code| {
            call(plan.callbacks.highlight.as_ref(), (code,), &state.error)
        })?,
        TreeStep::Toc => {
            let slug = |name: &str| call(plan.callbacks.slug.as_ref(), (name,), &state.error);
            state.toc = Some(steps::toc(tree, doc, &plan.toc, &plan.post(), &slug)?);
        }
    }
    Ok(())
}

/// Calls a Python function that gives a string, or `None` for something only the original code can do.
fn call<'a, A>(
    function: Option<&Py<PyAny>>,
    arguments: A,
    error: &OnceCell<PyErr>,
) -> Result<String, Decline>
where
    A: for<'py> pyo3::call::PyCallArgs<'py> + 'a,
{
    let function = function.ok_or(Decline)?;
    Python::attach(|py| {
        let found = function.bind(py).call1(arguments).map_err(|raised| {
            error.get_or_init(|| raised);
            Decline
        })?;
        let text: String = found.extract().map_err(|_| Decline)?;
        crate::chars::prepare(py, &text).map_err(|_| Decline)?;
        Ok(text)
    })
}
