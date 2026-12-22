//! Rust core of `oxiport-inflect`.

pub mod adjective;
pub mod article;
pub mod comparison;
pub mod compound;
pub mod engine;
mod home;
pub mod numbers;
pub mod ordinals;
pub mod plurals;
pub mod recase;
pub mod singular;
mod state;
pub mod table;
pub mod tables;
pub mod verb;
pub mod word;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyString, PyType};

use crate::comparison::Kind;
use crate::engine::{Answer, Count, Engine};
use crate::state::{Calls, Need, NumberArgs, ParsedCount};

fn or_false(py: Python<'_>, answer: Answer<Option<impl AsRef<str>>>) -> Option<Py<PyAny>> {
    Some(match answer.ok()? {
        Some(text) => PyString::new(py, text.as_ref()).into_any().unbind(),
        None => PyBool::new(py, false).to_owned().into_any().unbind(),
    })
}

fn run_plural(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
    need: Need,
    call: impl FnOnce(&Engine, &str, Count, bool) -> Answer<String>,
) -> Option<String> {
    let text = state::plain_text(text)?;
    let (eng, _) = state::load(engine, need)?;
    let count = ParsedCount::parse(count, &eng)?;
    call(&eng, &text, count.kind, count.zero).ok()
}

fn run_compare(
    engine: &Bound<'_, PyAny>,
    word1: &Bound<'_, PyAny>,
    word2: &Bound<'_, PyAny>,
    need: Need,
    kind: Kind,
) -> Option<Py<PyAny>> {
    let first = state::plain_text(word1)?;
    let second = state::plain_text(word2)?;
    let (eng, persistent) = state::load(engine, need)?;
    if persistent.as_ref().and_then(|n| n.extract::<i64>().ok()) == Some(0) {
        return None;
    }
    or_false(engine.py(), eng.compare(&first, &second, kind))
}

#[pyfunction]
fn register(class: &Bound<'_, PyType>) -> PyResult<()> {
    state::register(class)
}

#[pyfunction]
fn use_original() {
    state::use_original();
}

#[pyfunction]
fn plural(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
) -> Option<String> {
    run_plural(engine, text, count, state::PLURAL, Engine::plural)
}

#[pyfunction]
fn plural_noun(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
) -> Option<String> {
    run_plural(engine, text, count, state::NOUN, |eng, text, count, _| {
        eng.plural_noun(text, count)
    })
}

#[pyfunction]
fn plural_verb(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
) -> Option<String> {
    run_plural(engine, text, count, state::VERB, Engine::plural_verb)
}

#[pyfunction]
fn plural_adj(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
) -> Option<String> {
    run_plural(engine, text, count, state::ADJ, |eng, text, count, _| {
        eng.plural_adj(text, count)
    })
}

#[pyfunction]
fn compare(
    engine: &Bound<'_, PyAny>,
    word1: &Bound<'_, PyAny>,
    word2: &Bound<'_, PyAny>,
) -> Option<Py<PyAny>> {
    run_compare(engine, word1, word2, state::PLURAL, Kind::Any)
}

#[pyfunction]
fn compare_nouns(
    engine: &Bound<'_, PyAny>,
    word1: &Bound<'_, PyAny>,
    word2: &Bound<'_, PyAny>,
) -> Option<Py<PyAny>> {
    run_compare(engine, word1, word2, state::NOUN, Kind::Noun)
}

#[pyfunction]
fn compare_verbs(
    engine: &Bound<'_, PyAny>,
    word1: &Bound<'_, PyAny>,
    word2: &Bound<'_, PyAny>,
) -> Option<Py<PyAny>> {
    run_compare(engine, word1, word2, state::VERB, Kind::Verb)
}

#[pyfunction]
fn compare_adjs(
    engine: &Bound<'_, PyAny>,
    word1: &Bound<'_, PyAny>,
    word2: &Bound<'_, PyAny>,
) -> Option<Py<PyAny>> {
    run_compare(engine, word1, word2, state::ADJ, Kind::Adjective)
}

