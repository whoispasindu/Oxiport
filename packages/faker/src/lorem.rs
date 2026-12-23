//! The methods of the lorem provider: what each needs unchanged, and what it accepts.

use pyo3::prelude::*;

use crate::engine::{Answer, Engine};
use crate::known::Name;
use crate::numbers::{fits, whole};
use crate::prose::Writer;
use crate::rng::{Draw, Rng};
use crate::words::Pool;

/// The methods every lorem call goes through.
const METHODS: [Name; 3] = [Name::WordsList, Name::RandomChoices, Name::RandomElements];

/// The ways of drawing that lorem goes through.
const DRAWS: [Draw; 3] = [Draw::Choice, Draw::Choices, Draw::Randint];

/// The generator and the word list, if the methods of these names are unchanged too.
fn begin<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    names: &[Name],
    ext_word_list: &Bound<'py, PyAny>,
) -> PyResult<Option<(Rng<'py>, Pool<'py>)>> {
    if !engine.known.globals(provider.py(), &[Name::Distribution])?
        || !engine.known.methods(provider, names)?
    {
        return Ok(None);
    }
    let Some(rng) = engine.rng(provider, &METHODS, &DRAWS)? else {
        return Ok(None);
    };
    Ok(Pool::of(provider, ext_word_list)?.map(|pool| (rng, pool)))
}

fn writer<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    names: &[Name],
    ext_word_list: &Bound<'py, PyAny>,
) -> PyResult<Option<Writer<'py>>> {
    match begin(engine, provider, names, ext_word_list)? {
        Some((rng, words)) => Writer::new(provider, rng, words),
        None => Ok(None),
    }
}

fn amount(value: &Bound<'_, PyAny>, at_least: i64) -> Option<i64> {
    whole(value).filter(|number| *number >= at_least && fits(*number))
}

pub fn words<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    nb: &Bound<'py, PyAny>,
    ext_word_list: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let Some(nb) = amount(nb, 0) else {
        return Ok(None);
    };
    match begin(engine, provider, &[], ext_word_list)? {
        Some((rng, pool)) => Ok(Some(pool.take(&rng, nb as usize)?.into_any())),
        None => Ok(None),
    }
}

pub fn word<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    ext_word_list: &Bound<'py, PyAny>,
) -> Answer<'py> {
    match begin(engine, provider, &[Name::Words], ext_word_list)? {
        Some((rng, pool)) => pool.one(&rng).map(Some),
        None => Ok(None),
    }
}

pub fn sentence<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    nb_words: &Bound<'py, PyAny>,
    variable_nb_words: &Bound<'py, PyAny>,
    ext_word_list: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let (Some(count), Ok(variable)) = (amount(nb_words, 1), variable_nb_words.extract::<bool>())
    else {
        return Ok(None);
    };
    let names = [Name::Words, Name::Randomize];
    match writer(engine, provider, &names, ext_word_list)? {
        Some(writer) => writer.sentence(count, variable).map(Some),
        None => Ok(None),
    }
}

pub fn sentences<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    nb: &Bound<'py, PyAny>,
    ext_word_list: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let Some(nb) = amount(nb, 0) else {
        return Ok(None);
    };
    let names = [Name::Sentence, Name::Words, Name::Randomize];
    match writer(engine, provider, &names, ext_word_list)? {
        Some(writer) => Ok(Some(writer.sentences(nb)?.into_any())),
        None => Ok(None),
    }
}

pub fn paragraph<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    nb_sentences: &Bound<'py, PyAny>,
    variable_nb_sentences: &Bound<'py, PyAny>,
    ext_word_list: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let flag = variable_nb_sentences.extract::<bool>();
    let (Some(count), Ok(variable)) = (amount(nb_sentences, 1), flag) else {
        return Ok(None);
    };
    let names = [
        Name::Sentences,
        Name::Sentence,
        Name::Words,
        Name::Randomize,
    ];
    match writer(engine, provider, &names, ext_word_list)? {
        Some(writer) => writer.paragraph(count, variable).map(Some),
        None => Ok(None),
    }
}

pub fn text<'py>(
    engine: &Engine,
    provider: &Bound<'py, PyAny>,
    max_nb_chars: &Bound<'py, PyAny>,
    ext_word_list: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let Some(limit) = amount(max_nb_chars, 5) else {
        return Ok(None);
    };
    let names = [
        Name::Word,
        Name::Words,
        Name::Sentence,
        Name::Sentences,
        Name::Paragraph,
        Name::Randomize,
    ];
    match writer(engine, provider, &names, ext_word_list)? {
        Some(writer) => writer.text(limit).map(Some),
        None => Ok(None),
    }
}
