//! CPython's own drawing steps, on a `random.Random` that nothing has changed.

use std::cell::Cell;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyType};

/// A way of drawing, named after the method of `random.Random` it repeats.
#[derive(Clone, Copy)]
pub enum Draw {
    Choice,
    Choices,
    Randint,
}

const METHODS: [&str; 7] = [
    "random",
    "getrandbits",
    "_randbelow",
    "choice",
    "choices",
    "randint",
    "randrange",
];

impl Draw {
    /// The positions in `METHODS` of what this way of drawing goes through.
    fn needs(self) -> &'static [usize] {
        match self {
            Draw::Choice => &[3, 2, 1],
            Draw::Choices => &[4, 0],
            Draw::Randint => &[5, 6, 2, 1],
        }
    }
}

/// The original `random.Random` class and its methods.
pub struct Originals {
    class: Py<PyType>,
    methods: Vec<(Py<PyString>, Py<PyAny>)>,
    breathe: Py<PyAny>,
}

impl Originals {
    /// `breathe` is an empty Python function. Python lets other threads run when it is called.
    pub fn new(breathe: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = breathe.py();
        let class = py
            .import("random")?
            .getattr("Random")?
            .cast_into::<PyType>()?;
        let methods = METHODS
            .iter()
            .map(|name| {
                let value = class.getattr(*name)?;
                Ok((PyString::intern(py, name).unbind(), value.unbind()))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            class: class.unbind(),
            methods,
            breathe: breathe.clone().unbind(),
        })
    }

    /// The generator of numbers, if every way of drawing asked for is still the original one.
    pub fn accept<'py>(
        &self,
        random: &Bound<'py, PyAny>,
        draws: &[Draw],
    ) -> PyResult<Option<Rng<'py>>> {
        let py = random.py();
        let class = self.class.bind(py);
        if !random.get_type().is(class) {
            return Ok(None);
        }
        let own = random.getattr(intern!(py, "__dict__"))?;
        let Ok(own) = own.cast::<PyDict>() else {
            return Ok(None);
        };
        if own.len() != 1 || !own.contains(intern!(py, "gauss_next"))? {
            return Ok(None);
        }
        for index in draws.iter().flat_map(|draw| draw.needs()) {
            let Some((name, value)) = self.methods.get(*index) else {
                return Ok(None);
            };
            if !class.getattr(name.bind(py))?.is(value) {
                return Ok(None);
            }
        }
        Ok(Some(Rng {
            random: random.clone(),
            breathe: self.breathe.bind(py).clone(),
            draws: Cell::new(0),
        }))
    }
}

/// An accepted `random.Random`.
pub struct Rng<'py> {
    random: Bound<'py, PyAny>,
    breathe: Bound<'py, PyAny>,
    draws: Cell<u32>,
}

impl<'py> Rng<'py> {
    pub fn py(&self) -> Python<'py> {
        self.random.py()
    }

    /// Let other threads run now and then. Releasing the lock here instead would restart the time they wait before they
    /// ask for it.
    fn pause(&self) -> PyResult<()> {
        const EVERY: u32 = 4096;
        self.draws.set((self.draws.get() + 1) % EVERY);
        if self.draws.get() == 0 {
            self.breathe.call0()?;
        }
        Ok(())
    }

    /// `random.random()`.
    pub fn float(&self) -> PyResult<f64> {
        self.pause()?;
        self.random
            .call_method0(intern!(self.py(), "random"))?
            .extract()
    }

    /// `random._randbelow(n)` for a positive `n`.
    pub fn below(&self, n: u64) -> PyResult<u64> {
        self.pause()?;
        let bits = u64::BITS - n.leading_zeros();
        loop {
            let drawn: u64 = self
                .random
                .call_method1(intern!(self.py(), "getrandbits"), (bits,))?
                .extract()?;
            if drawn < n {
                return Ok(drawn);
            }
            self.py().check_signals()?;
        }
    }

    /// The position `random.choice` takes in a sequence of `n` items.
    pub fn choice_index(&self, n: usize) -> PyResult<usize> {
        Ok(self.below(n as u64)? as usize)
    }

    /// The position `random.choices` takes in a sequence of `n` items without weights.
    pub fn choices_index(&self, n: usize) -> PyResult<usize> {
        Ok((self.float()? * n as f64).floor() as usize)
    }

    /// `random.randint(low, high)` for `low <= high`.
    pub fn between(&self, low: i64, high: i64) -> PyResult<i64> {
        let drawn = self.below(high.abs_diff(low) + 1)?;
        Ok(low.wrapping_add(drawn as i64))
    }
}
