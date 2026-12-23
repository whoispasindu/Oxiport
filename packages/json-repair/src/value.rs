//! JSON values before they become Python objects.

use std::collections::HashMap;

use crate::text::Text;

const FEW: usize = 12;

/// A JSON value.
#[derive(Debug)]
pub enum Value {
    /// `null`
    Null,
    /// `true` or `false`
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A whole number that is too large for 64 bits.
    Long(String),
    /// Any other number.
    Float(f64),
    /// Text.
    Text(Text),
    /// An array.
    List(Vec<Value>),
    /// An object.
    Dict(Box<Dict>),
}

impl Value {
    /// An empty text, which stands for a missing value.
    pub fn nothing() -> Self {
        Self::Text(Text::default())
    }

    /// Whether this is an empty text.
    pub fn is_nothing(&self) -> bool {
        matches!(self, Self::Text(text) if text.is_empty())
    }

    /// Whether this is an empty text, list or object.
    pub fn is_hollow(&self) -> bool {
        match self {
            Self::Text(text) => text.is_empty(),
            Self::List(items) => items.is_empty(),
            Self::Dict(dict) => dict.is_empty(),
            _ => false,
        }
    }

    /// Whether Python takes this for true.
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(value) => *value != 0,
            Self::Float(value) => *value != 0.0,
            _ => !self.is_hollow(),
        }
    }

    /// Whether two values have the same types, keys and lengths all the way down.
    pub fn is_alike(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::List(ours), Self::List(theirs)) => {
                ours.len() == theirs.len()
                    && ours
                        .iter()
                        .zip(theirs)
                        .all(|(our, their)| our.is_alike(their))
            }
            (Self::Dict(ours), Self::Dict(theirs)) => {
                ours.len() == theirs.len()
                    && ours
                        .entries()
                        .iter()
                        .all(|(key, our)| theirs.get(key).is_some_and(|their| our.is_alike(their)))
            }
            (Self::Int(_) | Self::Long(_), Self::Int(_) | Self::Long(_)) => true,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// An object that keeps the order of its keys like a Python `dict`.
#[derive(Debug, Default)]
pub struct Dict {
    entries: Vec<(Text, Value)>,
    places: HashMap<Text, usize>,
}

impl Dict {
    /// Whether there are no keys.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// How many keys there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The keys and values in order.
    pub fn entries(&self) -> &[(Text, Value)] {
        &self.entries
    }

    /// The newest key and its value.
    pub fn last_mut(&mut self) -> Option<(&Text, &mut Value)> {
        self.entries.last_mut().map(|(key, value)| (&*key, value))
    }

    fn place(&self, key: &Text) -> Option<usize> {
        if self.places.is_empty() {
            self.entries.iter().position(|(known, _)| known == key)
        } else {
            self.places.get(key).copied()
        }
    }

    /// The value of a key.
    pub fn get(&self, key: &Text) -> Option<&Value> {
        self.entries.get(self.place(key)?).map(|(_, value)| value)
    }

    /// Sets the value of a key, which keeps its place if it is there already.
    pub fn set(&mut self, key: Text, value: Value) {
        let place = self.place(&key);
        if let Some((_, old)) = place.and_then(|place| self.entries.get_mut(place)) {
            *old = value;
            return;
        }
        if self.entries.len() == FEW {
            let keys = self.entries.iter().map(|(key, _)| key.clone());
            self.places = keys.zip(0..).collect();
        }
        if self.entries.len() >= FEW {
            self.places.insert(key.clone(), self.entries.len());
        }
        self.entries.push((key, value));
    }

    /// Takes over everything from another object.
    pub fn update(&mut self, other: Self) {
        for (key, value) in other.entries {
            self.set(key, value);
        }
    }
}
