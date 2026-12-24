//! The two calls that Python makes. `None` means that the Python code has to do the work.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::config::{Config, Context, Outcome, Stop};
use crate::core_rules::process;
use crate::objects::token_list;
use crate::refs::Refs;
use crate::renderer;
use crate::token::Token;

/// Longer text is parsed without the GIL.
const DETACH_FROM: usize = 4000;
/// Deeper nesting is only taken if the Python code would not run out of its stack.
const ASK_FROM: usize = 30;

struct Parsed<'c> {
    tokens: Vec<Token>,
    context: Context<'c>,
}

fn run<'c>(
    src: &Bound<'_, PyString>,
    env: &Bound<'_, PyDict>,
    config: &'c Config,
    inline_mode: bool,
    has_room: &Bound<'_, PyAny>,
) -> Outcome<Parsed<'c>> {
    let py = src.py();
    let text = src.to_cow().map_err(|_| Stop::Decline)?;
    let src: &str = &text;
    let mut context = Context::new(config, Refs::new(env)?);
    let tokens = if src.len() < DETACH_FROM {
        process(src, inline_mode, &mut context)?
    } else {
        py.detach(|| process(src, inline_mode, &mut context))?
    };
    if context.deepest > ASK_FROM && !has_room.call1((context.deepest,))?.is_truthy()? {
        return Err(Stop::Decline);
    }
    Ok(Parsed { tokens, context })
}

fn answer<T>(found: Outcome<T>) -> PyResult<Option<T>> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(Stop::Decline) => Ok(None),
        Err(Stop::Error(error)) => Err(error),
    }
}

/// The flags, `maxNesting`, the rules of the four chains, and the quotes.
type Settings = (u32, i64, u32, u32, u32, u32, Option<[Py<PyString>; 4]>);

fn config(settings: Settings) -> Config {
    let (flags, max_nesting, core, block, inline, post, quotes) = settings;
    Config {
        flags,
        max_nesting,
        core,
        block,
        inline,
        post,
        quotes,
    }
}

#[pyfunction]
pub fn parse<'py>(
    src: &Bound<'py, PyString>,
    env: &Bound<'py, PyDict>,
    settings: Settings,
    inline_mode: bool,
    has_room: &Bound<'py, PyAny>,
    token_class: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyList>>> {
    let config = config(settings);
    let done = run(src, env, &config, inline_mode, has_room).and_then(|parsed| {
        let list = token_list(token_class, parsed.tokens)?;
        parsed.context.refs.commit(src.py())?;
        Ok(list)
    });
    answer(done)
}

#[pyfunction]
pub fn render<'py>(
    src: &Bound<'py, PyString>,
    env: &Bound<'py, PyDict>,
    settings: Settings,
    inline_mode: bool,
    has_room: &Bound<'py, PyAny>,
    lang_prefix: &str,
) -> PyResult<Option<String>> {
    let py = src.py();
    let config = config(settings);
    let done = run(src, env, &config, inline_mode, has_room).and_then(|mut parsed| {
        let tokens = &parsed.tokens;
        let context = &mut parsed.context;
        let html = if src.len()? < DETACH_FROM {
            renderer::render(tokens, lang_prefix, context)?
        } else {
            py.detach(|| renderer::render(tokens, lang_prefix, context))?
        };
        context.refs.commit(py)?;
        Ok(html)
    });
    answer(done)
}