#[pyfunction]
fn singular_noun(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
    gender: &Bound<'_, PyAny>,
) -> Option<Py<PyAny>> {
    let text = state::plain_text(text)?;
    let (eng, _) = state::load(engine, state::SINGULAR)?;
    let count = ParsedCount::parse(count, &eng)?;
    let gender = if gender.is_none() {
        ""
    } else {
        state::read_gender(gender)?
    };
    or_false(engine.py(), eng.singular_noun(&text, count.kind, gender))
}

#[pyfunction]
fn a(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
) -> Option<String> {
    let text = state::plain_text(text)?;
    let (eng, _) = state::load(engine, state::ARTICLE)?;
    let count_kind = ParsedCount::parse(count, &eng)?.kind;
    let shown = if count_kind == Count::One {
        String::new()
    } else {
        state::str_plain(count)?
    };
    eng.article(&text, count_kind, &shown).ok()
}

#[pyfunction]
fn no(
    engine: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    count: &Bound<'_, PyAny>,
) -> Option<String> {
    let text = state::plain_text(text)?;
    if text.trim().is_empty() {
        return None;
    }
    let (eng, persistent) = state::load(engine, state::PLURAL)?;
    let (parsed, shown) = ParsedCount::parse_no(count, persistent.as_ref(), eng.modes.zero)?;
    eng.no(&text, parsed.kind, parsed.zero, &shown).ok()
}

#[pyfunction]
fn present_participle(engine: &Bound<'_, PyAny>, word: &Bound<'_, PyAny>) -> Option<String> {
    let word = state::plain_text(word)?;
    let (eng, _) = state::load(engine, state::VERB)?;
    eng.present_participle(&word).ok()
}

#[pyfunction]
fn ordinal(engine: &Bound<'_, PyAny>, num: &Bound<'_, PyAny>) -> Option<String> {
    state::engine_dict(engine, Calls::Nothing)?;
    let (shown, whole) = state::ordinal_text(num)?;
    ordinals::ordinal(&shown, whole).ok()
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn number_to_words(
    engine: &Bound<'_, PyAny>,
    num: &Bound<'_, PyAny>,
    wantlist: &Bound<'_, PyAny>,
    group: &Bound<'_, PyAny>,
    comma: &Bound<'_, PyAny>,
    andword: &Bound<'_, PyAny>,
    zero: &Bound<'_, PyAny>,
    one: &Bound<'_, PyAny>,
    decimal: &Bound<'_, PyAny>,
    threshold: &Bound<'_, PyAny>,
) -> Option<Py<PyAny>> {
    let py = engine.py();
    let dict = state::engine_dict(engine, Calls::Nothing)?;
    let args = NumberArgs::parse(
        num, wantlist, group, comma, andword, zero, one, decimal, threshold,
    )?;
    if args.over_threshold {
        state::remember_number(&dict, andword, zero, one, None).ok()?;
        let formatted = numbers::threshold(&args.shown, &args.comma);
        return Some(PyString::new(py, &formatted).into_any().unbind());
    }
    let style = args.style();
    let parts = numbers::number_to_words(&args.shown, &style).ok()?;
    let mill_count = numbers::mill_count(&args.shown, &style);
    state::remember_number(&dict, andword, zero, one, mill_count).ok()?;
    if args.wantlist {
        Some(PyList::new(py, parts).ok()?.into_any().unbind())
    } else {
        Some(
            PyString::new(py, &numbers::join_words(&parts, &style))
                .into_any()
                .unbind(),
        )
    }
}

#[pyfunction]
fn number_to_currency(
    engine: &Bound<'_, PyAny>,
    num: &Bound<'_, PyAny>,
    andword: &Bound<'_, PyAny>,
) -> Option<String> {
    let dict = state::engine_dict(engine, Calls::Numbers)?;
    let (shown, _) = state::number_text(num)?;
    let word = state::plain_str(andword)?;
    let (text, mill_count) = numbers::currency(&shown, &word).ok()?;
    let py = engine.py();
    let (zero, one) = (intern!(py, "zero"), intern!(py, "one"));
    state::remember_number(&dict, andword, zero, one, mill_count).ok()?;
    Some(text)
}

#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::home::is_home;
    #[pymodule_export]
    use super::{
        a, compare, compare_adjs, compare_nouns, compare_verbs, no, number_to_currency,
        number_to_words, ordinal, plural, plural_adj, plural_noun, plural_verb, present_participle,
        register, singular_noun, use_original,
    };

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
