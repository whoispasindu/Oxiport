//! Remembers where the last walk had to stop, so that the original code does not ask for the same again.
//!
//! The Rust code uses this only to say that it knows less. An old or wrong entry can not change a result.

use std::collections::HashMap;
use std::sync::Mutex;

use pyo3::prelude::*;
use pyo3::types::PyDict;

/// The most entries that a walk collects.
const LIMIT: usize = 512;

type Key = (usize, usize);

fn key(schema: &Bound<'_, PyDict>, instance: &Bound<'_, PyAny>) -> Key {
    (schema.as_ptr() as usize, instance.as_ptr() as usize)
}

/// The entries of one walk.
#[derive(Debug, Default)]
pub struct Trail(Vec<(Key, usize)>);

impl Trail {
    /// The place to go back to if a schema turns out to be fine.
    pub fn mark(&self) -> usize {
        self.0.len()
    }

    /// Forgets what was added after a mark.
    pub fn go_back(&mut self, mark: usize) {
        self.0.truncate(mark);
    }

    /// Adds the first keyword that the original has to look at.
    pub fn add(&mut self, schema: &Bound<'_, PyDict>, instance: &Bound<'_, PyAny>, index: usize) {
        if self.0.len() < LIMIT {
            self.0.push((key(schema, instance), index));
        }
    }
}

/// So many times in a row a question has to be useless before most of the next ones are not asked.
const PATIENCE: u8 = 4;
/// Every eighth question is asked again.
const AGAIN: u8 = 8;

/// The entries of the last walks.
#[derive(Debug, Default)]
pub struct Failures {
    stops: Mutex<HashMap<Key, usize>>,
    /// How often in a row it was no use to ask from a keyword of a schema on.
    useless: Mutex<HashMap<Key, u8>>,
}

impl Failures {
    /// Forgets everything.
    pub fn clear(&self) {
        if let Ok(mut known) = self.stops.try_lock() {
            known.clear();
        }
    }

    /// Keeps the entries of a walk.
    pub fn keep(&self, trail: &Trail) {
        if trail.0.is_empty() {
            return;
        }
        if let Ok(mut known) = self.stops.try_lock() {
            if known.len() > LIMIT {
                known.clear();
            }
            known.extend(trail.0.iter().copied());
        }
    }

    /// The first keyword from `start` on that the original had to look at the last time.
    pub fn find(
        &self,
        schema: &Bound<'_, PyDict>,
        instance: &Bound<'_, PyAny>,
        start: usize,
    ) -> Option<usize> {
        let known = self.stops.try_lock().ok()?;
        known
            .get(&key(schema, instance))
            .copied()
            .filter(|index| *index >= start)
    }

    /// Whether it is better not to ask, because it was useless for the last instances.
    pub fn is_useless(&self, schema: &Bound<'_, PyDict>, start: usize) -> bool {
        let Ok(mut useless) = self.useless.try_lock() else {
            return false;
        };
        let Some(count) = useless.get_mut(&(schema.as_ptr() as usize, start)) else {
            return false;
        };
        if *count < PATIENCE {
            return false;
        }
        *count = if *count >= PATIENCE + AGAIN {
            PATIENCE
        } else {
            *count + 1
        };
        *count > PATIENCE
    }

    /// Remembers whether it was of use to ask.
    pub fn learn(&self, schema: &Bound<'_, PyDict>, start: usize, is_useless: bool) {
        let Ok(mut useless) = self.useless.try_lock() else {
            return;
        };
        let key = (schema.as_ptr() as usize, start);
        if !is_useless {
            useless.remove(&key);
            return;
        }
        if useless.len() > LIMIT {
            useless.clear();
        }
        let count = useless.entry(key).or_default();
        *count = PATIENCE.min(*count + 1);
    }
}
