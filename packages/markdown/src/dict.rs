//! A dictionary that keeps its order, like the one of Python.

use std::collections::HashMap;

/// Values by name, in the order in which the names were added.
#[derive(Clone, Debug)]
pub struct Dict<V> {
    places: HashMap<String, usize>,
    items: Vec<Option<(String, V)>>,
}

impl<V> Default for Dict<V> {
    fn default() -> Self {
        Self {
            places: HashMap::new(),
            items: Vec::new(),
        }
    }
}

impl<V> Dict<V> {
    pub fn get(&self, key: &str) -> Option<&V> {
        let place = *self.places.get(key)?;
        self.items.get(place)?.as_ref().map(|(_, value)| value)
    }

    /// Changes a value, which stays in its place, or adds one at the end.
    pub fn set(&mut self, key: String, value: V) {
        let place = *self.places.entry(key.clone()).or_insert(self.items.len());
        match self.items.get_mut(place) {
            Some(item) => *item = Some((key, value)),
            None => self.items.push(Some((key, value))),
        }
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(item) = self
            .places
            .remove(key)
            .and_then(|place| self.items.get_mut(place))
        {
            *item = None;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.items
            .iter()
            .flatten()
            .map(|(key, value)| (key.as_str(), value))
    }

    /// Where a name comes among all names.
    pub fn position(&self, key: &str) -> Option<usize> {
        self.iter().position(|(each, _)| each == key)
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }
}
