//! Tree arena and `treebuilders/base.py` + `etree.py` operations.

use crate::names::{Namespace, is_implied_end_tag, is_scoping, is_table_insert_mode};
use crate::stop::{Found, Stop};

use super::node::{Node, NodeId};

/// Target passed to `Tree::element_in_scope`.
#[derive(Debug, Clone, Copy)]
pub enum ScopeTarget<'a> {
    Node(NodeId),
    HtmlName(&'a str),
}

/// Scope variant matching `listElementsMap` in `treebuilders/base.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeVariant {
    Default,
    Button,
    List,
    Table,
    Select,
}

/// Arena holding all nodes and tree-builder state for one parse.
#[derive(Debug)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub document: NodeId,
    pub default_namespace: Namespace,
    pub open_elements: Vec<NodeId>,
    pub active_formatting: Vec<Option<NodeId>>,
    pub head_pointer: Option<NodeId>,
    pub form_pointer: Option<NodeId>,
    pub insert_from_table: bool,
}

impl Tree {
    /// Creates a fresh tree with a `DOCUMENT_ROOT` node.
    pub fn new(default_namespace: Namespace) -> Self {
        let document = NodeId(0);
        Self {
            nodes: vec![Node::document()],
            document,
            default_namespace,
            open_elements: Vec::new(),
            active_formatting: Vec::new(),
            head_pointer: None,
            form_pointer: None,
            insert_from_table: false,
        }
    }

    /// Allocates a node in the arena and returns its id.
    pub fn alloc(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    /// Returns a shared reference to a node.
    pub fn node(&self, id: NodeId) -> Found<&Node> {
        self.nodes.get(id.0).ok_or(Stop::NotMine)
    }

    /// Returns a mutable reference to a node.
    pub fn node_mut(&mut self, id: NodeId) -> Found<&mut Node> {
        self.nodes.get_mut(id.0).ok_or(Stop::NotMine)
    }

    /// Returns the topmost open element.
    pub fn current(&self) -> Found<NodeId> {
        self.open_elements.last().copied().ok_or(Stop::NotMine)
    }

    /// Mirrors `Element.appendChild`.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> Found<()> {
        let p = self.node_mut(parent)?;
        p.child_nodes.push(child);
        p.children.push(child);
        self.node_mut(child)?.parent = Some(parent);
        Ok(())
    }

    /// Mirrors `Element.insertBefore` (does not add to `_childNodes`).
    pub fn insert_before(&mut self, parent: NodeId, node: NodeId, ref_node: NodeId) -> Found<()> {
        let p = self.node_mut(parent)?;
        let index = p
            .children
            .iter()
            .rposition(|&id| id == ref_node)
            .ok_or(Stop::NotMine)?;
        p.children.insert(index, node);
        self.node_mut(node)?.parent = Some(parent);
        Ok(())
    }

