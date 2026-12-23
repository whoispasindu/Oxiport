//! `Generator.parse`: filling in the `{{tokens}}` of a pattern.

use std::cell::Cell;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::elements;
use crate::engine::{Answer, Engine};
use crate::known::Name;
use crate::marks::{self, plain};
use crate::rng::{Draw, Rng};
use crate::shapes::{Finish, Shape};
use crate::words::{own, stored};

/// How deep patterns go into each other before Python takes over, which counts its own depth.
const DEEPEST: usize = 16;

/// The methods of the generator that `parse` goes through.
const GENERATOR: [Name; 5] = [
    Name::Random,
    Name::Parse,
    Name::Format,
    Name::GetFormatter,
    Name::FormatToken,
];

/// The methods of a provider that a shape goes through.
const ELEMENT: [Name; 2] = [Name::RandomElement, Name::RandomElements];

const DRAWS: [Draw; 3] = [Draw::Choice, Draw::Choices, Draw::Randint];

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Counts how many patterns are being filled in on this thread.
struct Level;

impl Level {
    fn enter() -> Option<Self> {
        let depth = DEPTH.get();
        (depth < DEEPEST).then(|| {
            DEPTH.set(depth + 1);
            Level
        })
    }
}

impl Drop for Level {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get().saturating_sub(1));
    }
}

/// The parts of a pattern: text and the names of tokens in turn, beginning and ending with text.
/// `None` for a pattern without tokens, or with anything but plain names in them.
fn split(pattern: &str) -> Option<Vec<&str>> {
    let mut parts = pattern.split("{{");
    let mut found = vec![parts.next()?];
    for part in parts {
        let (token, text) = part.split_once("}}")?;
        let name = token.trim_matches(' ');
        let is_name =
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !is_name {
            return None;
        }
        found.extend([name, text]);
    }
    (found.len() > 1).then_some(found)
}

/// A generator whose patterns are being filled in.
struct Filler<'a, 'py> {
    engine: &'a Engine,
    generator: &'a Bound<'py, PyAny>,
    /// Checked again after every call to Python, which may have changed anything.
    rng: Option<Rng<'py>>,
}

impl<'py> Filler<'_, 'py> {
    fn check(&mut self) -> PyResult<bool> {
        if self.rng.is_none() {
            let py = self.generator.py();
            if self
                .engine
                .known
                .globals(py, &[Name::Distribution, Name::Token])?
            {
                self.rng = self.engine.source(self.generator, &GENERATOR, &DRAWS)?;
            }
        }
        Ok(self.rng.is_some())
    }

    fn call(
        &mut self,
        object: &Bound<'py, PyAny>,
        method: &Bound<'py, PyString>,
        argument: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.rng = None;
        object.call_method1(method, (argument,))
    }

    /// `parse`, or `None` before anything is drawn if Python has to do it.
    fn fill(&mut self, pattern: &Bound<'py, PyAny>) -> Answer<'py> {
        let py = pattern.py();
        let Some(text) = plain(pattern) else {
            return Ok(None);
        };
        let (Some(parts), Some(_level)) = (split(&text), Level::enter()) else {
            return Ok(None);
        };
        if !self.check()? {
            return Ok(None);
        }
        let pieces = PyList::empty(py);
        for (index, part) in parts.into_iter().enumerate() {
            if index % 2 == 1 {
                let value = self.value(part)?;
                pieces.append(self.text_of(value)?)?;
            } else if !part.is_empty() {
                pieces.append(part)?;
            }
        }
        let joined = intern!(py, "").call_method1(intern!(py, "join"), (pieces,))?;
        Ok(Some(joined))
    }

    /// `"".join(str(value))`.
    fn text_of(&mut self, value: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        if value.is_exact_instance_of::<PyString>() {
            return Ok(value);
        }
        self.rng = None;
        let text = value.str()?.into_any();
        if text.is_exact_instance_of::<PyString>() {
            return Ok(text);
        }
        let py = text.py();
        intern!(py, "").call_method1(intern!(py, "join"), (text,))
    }

    /// What the method of this name gives.
    fn value(&mut self, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let py = self.generator.py();
        let name = PyString::new(py, name);
        if self.check()?
            && let Some(method) = own(self.generator, &name)?
        {
            if let Some((provider, shape)) = self.engine.shapes.of(&method)?
                && self.is_ordinary(&provider, &shape)?
                && let Some(elements) = stored(&provider, shape.source.bind(py))?
            {
                return self.shaped(&provider, &shape, elements);
            }
            self.rng = None;
            return method.call0();
        }
        self.call(self.generator, intern!(py, "format"), &name)
    }

    fn is_ordinary(&self, provider: &Bound<'py, PyAny>, shape: &Shape) -> PyResult<bool> {
        let known = &self.engine.known;
        let generator = intern!(provider.py(), "generator");
        Ok(known.methods(provider, &ELEMENT)?
            && (!shape.finish.contains(&Finish::Numerify)
                || known.methods(provider, &[Name::Numerify])?)
            && (!shape.finish.contains(&Finish::Bothify)
                || known.methods(provider, &[Name::Bothify])?)
            && own(provider, generator)?.is_some_and(|found| found.is(self.generator)))
    }

    /// What a method of a known shape gives.
    fn shaped(
        &mut self,
        provider: &Bound<'py, PyAny>,
        shape: &Shape,
        elements: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = provider.py();
        let methods = shape.finish.iter().map(|finish| match finish {
            Finish::Parse => self.generator.getattr(intern!(py, "parse")),
            Finish::Numerify => provider.getattr(intern!(py, "numerify")),
            Finish::Bothify => provider.getattr(intern!(py, "bothify")),
        });
        let methods = methods.collect::<PyResult<Vec<_>>>()?;
        let drawn = match &self.rng {
            Some(rng) => elements::draw(rng, provider, &elements)?,
            None => None,
        };
        let mut value = match drawn {
            Some(value) => value,
            None => self.call(provider, intern!(py, "random_element"), &elements)?,
        };
        for (finish, method) in shape.finish.iter().zip(methods) {
            value = match self.finish(provider, *finish, &value)? {
                Some(value) => value,
                None => {
                    self.rng = None;
                    method.call1((value,))?
                }
            };
        }
        Ok(value)
    }

    fn finish(
        &mut self,
        provider: &Bound<'py, PyAny>,
        finish: Finish,
        value: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        let used: &[Name] = match finish {
            Finish::Parse => return self.fill(value),
            Finish::Numerify => &marks::DIGIT_METHODS,
            Finish::Bothify => &marks::BOTHIFY_METHODS,
        };
        if !self.engine.known.methods(provider, used)? {
            return Ok(None);
        }
        let (Some(rng), Some(text)) = (&self.rng, plain(value)) else {
            return Ok(None);
        };
        let mut text = marks::digits(rng, &text)?;
        if finish == Finish::Bothify {
            text = marks::letters(rng, &text, '?', marks::ASCII_LETTERS)?;
        }
        Ok(Some(PyString::new(value.py(), &text).into_any()))
    }
}

/// `Generator.parse`.
pub fn parse<'py>(
    engine: &Engine,
    generator: &Bound<'py, PyAny>,
    pattern: &Bound<'py, PyAny>,
) -> Answer<'py> {
    let mut filler = Filler {
        engine,
        generator,
        rng: None,
    };
    filler.fill(pattern)
}
