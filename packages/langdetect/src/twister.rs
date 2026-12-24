//! CPython's Mersenne Twister, for the steps of `random.Random` that detection takes.

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::tables::Maths;

const N: usize = 624;
const M: usize = 397;

/// The generator after `random.Random.seed`, and the number that `gauss` keeps for the next call.
#[pyclass(frozen, module = "oxiport_langdetect._core")]
#[derive(Clone)]
pub struct Twister {
    state: [u32; N],
    index: usize,
    gauss_next: Option<f64>,
}

impl Twister {
    fn at(&self, i: usize) -> u32 {
        self.state.get(i % N).copied().unwrap_or(0)
    }

    fn put(&mut self, i: usize, value: u32) {
        if let Some(slot) = self.state.get_mut(i % N) {
            *slot = value;
        }
    }

    /// The word before `i` mixed into it, as both rounds of the seeding do.
    fn mix(&self, i: usize, factor: u32) -> u32 {
        let before = self.at(i + N - 1);
        self.at(i) ^ (before ^ (before >> 30)).wrapping_mul(factor)
    }

    /// `init_by_array`, which `random.seed` calls with the words of its number.
    pub fn new(key: &[u32]) -> Self {
        let mut twister = Self {
            state: [19_650_218; N],
            index: N,
            gauss_next: None,
        };
        for i in 1..N {
            let before = twister.at(i - 1);
            let word = 1_812_433_253_u32.wrapping_mul(before ^ (before >> 30));
            twister.put(i, word.wrapping_add(i as u32));
        }
        let mut i = 1;
        for (j, &word) in (0..key.len()).zip(key).cycle().take(N.max(key.len())) {
            let mixed = twister.mix(i, 1_664_525).wrapping_add(word);
            twister.put(i, mixed.wrapping_add(j as u32));
            i = twister.step(i);
        }
        for _ in 0..N - 1 {
            let mixed = twister.mix(i, 1_566_083_941);
            twister.put(i, mixed.wrapping_sub(i as u32));
            i = twister.step(i);
        }
        twister.put(0, 0x8000_0000);
        twister
    }

    fn step(&mut self, i: usize) -> usize {
        if i + 1 < N {
            return i + 1;
        }
        self.put(0, self.at(N - 1));
        1
    }

    fn regenerate(&mut self) {
        for i in 0..N {
            let joined = (self.at(i) & 0x8000_0000) | (self.at(i + 1) & 0x7fff_ffff);
            let twist = if joined & 1 == 1 { 0x9908_b0df } else { 0 };
            self.put(i, self.at(i + M) ^ (joined >> 1) ^ twist);
        }
        self.index = 0;
    }

    fn next(&mut self) -> u32 {
        if self.index >= N {
            self.regenerate();
        }
        let mut word = self.at(self.index);
        self.index += 1;
        word ^= word >> 11;
        word ^= (word << 7) & 0x9d2c_5680;
        word ^= (word << 15) & 0xefc6_0000;
        word ^ (word >> 18)
    }

    /// `random.random()`
    fn float(&mut self) -> f64 {
        let (high, low) = (self.next() >> 5, self.next() >> 6);
        (f64::from(high) * 67_108_864.0 + f64::from(low)) * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `random._randbelow(n)`, for `n` from 1 to the largest `u32`.
    pub fn below(&mut self, n: u32) -> u32 {
        let spare = n.leading_zeros().min(31);
        loop {
            let drawn = self.next() >> spare;
            if drawn < n || n == 0 {
                return drawn;
            }
        }
    }

    /// `random.gauss(0.0, 1.0)`
    pub fn gauss(&mut self, py: Python<'_>, maths: &Maths) -> PyResult<f64> {
        if let Some(z) = self.gauss_next.take() {
            return Ok(0.0 + z * 1.0);
        }
        let call = |function: &Py<PyAny>, x: f64| function.call1(py, (x,))?.extract::<f64>(py);
        let angle = self.float() * std::f64::consts::TAU;
        let log = call(&maths.log, 1.0 - self.float())?;
        let radius = call(&maths.sqrt, -2.0 * log)?;
        self.gauss_next = Some(call(&maths.sin, angle)? * radius);
        Ok(0.0 + call(&maths.cos, angle)? * radius * 1.0)
    }
}

#[pymethods]
impl Twister {
    /// What `random.Random.setstate` takes.
    fn state<'py>(&self, py: Python<'py>) -> PyResult<(u32, Bound<'py, PyTuple>, Option<f64>)> {
        let words = self.state.iter().copied().chain([self.index as u32]);
        let words = PyTuple::new(py, words.collect::<Vec<_>>())?;
        Ok((3, words, self.gauss_next))
    }
}
