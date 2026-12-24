//! The random trials of `Detector._detect_block`.

use pyo3::prelude::*;

use crate::model::Model;
use crate::tables::Tables;
use crate::twister::Twister;

const ALPHA_WIDTH: f64 = 0.05;
const ITERATION_LIMIT: u32 = 1000;
const CONV_THRESHOLD: f64 = 0.99999;
const BASE_FREQ: f64 = 10000.0;

/// From this many trials on, other threads may run in between.
const MANY_TRIALS: u32 = 50;

/// The settings of a detector.
#[derive(FromPyObject)]
pub struct Settings(f64, u32, usize, Option<Vec<f64>>);

/// `sum(values)` as the running Python does it.
fn sum(values: &[f64], is_compensated: bool) -> f64 {
    let mut values = values.iter();
    let mut total = 0.0 + values.next().copied().unwrap_or(0.0);
    let mut lost = 0.0;
    for &value in values {
        let next = total + value;
        lost += if total.abs() >= value.abs() {
            (total - next) + value
        } else {
            (value - next) + total
        };
        total = next;
    }
    if is_compensated && lost != 0.0 && lost.is_finite() {
        total += lost;
    }
    total
}

/// `Detector._normalize_prob`. `None` where the original divides by zero.
fn normalize(probabilities: &mut [f64], is_compensated: bool) -> Option<f64> {
    let total = sum(probabilities, is_compensated);
    if total == 0.0 {
        return None;
    }
    let mut highest = 0.0;
    for probability in probabilities {
        *probability /= total;
        if highest < *probability {
            highest = *probability;
        }
    }
    Some(highest)
}

/// One trial: n-grams drawn at random change the probabilities until one language stands out.
fn trial(
    model: &Model,
    words: &[u32],
    weight: f64,
    is_compensated: bool,
    probabilities: &mut [f64],
    twister: &mut Twister,
) -> Option<()> {
    let count = u32::try_from(words.len()).ok()?;
    let mut row = vec![0.0; probabilities.len()];
    for i in 0..=ITERATION_LIMIT {
        let word = *words.get(twister.below(count) as usize)?;
        model.fill(word, weight, &mut row);
        for (probability, factor) in probabilities.iter_mut().zip(&row) {
            *probability *= factor;
        }
        if i % 5 == 0
            && (normalize(probabilities, is_compensated)? > CONV_THRESHOLD || i == ITERATION_LIMIT)
        {
            break;
        }
    }
    Some(())
}

/// The mean of all trials. `None` if the original code has to do the work.
pub fn run(
    py: Python<'_>,
    tables: &Tables,
    model: &Model,
    words: &[u32],
    settings: &Settings,
    twister: &mut Twister,
    is_long: bool,
) -> PyResult<Option<Vec<f64>>> {
    let &Settings(base_alpha, trials, size, ref prior) = settings;
    let mut mean = vec![0.0; size];
    let is_slow = is_long || trials > MANY_TRIALS;
    for _ in 0..trials {
        py.check_signals()?;
        let mut probabilities = match prior {
            Some(prior) => prior.clone(),
            None => vec![1.0 / size as f64; size],
        };
        let alpha = base_alpha + twister.gauss(py, &tables.maths)? * ALPHA_WIDTH;
        let (weight, compensated) = (alpha / BASE_FREQ, tables.is_compensated);
        let mut work = || {
            trial(
                model,
                words,
                weight,
                compensated,
                &mut probabilities,
                twister,
            )
        };
        let done = if is_slow { py.detach(work) } else { work() };
        if done.is_none() {
            return Ok(None);
        }
        for (total, probability) in mean.iter_mut().zip(&probabilities) {
            *total += probability / f64::from(trials);
        }
    }
    Ok(Some(mean))
}

#[cfg(test)]
mod tests {
    use super::sum;

    #[test]
    fn adds_like_both_kinds_of_python() {
        let values = [1.0, 1e100, 1.0, -1e100];
        assert_eq!(sum(&values, true), 2.0);
        assert_eq!(sum(&values, false), 0.0);
    }
}
