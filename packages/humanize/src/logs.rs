//! Which power of a number fits into a value. Python takes logarithms for this, and their rounding differs between
//! computers. So Python answers for the exact powers once, and values that are almost one are left to it.

use pyo3::prelude::*;

use crate::stop::{Outcome, Stop};

const NEARLY: f64 = 1e-12;

/// The powers of a number in rising order, each with the exponent that Python finds for it.
pub struct Powers {
    first: i32,
    steps: Vec<(f64, i32)>,
}

impl Powers {
    /// The powers from 0 to 10, as `log(value, base)` sees them.
    pub fn of_size(py: Python<'_>, base: i32) -> PyResult<Self> {
        let log = py.import("math")?.getattr("log")?;
        let step = |exponent: i32| {
            let power: f64 = base
                .into_pyobject(py)?
                .pow(exponent, py.None())?
                .extract()?;
            Ok((power, log.call1((power, base))?.extract::<f64>()? as i32))
        };
        Ok(Self {
            first: 0,
            steps: (0..=10).map(step).collect::<PyResult<_>>()?,
        })
    }

    /// The powers of ten, as `floor(log10(value))` sees them.
    pub fn of_ten(py: Python<'_>, first: i32, last: i32) -> PyResult<Self> {
        let log = py.import("math")?.getattr("log10")?;
        let step = |exponent: i32| {
            let power: f64 = format!("1e{exponent}").parse().unwrap_or_default();
            Ok((power, log.call1((power,))?.extract::<f64>()?.floor() as i32))
        };
        Ok(Self {
            first,
            steps: (first..=last).map(step).collect::<PyResult<_>>()?,
        })
    }

    /// The power with this exponent.
    pub fn power(&self, exponent: i32) -> Outcome<f64> {
        let index = usize::try_from(exponent - self.first).ok();
        index
            .and_then(|index| self.steps.get(index))
            .map(|&(power, _)| power)
            .ok_or(Stop::LeaveToPython)
    }

    /// The exponent of the largest power that fits. Beyond both ends, it is the one just outside or the last one.
    pub fn exponent(&self, value: f64) -> Outcome<i32> {
        let index = self.steps.partition_point(|&(power, _)| power <= value);
        if let Some(&(next, _)) = self.steps.get(index)
            && value > next * (1.0 - NEARLY)
        {
            return Err(Stop::LeaveToPython);
        }
        let Some(&(power, found)) = index.checked_sub(1).and_then(|index| self.steps.get(index))
        else {
            return Ok(self.first - 1);
        };
        if value == power {
            return Ok(found);
        }
        if value < power * (1.0 + NEARLY) {
            return Err(Stop::LeaveToPython);
        }
        Ok(self.first + index as i32 - 1)
    }
}
