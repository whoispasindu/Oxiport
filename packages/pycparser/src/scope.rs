//! Which names are types.

use std::collections::HashMap;

/// The names of all open scopes.
#[derive(Debug)]
pub struct Scopes<'s> {
    /// For each name the scopes that know it, and whether it is a type there.
    known: HashMap<&'s str, Vec<(usize, bool)>>,
    /// The names of each scope in the order they came.
    open: Vec<Vec<&'s str>>,
    /// Counts the changes.
    pub version: usize,
}

impl<'s> Scopes<'s> {
    pub fn new() -> Self {
        Self {
            known: HashMap::new(),
            open: vec![Vec::new()],
            version: 0,
        }
    }

    pub fn push(&mut self) {
        self.open.push(Vec::new());
        self.version += 1;
    }

    pub fn pop(&mut self) {
        for name in self.open.pop().unwrap_or_default() {
            if let Some(places) = self.known.get_mut(name) {
                places.pop();
            }
        }
        self.version += 1;
    }

    pub fn is_type(&self, name: &str) -> bool {
        let places = self.known.get(name);
        places
            .and_then(|places| places.last())
            .is_some_and(|last| last.1)
    }

    /// Adds a name to the last scope. Gives false if the scope has it with the other meaning.
    pub fn add(&mut self, name: &'s str, is_type: bool) -> bool {
        self.version += 1;
        let depth = self.open.len();
        let places = self.known.entry(name).or_default();
        match places.last() {
            Some((last, was_type)) if *last == depth => *was_type == is_type,
            _ => {
                places.push((depth, is_type));
                if let Some(names) = self.open.last_mut() {
                    names.push(name);
                }
                true
            }
        }
    }

    /// The names of the first scope.
    pub fn names(&self) -> impl Iterator<Item = (&'s str, bool)> {
        let first = self.open.first().into_iter().flatten();
        first.map(|name| (*name, self.is_type(name)))
    }
}
