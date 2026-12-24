//! The document while it is built, in place of Python's `ElementTree`.

use std::borrow::Cow;
use std::collections::HashMap;

/// The number of an element.
pub type Id = usize;
/// The name of a tag or attribute.
pub type Name = Cow<'static, str>;

/// What the later steps may do with a text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A plain `str`.
    Plain,
    /// `AtomicString`: nothing in it is markup.
    Atomic,
    /// `EvaluatedText`: its `*` and `_` were already looked at.
    Evaluated,
}

/// The text or tail of an element.
#[derive(Clone, Debug)]
pub struct Text {
    pub value: String,
    pub kind: Kind,
}

impl Text {
    pub fn plain(value: impl Into<String>) -> Option<Self> {
        Some(Self {
            value: value.into(),
            kind: Kind::Plain,
        })
    }

    /// A text with nothing in it.
    pub fn empty() -> Self {
        Self {
            value: String::new(),
            kind: Kind::Plain,
        }
    }

    pub fn atomic(value: impl Into<String>) -> Option<Self> {
        Some(Self {
            value: value.into(),
            kind: Kind::Atomic,
        })
    }
}

/// One element.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub tag: Name,
    pub text: Option<Text>,
    pub tail: Option<Text>,
    pub attributes: Vec<(Name, Option<String>)>,
    pub children: Vec<Id>,
}

impl Node {
    /// The value of an attribute that has one.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)?
            .1
            .as_deref()
    }

    /// Changes or adds an attribute.
    pub fn set(&mut self, name: impl Into<Name>, value: Option<String>) {
        let name = name.into();
        match self.attributes.iter_mut().find(|(key, _)| *key == name) {
            Some(found) => found.1 = value,
            None => self.attributes.push((name, value)),
        }
    }

    /// Changes or adds many attributes. The last value of a name counts.
    pub fn set_all(&mut self, changes: Vec<(String, Option<String>)>) {
        let found = self.attributes.iter().enumerate();
        let mut places: HashMap<Name, usize> = found
            .map(|(index, (name, _))| (name.clone(), index))
            .collect();
        for (name, value) in changes {
            let name = Name::from(name);
            match places
                .get(&name)
                .and_then(|&at| self.attributes.get_mut(at))
            {
                Some(found) => found.1 = value,
                None => {
                    places.insert(name.clone(), self.attributes.len());
                    self.attributes.push((name, value));
                }
            }
        }
    }

    /// The text, or nothing.
    pub fn text(&self) -> &str {
        value_of(&self.text)
    }

    /// The tail, or nothing.
    pub fn tail(&self) -> &str {
        value_of(&self.tail)
    }
}

/// The value of a text that may be missing.
pub fn value_of(text: &Option<Text>) -> &str {
    text.as_ref().map_or("", |text| &text.value)
}

/// All elements of a document. The first is the root.
#[derive(Clone, Debug)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// The number of the root.
    pub const ROOT: Id = 0;

    pub fn new(root: impl Into<Name>) -> Self {
        let node = Node {
            tag: root.into(),
            ..Node::default()
        };
        Self { nodes: vec![node] }
    }

    /// Makes an element that is not in the tree yet.
    pub fn make(&mut self, tag: impl Into<Name>) -> Id {
        self.nodes.push(Node {
            tag: tag.into(),
            ..Node::default()
        });
        self.nodes.len() - 1
    }

    /// Makes an element at the end of another.
    pub fn add(&mut self, parent: Id, tag: impl Into<Name>) -> Id {
        let id = self.make(tag);
        self[parent].children.push(id);
        id
    }

    /// The last element inside another.
    pub fn last(&self, parent: Id) -> Option<Id> {
        self[parent].children.last().copied()
    }

    /// The tag of an element.
    pub fn tag(&self, id: Id) -> &str {
        &self[id].tag
    }

    /// All elements inside another and the element itself, in the order of the document.
    pub fn all(&self, id: Id) -> Vec<Id> {
        let mut found = Vec::new();
        let mut waiting = vec![id];
        while let Some(id) = waiting.pop() {
            found.push(id);
            waiting.extend(self[id].children.iter().rev());
        }
        found
    }

    /// `copy.deepcopy`.
    pub fn copy(&mut self, id: Id) -> Id {
        let mut node = self[id].clone();
        node.children = node
            .children
            .into_iter()
            .map(|child| self.copy(child))
            .collect();
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// `''.join(element.itertext())`.
    pub fn inner_text(&self, id: Id) -> String {
        let mut text = self[id].text().to_owned();
        for &child in &self[id].children {
            text += &self.inner_text(child);
            text += self[child].tail();
        }
        text
    }
}

impl std::ops::Index<Id> for Tree {
    type Output = Node;

    fn index(&self, id: Id) -> &Node {
        &self.nodes[id]
    }
}

impl std::ops::IndexMut<Id> for Tree {
    fn index_mut(&mut self, id: Id) -> &mut Node {
        &mut self.nodes[id]
    }
}
