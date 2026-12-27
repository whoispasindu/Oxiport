//! Puts the elements into the tree that placeholders stand for.

use std::collections::VecDeque;

use super::{DEEPEST, Inline, PREFIX, Stashed, lookup, placeholder};
use crate::text::{Decline, after, is_filled, part};
use crate::tree::{Id, Kind, Text, Tree};

/// Whether a text with placeholders is the text or the tail of an element.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Text,
    Tail,
}

impl Inline<'_> {
    /// `run`: looks for markup in the whole tree.
    pub fn run(&mut self) -> Result<(), Decline> {
        let mut waiting = VecDeque::from([Tree::ROOT]);
        while let Some(current) = waiting.pop_front() {
            let mut queue = Vec::new();
            let mut index = 0;
            while let Some(&child) = self.tree[current].children.get(index) {
                let text = self.tree[child]
                    .text
                    .take_if(|text| text.kind != Kind::Atomic && !text.value.is_empty());
                if let Some(text) = text {
                    let text = self.handle(text, 0)?;
                    let added = self.place(text, child, Side::Text, 0)?;
                    waiting.extend(&added);
                    queue.push((child, added));
                }
                if let Some(tail) = self.tree[child].tail.take_if(|tail| !tail.value.is_empty()) {
                    let tail = self.handle(tail, 0)?;
                    let added = self.place(tail, child, Side::Tail, 0)?;
                    self.tree[current]
                        .children
                        .splice(index + 1..index + 1, added);
                }
                if !self.tree[child].children.is_empty() {
                    waiting.push_back(child);
                }
                index += 1;
            }
            for (id, added) in queue {
                self.tree[id].children.splice(0..0, added);
            }
        }
        Ok(())
    }

    /// `__processPlaceholders`: gives the elements that go behind the text or tail of an element.
    fn place(
        &mut self,
        text: Text,
        parent: Id,
        side: Side,
        depth: usize,
    ) -> Result<Vec<Id>, Decline> {
        if depth > DEEPEST {
            return Err(Decline);
        }
        let mut added: Vec<Id> = Vec::new();
        let data = text.value.as_str();
        let mut start = 0;
        while let Some(found) = after(data, start).find(PREFIX) {
            let at = start + found;
            let known = placeholder(data, at)
                .and_then(|(number, end)| Some((lookup(&self.stashed, number)?.clone(), end)));
            let Some((stashed, end)) = known else {
                let next = at + PREFIX.len();
                self.link_text(&added, parent, side, part(data, start..next), Kind::Plain);
                start = next;
                continue;
            };
            self.link_text(&added, parent, side, part(data, start..at), Kind::Plain);
            start = end;
            match stashed {
                Stashed::Text(text) => self.link_text(&added, parent, side, &text, Kind::Plain),
                Stashed::Element(id) => {
                    self.place_inside(id, depth)?;
                    added.push(id);
                }
            }
        }
        let kind = if text.kind == Kind::Atomic {
            Kind::Atomic
        } else {
            Kind::Plain
        };
        self.link_text(&added, parent, side, after(data, start), kind);
        Ok(added)
    }

    /// Does the same for the texts of an element that was behind a placeholder.
    fn place_inside(&mut self, id: Id, depth: usize) -> Result<(), Decline> {
        let mut ids = vec![id];
        ids.extend(&self.tree[id].children);
        for child in ids {
            if let Some(tail) = self.tree[child].tail.take_if(|tail| is_filled(&tail.value)) {
                let added = self.place(tail, child, Side::Tail, depth + 1)?;
                let children = &self.tree[id].children;
                let position = if child == id {
                    None
                } else {
                    children.iter().position(|&each| each == child)
                };
                let position = position.map_or(0, |position| position + 1);
                self.tree[id].children.splice(position..position, added);
            }
            if let Some(text) = self.tree[child].text.take_if(|text| is_filled(&text.value)) {
                let added = self.place(text, child, Side::Text, depth + 1)?;
                self.tree[child].children.splice(0..0, added);
            }
        }
        Ok(())
    }

    /// `linkText`: adds text behind the last element, or to the parent if there is none.
    fn link_text(&mut self, added: &[Id], parent: Id, side: Side, value: &str, kind: Kind) {
        if value.is_empty() {
            return;
        }
        let place = match (added.last(), side) {
            (Some(&last), _) => &mut self.tree[last].tail,
            (None, Side::Tail) => &mut self.tree[parent].tail,
            (None, Side::Text) => &mut self.tree[parent].text,
        };
        match place {
            Some(text) if !text.value.is_empty() => {
                text.value += value;
                text.kind = Kind::Plain;
            }
            _ => {
                *place = Some(Text {
                    value: value.to_owned(),
                    kind,
                })
            }
        }
    }
}
