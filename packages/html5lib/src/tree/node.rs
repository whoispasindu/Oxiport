//! Nodes stored in the tree arena.

use crate::names::Namespace;

/// Index of a node inside `Tree`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

/// The kind of ElementTree wrapper node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Document,
    Doctype,
    Comment,
    Element,
    DocumentFragment,
}

/// One node in the arena, tracking both the ElementTree side and the wrapper side.
#[derive(Debug, Clone)]
pub struct Node {
    pub kind: NodeKind,
    pub name: String,
    pub namespace: Namespace,
    pub text: Option<String>,
    pub tail: Option<String>,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<NodeId>,
    pub child_nodes: Vec<NodeId>,
    pub parent: Option<NodeId>,
}

impl Node {
    /// Creates a `DOCUMENT_ROOT` node.
    pub fn document() -> Self {
        Self {
            kind: NodeKind::Document,
            name: String::from("DOCUMENT_ROOT"),
            namespace: Namespace::None,
            text: None,
            tail: None,
            attributes: Vec::new(),
            children: Vec::new(),
            child_nodes: Vec::new(),
            parent: None,
        }
    }

    /// Creates a `DOCUMENT_FRAGMENT` node.
    pub fn fragment() -> Self {
        Self {
            kind: NodeKind::DocumentFragment,
            name: String::from("DOCUMENT_FRAGMENT"),
            namespace: Namespace::None,
            text: None,
            tail: None,
            attributes: Vec::new(),
            children: Vec::new(),
            child_nodes: Vec::new(),
            parent: None,
        }
    }

    /// Creates a `<!DOCTYPE>` node.
    pub fn doctype(name: String, public_id: Option<String>, system_id: Option<String>) -> Self {
        let mut attributes = Vec::new();
        if let Some(pub_id) = public_id {
            attributes.push((String::from("publicId"), pub_id));
        }
        if let Some(sys_id) = system_id {
            attributes.push((String::from("systemId"), sys_id));
        }
        Self {
            kind: NodeKind::Doctype,
            name: String::from("<!DOCTYPE>"),
            namespace: Namespace::None,
            text: Some(name),
            tail: None,
            attributes,
            children: Vec::new(),
            child_nodes: Vec::new(),
            parent: None,
        }
    }

    /// Creates a comment node.
    pub fn comment(data: String) -> Self {
        Self {
            kind: NodeKind::Comment,
            name: String::new(),
            namespace: Namespace::None,
            text: Some(data),
            tail: None,
            attributes: Vec::new(),
            children: Vec::new(),
            child_nodes: Vec::new(),
            parent: None,
        }
    }

    /// Creates an element node.
    pub fn element(name: String, namespace: Namespace, attributes: Vec<(String, String)>) -> Self {
        let mut node = Self {
            kind: NodeKind::Element,
            name,
            namespace,
            text: None,
            tail: None,
            attributes: Vec::new(),
            children: Vec::new(),
            child_nodes: Vec::new(),
            parent: None,
        };
        node.set_attributes(attributes);
        node
    }

    /// Replaces all attributes, updating duplicate keys in place like Python dicts.
    pub fn set_attributes(&mut self, attributes: Vec<(String, String)>) {
        self.attributes.clear();
        for (key, value) in attributes {
            self.set_attr(key, value);
        }
    }

    /// Sets one attribute key, preserving insertion order on overwrite.
    pub fn set_attr(&mut self, key: String, value: String) {
        if let Some(slot) = self.attributes.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.attributes.push((key, value));
        }
    }

    /// Inserts an attribute only if `key` is not already present.
    pub fn set_attr_if_absent(&mut self, key: String, value: String) {
        if !self.attributes.iter().any(|(k, _)| *k == key) {
            self.attributes.push((key, value));
        }
    }

    /// Looks up an attribute value by exact key.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Mirrors `Element.hasContent`: `bool(self._element.text or len(self._element))`.
    pub fn has_content(&self) -> bool {
        self.text.as_deref().is_some_and(|t| !t.is_empty()) || !self.children.is_empty()
    }

    /// Returns `(effective_namespace, name)` matching `Element.nameTuple`.
    pub fn name_tuple(&self) -> (Namespace, &str) {
        (self.namespace.effective(), self.name.as_str())
    }
}

/// Order-independent equality for attribute lists with unique keys.
pub fn attrs_equal(a: &[(String, String)], b: &[(String, String)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|(k, v)| b.iter().any(|(bk, bv)| bk == k && bv == v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attr_order_and_equality() {
        let mut node = Node::element(
            String::from("a"),
            Namespace::Html,
            vec![
                (String::from("href"), String::from("1")),
                (String::from("id"), String::from("x")),
                (String::from("href"), String::from("2")),
            ],
        );
        assert_eq!(node.attributes.len(), 2);
        assert_eq!(node.attr("href"), Some("2"));
        node.set_attr_if_absent(String::from("id"), String::from("y"));
        assert_eq!(node.attr("id"), Some("x"));
        let other = vec![
            (String::from("id"), String::from("x")),
            (String::from("href"), String::from("2")),
        ];
        assert!(attrs_equal(&node.attributes, &other));
    }
}
