//! The list of active formatting elements.

use crate::stop::{Found, Stop};

use super::builder::Tree;
use super::node::{NodeId, attrs_equal};

impl Tree {
    /// Mirrors `ActiveFormattingElements.append`.
    pub fn append_active_formatting(&mut self, entry: Option<NodeId>) -> Found<()> {
        if let Some(node_id) = entry {
            let mut equal_count = 0usize;
            let mut to_remove = None;
            for (idx, &item) in self.active_formatting.iter().enumerate().rev() {
                let Some(existing) = item else {
                    break;
                };
                if self.nodes_equal_afe(existing, node_id)? {
                    equal_count += 1;
                    if equal_count == 3 {
                        to_remove = Some(idx);
                        break;
                    }
                }
            }
            if let Some(idx) = to_remove {
                self.active_formatting.remove(idx);
            }
        }
        self.active_formatting.push(entry);
        Ok(())
    }

    fn nodes_equal_afe(&self, a: NodeId, b: NodeId) -> Found<bool> {
        let na = self.node(a)?;
        let nb = self.node(b)?;
        Ok(na.name_tuple() == nb.name_tuple() && attrs_equal(&na.attributes, &nb.attributes))
    }

    /// Mirrors `TreeBuilder.reconstructActiveFormattingElements`.
    pub fn reconstruct_active_formatting_elements(&mut self) -> Found<()> {
        let Some(&last) = self.active_formatting.last() else {
            return Ok(());
        };
        if last.is_none() || last.is_some_and(|id| self.open_elements.contains(&id)) {
            return Ok(());
        }
        let mut idx = self.active_formatting.len() - 1;
        let start = loop {
            if idx == 0 {
                break 0;
            }
            idx -= 1;
            match self.active_formatting.get(idx).copied().flatten() {
                None => break idx + 1,
                Some(id) if self.open_elements.contains(&id) => break idx + 1,
                Some(_) => {}
            }
        };
        for pos in start..self.active_formatting.len() {
            let entry = self
                .active_formatting
                .get(pos)
                .copied()
                .flatten()
                .ok_or(Stop::NotMine)?;
            let orig = self.node(entry)?;
            let name = orig.name.clone();
            let ns = orig.namespace;
            let attrs = orig.attributes.clone();
            let element = self.insert_element(&name, Some(ns), attrs)?;
            if let Some(slot) = self.active_formatting.get_mut(pos) {
                *slot = Some(element);
            }
        }
        Ok(())
    }

    /// Mirrors `TreeBuilder.clearActiveFormattingElements`.
    pub fn clear_active_formatting_elements(&mut self) -> Found<()> {
        let mut entry = self.active_formatting.pop().ok_or(Stop::NotMine)?;
        while !self.active_formatting.is_empty() && entry.is_some() {
            entry = self.active_formatting.pop().ok_or(Stop::NotMine)?;
        }
        Ok(())
    }

    /// Mirrors `TreeBuilder.elementInActiveFormattingElements`.
    pub fn element_in_active_formatting_elements(&self, name: &str) -> Found<Option<NodeId>> {
        for &item in self.active_formatting.iter().rev() {
            let Some(id) = item else {
                break;
            };
            if self.node(id)?.name == name {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::Namespace;
    use crate::tree::Node;

    #[test]
    fn text_insertion_and_reparent() {
        let mut tree = Tree::new(Namespace::Html);
        tree.insert_root("html");
        let Ok(body) = tree.insert_element("body", None, Vec::new()) else {
            return;
        };
        let _ = tree.insert_text_on(body, "a", None);
        let Ok(p) = tree.insert_element("p", None, Vec::new()) else {
            return;
        };
        let _ = tree.insert_text_on(body, "b", None);
        let _ = tree.insert_text_on(body, "0", Some(p));
        assert_eq!(
            tree.node(body).ok().and_then(|n| n.text.as_deref()),
            Some("a0")
        );
        assert_eq!(tree.node(p).ok().and_then(|n| n.tail.as_deref()), Some("b"));
        let frag = tree.alloc(Node::fragment());
        let _ = tree.reparent_children(body, frag);
        assert_eq!(
            tree.node(body).ok().and_then(|n| n.text.as_deref()),
            Some("")
        );
        assert_eq!(
            tree.node(frag).ok().and_then(|n| n.text.as_deref()),
            Some("a0")
        );
        assert_eq!(tree.node(frag).ok().map(|n| n.children.len()), Some(1));
    }

    #[test]
    fn active_formatting_limit_three() {
        let mut tree = Tree::new(Namespace::Html);
        tree.insert_root("html");
        for _ in 0..4 {
            if let Ok(b) = tree.insert_element("b", None, Vec::new()) {
                let _ = tree.append_active_formatting(Some(b));
            }
        }
        assert_eq!(tree.active_formatting.len(), 3);
    }
}
