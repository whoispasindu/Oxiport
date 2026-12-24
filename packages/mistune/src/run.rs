//! Converts a whole document.

use std::cell::Cell;

use pyo3::prelude::*;

use crate::blocks::{Parser, State, Stop};
use crate::env::Env;
use crate::hooks;
use crate::inline::Inline;
use crate::plan::{Hook, Output, Plan, Used};
use crate::render::{Odd, Piece, Renderer};
use crate::token::{Body, Kind, Token};

/// How many conversions may run inside each other before the original code takes over.
const MOST_ACTIVE: usize = 16;

/// A result that is not finished: the pieces so far and the number of the next token.
#[derive(Debug)]
pub struct Rest {
    pub next: usize,
    pub odd: Vec<Piece>,
}

/// A converted document.
#[derive(Debug)]
pub struct Document {
    pub src: String,
    pub tokens: Vec<Token>,
    pub env: Env,
    /// The HTML, or what comes after the last odd piece.
    pub made: String,
    /// The result if it is no usual string.
    pub odd: Odd,
    pub notes: Vec<Token>,
    pub rest: Option<Rest>,
}

thread_local! {
    static ACTIVE: Cell<usize> = const { Cell::new(0) };
}

/// Counts the conversions that run inside each other.
#[derive(Debug)]
pub struct Active;

impl Active {
    /// Nothing if there are too many already.
    pub fn enter() -> Option<Self> {
        let count = ACTIVE.get();
        (count < MOST_ACTIVE).then(|| {
            ACTIVE.set(count + 1);
            Self
        })
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.set(ACTIVE.get().saturating_sub(1));
    }
}

/// The line breaks that `Markdown.parse` wants.
pub fn normalize(text: &str) -> String {
    let mut made = if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        let mut made = String::with_capacity(text.len() + 1);
        made.push_str(text);
        made
    };
    if !made.ends_with('\n') {
        made.push('\n');
    }
    made
}

/// Runs the inline parser for all texts in blocks.
struct Texts<'p> {
    inline: Inline<'p>,
}

impl Texts<'_> {
    /// `Markdown._iter_render` for one token.
    fn fill(&mut self, token: &mut Token) -> Result<(), Stop> {
        match &mut token.body {
            Body::Children(children) => {
                for child in children {
                    self.fill(child)?;
                }
            }
            Body::Text(text) => {
                let is_blank = |letter| matches!(letter, ' ' | '\r' | '\n' | '\t' | '\x0c');
                let children = self.inline.parse(text.trim_matches(is_blank))?;
                token.body = Body::Children(children);
            }
            _ => {}
        }
        Ok(())
    }
}

impl Plan {
    /// `Markdown.parse`. `is_same` says whether the object still does what this plan does.
    pub fn convert(
        &self,
        src: String,
        mut env: Env,
        mut renderer: Renderer<'_, '_>,
        is_same: &dyn Fn() -> PyResult<bool>,
    ) -> Result<Document, Stop> {
        self.mark(Used::Blocks);
        let mut state = State::main(&src);
        Parser::new(self, &mut env).parse(&mut state, &self.rules)?;
        let mut tokens = state.tokens;
        let mut texts = Texts {
            inline: Inline::new(self, &mut env),
        };
        for &hook in &self.hooks {
            match hook {
                Hook::TaskLists => hooks::task_lists(&mut tokens),
                Hook::Toc { min, max } => {
                    let inline = &mut texts.inline;
                    hooks::toc(&mut tokens, &src, (min, max), inline, &mut renderer)?;
                }
            }
        }
        let rest = self.render(&mut tokens, &mut texts, &mut renderer, is_same)?;
        let mut document = Document {
            src,
            tokens,
            env,
            made: renderer.made,
            odd: None,
            notes: Vec::new(),
            rest,
        };
        renderer.made = String::new();
        if document.rest.is_none() {
            for _ in 0..self.notes {
                self.add_notes(&mut document, &mut renderer)?;
            }
        }
        Ok(document)
    }

    /// `Markdown.render_state`. Gives something if Python has to go on.
    fn render(
        &self,
        tokens: &mut [Token],
        texts: &mut Texts<'_>,
        renderer: &mut Renderer<'_, '_>,
        is_same: &dyn Fn() -> PyResult<bool>,
    ) -> Result<Option<Rest>, Stop> {
        let mut odd = Vec::new();
        let count = tokens.len();
        for (index, token) in tokens.iter_mut().enumerate() {
            if has_changed(renderer, is_same)? {
                return Ok(Some(Rest { next: index, odd }));
            }
            texts.fill(token)?;
            if self.output == Output::Html
                && let Some(found) = renderer.token(token)?
            {
                odd.push((index, std::mem::take(&mut renderer.made), found));
            }
        }
        let is_finished = odd.is_empty() && !has_changed(renderer, is_same)?;
        Ok((!is_finished).then_some(Rest { next: count, odd }))
    }

    /// `plugins.footnotes.md_footnotes_hook`.
    fn add_notes(
        &self,
        document: &mut Document,
        renderer: &mut Renderer<'_, '_>,
    ) -> Result<(), Stop> {
        let env = &mut document.env;
        let keys: Vec<String> = env
            .notes
            .items()
            .iter()
            .map(|(key, _)| key.clone())
            .collect();
        if keys.is_empty() {
            return Ok(());
        }
        let mut parser = Parser::new(self, env);
        let items = keys.iter().zip(1..);
        let items = items.map(|(key, index)| parser.footnote_item(key, index));
        let mut token = Token::parent(Kind::Footnotes, items.collect::<Result<_, _>>()?);
        let mut texts = Texts {
            inline: Inline::new(self, env),
        };
        texts.fill(&mut token)?;
        if self.output != Output::Html {
            document.notes.push(token);
            return Ok(());
        }
        let found = renderer.all(std::slice::from_ref(&token))?;
        let text = std::mem::take(&mut renderer.made);
        if found.is_none() && document.odd.is_none() {
            document.made.push_str(&text);
            return Ok(());
        }
        document.odd = Python::attach(|py| -> PyResult<Odd> {
            let before = match document.odd.take() {
                Some(odd) => odd.into_bound(py),
                None => document.made.as_str().into_pyobject(py)?.into_any(),
            };
            let result = match found {
                Some(found) => before.add(found)?,
                None => before.add(text)?,
            };
            Ok(Some(result.unbind()))
        })?;
        Ok(())
    }
}

/// Whether a function that has just run has changed what the plan is about.
fn has_changed(
    renderer: &mut Renderer<'_, '_>,
    is_same: &dyn Fn() -> PyResult<bool>,
) -> PyResult<bool> {
    let was_called = renderer
        .calls
        .as_mut()
        .is_some_and(|calls| calls.was_called());
    Ok(was_called && !is_same()?)
}