    /// Mirrors `Element.removeChild`.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Found<()> {
        let p = self.node_mut(parent)?;
        let cn_pos = p
            .child_nodes
            .iter()
            .position(|&id| id == child)
            .ok_or(Stop::NotMine)?;
        let et_pos = p
            .children
            .iter()
            .position(|&id| id == child)
            .ok_or(Stop::NotMine)?;
        p.child_nodes.remove(cn_pos);
        p.children.remove(et_pos);
        self.node_mut(child)?.parent = None;
        Ok(())
    }

    /// Mirrors `Element.insertText` on a specific parent node.
    pub fn insert_text_on(
        &mut self,
        parent: NodeId,
        data: &str,
        insert_before: Option<NodeId>,
    ) -> Found<()> {
        let p = self.node(parent)?;
        if p.children.is_empty() {
            self.node_mut(parent)?
                .text
                .get_or_insert_with(String::new)
                .push_str(data);
            return Ok(());
        }
        let target = match insert_before {
            None => p.children.last().copied().ok_or(Stop::NotMine)?,
            Some(ref_node) => {
                let index = p
                    .children
                    .iter()
                    .rposition(|&id| id == ref_node)
                    .ok_or(Stop::NotMine)?;
                if index == 0 {
                    self.node_mut(parent)?
                        .text
                        .get_or_insert_with(String::new)
                        .push_str(data);
                    return Ok(());
                }
                *p.children.get(index - 1).ok_or(Stop::NotMine)?
            }
        };
        self.node_mut(target)?
            .tail
            .get_or_insert_with(String::new)
            .push_str(data);
        Ok(())
    }

    /// Mirrors `Element.reparentChildren` including `tail += text` and `childNodes = []`.
    pub fn reparent_children(&mut self, from: NodeId, new_parent: NodeId) -> Found<()> {
        let from_text = self.node(from)?.text.clone();
        if let Some(&last_child) = self.node(new_parent)?.child_nodes.last() {
            let text = from_text.as_deref().ok_or(Stop::NotMine)?;
            let tail = self
                .node_mut(last_child)?
                .tail
                .as_mut()
                .ok_or(Stop::NotMine)?;
            tail.push_str(text);
        } else {
            let np = self.node_mut(new_parent)?;
            let dest = np.text.get_or_insert_with(String::new);
            if let Some(text) = from_text.as_deref() {
                dest.push_str(text);
            }
        }
        self.node_mut(from)?.text = Some(String::new());
        let children = self.node(from)?.child_nodes.clone();
        for child in children {
            self.append_child(new_parent, child)?;
        }
        let old = self.node_mut(from)?;
        old.children.clear();
        old.child_nodes.clear();
        Ok(())
    }

    /// Mirrors `Element.cloneNode`.
    pub fn clone_node(&mut self, id: NodeId) -> Found<NodeId> {
        let orig = self.node(id)?;
        let cloned = Node::element(orig.name.clone(), orig.namespace, orig.attributes.clone());
        Ok(self.alloc(cloned))
    }

    /// Mirrors `TreeBuilder.insertRoot`.
    pub fn insert_root(&mut self, name: &str) {
        let id = self.alloc(Node::element(
            String::from(name),
            self.default_namespace,
            Vec::new(),
        ));
        self.open_elements.push(id);
        let _ = self.append_child(self.document, id);
    }

    /// Mirrors `TreeBuilder.insertDoctype`.
    pub fn insert_doctype(
        &mut self,
        name: String,
        public_id: Option<String>,
        system_id: Option<String>,
    ) -> Found<()> {
        let id = self.alloc(Node::doctype(name, public_id, system_id));
        self.append_child(self.document, id)
    }

    /// Mirrors `TreeBuilder.insertComment`.
    pub fn insert_comment(&mut self, data: String, parent: Option<NodeId>) -> Found<()> {
        let parent = match parent {
            Some(id) => id,
            None => self.current()?,
        };
        let id = self.alloc(Node::comment(data));
        self.append_child(parent, id)
    }

    /// Mirrors `TreeBuilder.insertElementNormal` and `insertElementTable`.
    pub fn insert_element(
        &mut self,
        name: &str,
        namespace: Option<Namespace>,
        attributes: Vec<(String, String)>,
    ) -> Found<NodeId> {
        let ns = namespace.unwrap_or(self.default_namespace);
        let cur = self.current()?;
        let cur_is_table = is_table_insert_mode(&self.node(cur)?.name);
        let id = self.alloc(Node::element(String::from(name), ns, attributes));
        if self.insert_from_table && cur_is_table {
            let (parent, insert_before) = self.get_table_misnested_node_position()?;
            match insert_before {
                None => self.append_child(parent, id)?,
                Some(ref_node) => self.insert_before(parent, id, ref_node)?,
            }
        } else {
            self.append_child(cur, id)?;
        }
        self.open_elements.push(id);
        Ok(id)
    }

    /// Mirrors `TreeBuilder.insertText`.
    pub fn insert_text(&mut self, data: &str, parent: Option<NodeId>) -> Found<()> {
        let cur = self.current()?;
        let target = parent.unwrap_or(cur);
        if !self.insert_from_table || !is_table_insert_mode(&self.node(cur)?.name) {
            self.insert_text_on(target, data, None)
        } else {
            let (foster, insert_before) = self.get_table_misnested_node_position()?;
            self.insert_text_on(foster, data, insert_before)
        }
    }

    /// Mirrors `TreeBuilder.getTableMisnestedNodePosition`.
    pub fn get_table_misnested_node_position(&self) -> Found<(NodeId, Option<NodeId>)> {
        let mut last_table = None;
        for &id in self.open_elements.iter().rev() {
            if self.node(id)?.name == "table" {
                last_table = Some(id);
                break;
            }
        }
        if let Some(table_id) = last_table {
            if let Some(parent) = self.node(table_id)?.parent {
                return Ok((parent, Some(table_id)));
            }
            let pos = self
                .open_elements
                .iter()
                .position(|&id| id == table_id)
                .ok_or(Stop::NotMine)?;
            let foster = if pos == 0 {
                self.current()?
            } else {
                *self.open_elements.get(pos - 1).ok_or(Stop::NotMine)?
            };
            Ok((foster, None))
        } else {
            let first = *self.open_elements.first().ok_or(Stop::NotMine)?;
            Ok((first, None))
        }
    }

    /// Mirrors `TreeBuilder.elementInScope`.
    pub fn element_in_scope(&self, target: ScopeTarget<'_>, variant: ScopeVariant) -> Found<bool> {
        for &id in self.open_elements.iter().rev() {
            let node = self.node(id)?;
            let matched = match target {
                ScopeTarget::Node(target_id) => id == target_id,
                ScopeTarget::HtmlName(name) => {
                    node.namespace.effective() == Namespace::Html && node.name == name
                }
            };
            if matched {
                return Ok(true);
            }
            if is_scope_barrier(node, variant) {
                return Ok(false);
            }
        }
        Err(Stop::NotMine)
    }

    /// Mirrors `TreeBuilder.generateImpliedEndTags` iteratively.
    pub fn generate_implied_end_tags(&mut self, exclude: Option<&str>) -> Found<()> {
        loop {
            let cur = self.current()?;
            let name = self.node(cur)?.name.as_str();
            if is_implied_end_tag(name) && exclude != Some(name) {
                self.open_elements.pop();
            } else {
                break;
            }
        }
        Ok(())
    }
}

fn is_scope_barrier(node: &Node, variant: ScopeVariant) -> bool {
    let ns = node.namespace.effective();
    let name = node.name.as_str();
    match variant {
        ScopeVariant::Default => is_scoping(ns, name),
        ScopeVariant::Button => is_scoping(ns, name) || (ns == Namespace::Html && name == "button"),
        ScopeVariant::List => {
            is_scoping(ns, name) || (ns == Namespace::Html && matches!(name, "ol" | "ul"))
        }
        ScopeVariant::Table => ns == Namespace::Html && matches!(name, "html" | "table"),
        ScopeVariant::Select => !(ns == Namespace::Html && matches!(name, "optgroup" | "option")),
    }
}
