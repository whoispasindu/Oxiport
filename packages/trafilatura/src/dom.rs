//! A tree of elements that follows lxml's rules: text and tails, moves, and iterators that look one step ahead.

use std::rc::Rc;

use crate::flags::Flags;
use crate::names::{Name, Names, Set};
use crate::text;

/// The number of an element.
pub type Id = u32;

/// An attribute, with what the marker words say about its value.
#[derive(Clone)]
pub struct Attribute {
    /// The name.
    pub name: Name,
    /// The value.
    pub value: Rc<str>,
    /// The groups of marker words in the value.
    pub flags: Flags,
}

/// An element.
#[derive(Clone)]
pub struct Node {
    /// The tag.
    pub tag: Name,
    /// The text before the first child.
    pub text: Option<Rc<str>>,
    /// The text after the element.
    pub tail: Option<Rc<str>>,
    attributes: Option<Rc<Vec<Attribute>>>,
    parent: Option<Id>,
    previous: Option<Id>,
    next: Option<Id>,
    first: Option<Id>,
    last: Option<Id>,
}

/// All elements of a run.
pub struct Dom {
    nodes: Vec<Node>,
    /// The names that the elements use.
    pub names: Names,
}

/// An iterator that has already found its next element, like those of lxml.
pub struct Walk<F> {
    top: Id,
    next: Option<Id>,
    wanted: F,
}

impl<F: Fn(Name) -> bool> Walk<F> {
    /// The next element.
    pub fn step(&mut self, dom: &Dom) -> Option<Id> {
        let current = self.next?;
        self.next = dom.find_from(self.top, current, &self.wanted);
        Some(current)
    }
}

/// Text and an optional second text, where nothing stays nothing.
pub fn join(first: Option<&str>, second: Option<&str>) -> Option<Rc<str>> {
    match (first, second) {
        (None, None) => None,
        (Some(text), None) | (None, Some(text)) => Some(text.into()),
        (Some(first), Some(second)) => Some([first, second].concat().into()),
    }
}

/// Whether the text is there and not empty.
pub fn filled(text: &Option<Rc<str>>) -> Option<&Rc<str>> {
    text.as_ref().filter(|text| !text.is_empty())
}

impl Dom {
    /// An empty set of elements.
    pub fn new() -> Self {
        Dom {
            nodes: Vec::with_capacity(4096),
            names: Names::default(),
        }
    }

    /// Create an element.
    pub fn create(&mut self, tag: Name) -> Id {
        self.push(Node {
            tag,
            text: None,
            tail: None,
            attributes: None,
            parent: None,
            previous: None,
            next: None,
            first: None,
            last: None,
        })
    }

    fn push(&mut self, node: Node) -> Id {
        self.nodes.push(node);
        (self.nodes.len() - 1) as Id
    }

    /// Create an element at the end of another one.
    pub fn create_in(&mut self, parent: Id, tag: Name) -> Id {
        let id = self.create(tag);
        self.append(parent, id);
        id
    }

    /// An element.
    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }

    /// An element to change.
    pub fn edit(&mut self, id: Id) -> &mut Node {
        &mut self.nodes[id as usize]
    }

    /// The tag.
    pub fn tag(&self, id: Id) -> Name {
        self.node(id).tag
    }

    /// The text, or nothing.
    pub fn text(&self, id: Id) -> Option<&str> {
        self.node(id).text.as_deref()
    }

    /// The tail, or nothing.
    pub fn tail(&self, id: Id) -> Option<&str> {
        self.node(id).tail.as_deref()
    }

    /// The parent.
    pub fn parent(&self, id: Id) -> Option<Id> {
        self.node(id).parent
    }

    /// The tag of the parent.
    pub fn parent_tag(&self, id: Id) -> Option<Name> {
        self.parent(id).map(|parent| self.tag(parent))
    }

    /// The element before.
    pub fn previous(&self, id: Id) -> Option<Id> {
        self.node(id).previous
    }

    /// The element after.
    pub fn next(&self, id: Id) -> Option<Id> {
        self.node(id).next
    }

    /// The first child.
    pub fn first(&self, id: Id) -> Option<Id> {
        self.node(id).first
    }

    /// The last child.
    pub fn last(&self, id: Id) -> Option<Id> {
        self.node(id).last
    }

    /// Whether the element has no children.
    pub fn is_leaf(&self, id: Id) -> bool {
        self.node(id).first.is_none()
    }

    /// The children.
    pub fn children(&self, id: Id) -> impl Iterator<Item = Id> {
        std::iter::successors(self.first(id), |id| self.next(*id))
    }

    /// The children as a list.
    pub fn child_list(&self, id: Id) -> Vec<Id> {
        self.children(id).collect()
    }

    /// `len(element)`.
    pub fn count(&self, id: Id) -> usize {
        self.children(id).count()
    }

    /// The parent, its parent, and so on.
    pub fn ancestors(&self, id: Id) -> impl Iterator<Item = Id> {
        std::iter::successors(self.parent(id), |id| self.parent(*id))
    }

    /// Whether an ancestor has one of the tags.
    pub fn is_inside(&self, id: Id, tags: Set) -> bool {
        self.ancestors(id).any(|id| tags.has(self.tag(id)))
    }

    /// The top element.
    pub fn root(&self, id: Id) -> Id {
        self.ancestors(id).last().unwrap_or(id)
    }

    fn after(&self, top: Id, id: Id) -> Option<Id> {
        if let Some(first) = self.first(id) {
            return Some(first);
        }
        let mut current = id;
        while current != top {
            if let Some(next) = self.next(current) {
                return Some(next);
            }
            current = self.parent(current)?;
        }
        None
    }

    fn find_from(&self, top: Id, id: Id, wanted: &impl Fn(Name) -> bool) -> Option<Id> {
        let mut current = self.after(top, id)?;
        while !wanted(self.tag(current)) {
            current = self.after(top, current)?;
        }
        Some(current)
    }

    /// The element and everything below it.
    pub fn all(&self, top: Id) -> impl Iterator<Item = Id> {
        std::iter::successors(Some(top), move |id| self.after(top, *id))
    }

    /// Everything below the element.
    pub fn below(&self, top: Id) -> impl Iterator<Item = Id> {
        self.all(top).skip(1)
    }

    /// The elements below with a tag.
    pub fn find(&self, top: Id, tag: Name) -> impl Iterator<Item = Id> {
        self.below(top).filter(move |id| self.tag(*id) == tag)
    }

    /// `element.iter(...)`.
    pub fn walk<F: Fn(Name) -> bool>(&self, top: Id, wanted: F) -> Walk<F> {
        let next = if wanted(self.tag(top)) {
            Some(top)
        } else {
            self.find_from(top, top, &wanted)
        };
        Walk { top, next, wanted }
    }

    /// `element.iterdescendants(...)`.
    pub fn walk_below<F: Fn(Name) -> bool>(&self, top: Id, wanted: F) -> Walk<F> {
        Walk {
            top,
            next: self.find_from(top, top, &wanted),
            wanted,
        }
    }

    /// The attributes.
    pub fn attributes(&self, id: Id) -> &[Attribute] {
        self.node(id).attributes.as_ref().map_or(&[], |list| list)
    }

    /// An attribute.
    pub fn attribute(&self, id: Id, name: Name) -> Option<&Attribute> {
        self.attributes(id)
            .iter()
            .find(|attribute| attribute.name == name)
    }

    /// The value of an attribute.
    pub fn get(&self, id: Id, name: Name) -> Option<&Rc<str>> {
        self.attribute(id, name).map(|attribute| &attribute.value)
    }

    /// The value of an attribute, or an empty text.
    pub fn value(&self, id: Id, name: Name) -> &str {
        self.get(id, name).map_or("", |value| value)
    }

    /// Set an attribute.
    pub fn set(&mut self, id: Id, name: Name, value: Rc<str>) {
        let list = Rc::make_mut(self.edit(id).attributes.get_or_insert_default());
        match list.iter_mut().find(|attribute| attribute.name == name) {
            Some(attribute) => (attribute.value, attribute.flags) = (value, Flags::NONE),
            None => list.push(Attribute {
                name,
                value,
                flags: Flags::NONE,
            }),
        }
    }

    /// Replace all attributes.
    pub fn set_attributes(&mut self, id: Id, list: Vec<Attribute>) {
        self.edit(id).attributes = if list.is_empty() {
            None
        } else {
            Some(Rc::new(list))
        };
    }

    /// Copy all attributes of another element.
    pub fn share_attributes(&mut self, id: Id, source: Id) {
        self.edit(id).attributes = self.node(source).attributes.clone();
    }

    /// Remove all attributes.
    pub fn clear_attributes(&mut self, id: Id) {
        self.edit(id).attributes = None;
    }

    /// Remove the attributes that are not wanted.
    pub fn keep_attributes(&mut self, id: Id, wanted: impl Fn(&Attribute) -> bool) {
        if !self.attributes(id).iter().all(&wanted) {
            let kept = self
                .attributes(id)
                .iter()
                .filter(|attribute| wanted(attribute))
                .cloned()
                .collect();
            self.set_attributes(id, kept);
        }
    }

    fn unlink(&mut self, id: Id) {
        let Node {
            parent,
            previous,
            next,
            ..
        } = *self.node(id);
        match previous {
            Some(previous) => self.edit(previous).next = next,
            None => _ = parent.map(|parent| self.edit(parent).first = next),
        }
        match next {
            Some(next) => self.edit(next).previous = previous,
            None => _ = parent.map(|parent| self.edit(parent).last = previous),
        }
        let node = self.edit(id);
        (node.parent, node.previous, node.next) = (None, None, None);
    }

    fn place(&mut self, id: Id, parent: Id, previous: Option<Id>, next: Option<Id>) {
        let node = self.edit(id);
        (node.parent, node.previous, node.next) = (Some(parent), previous, next);
        match previous {
            Some(previous) => self.edit(previous).next = Some(id),
            None => self.edit(parent).first = Some(id),
        }
        match next {
            Some(next) => self.edit(next).previous = Some(id),
            None => self.edit(parent).last = Some(id),
        }
    }

    /// `parent.append(element)`.
    pub fn append(&mut self, parent: Id, id: Id) {
        self.unlink(id);
        let last = self.last(parent);
        self.place(id, parent, last, None);
    }

    /// `parent.insert(0, element)` and the like: put the element before a child, or at the end.
    pub fn insert(&mut self, parent: Id, id: Id, next: Option<Id>) {
        match next {
            Some(next) => self.insert_before(next, id),
            None => self.append(parent, id),
        }
    }

    /// `sibling.addprevious(element)`.
    pub fn insert_before(&mut self, sibling: Id, id: Id) {
        if sibling == id {
            return;
        }
        self.unlink(id);
        if let Some(parent) = self.parent(sibling) {
            let previous = self.previous(sibling);
            self.place(id, parent, previous, Some(sibling));
        }
    }

    /// The text or the tail of an element.
    pub fn slot(&mut self, id: Id, is_text: bool) -> &mut Option<Rc<str>> {
        let node = self.edit(id);
        if is_text {
            &mut node.text
        } else {
            &mut node.tail
        }
    }

    /// Add text at the end of an element.
    pub fn add_text(&mut self, id: Id, text: Rc<str>) {
        let last = self.last(id);
        let slot = self.slot(last.unwrap_or(id), last.is_none());
        *slot = join(slot.as_deref(), Some(&text));
    }

    fn add_text_before(&mut self, id: Id, parent: Id, text: Option<Rc<str>>) {
        let Some(text) = text else { return };
        let slot = match self.previous(id) {
            Some(previous) => &mut self.edit(previous).tail,
            None => &mut self.edit(parent).text,
        };
        *slot = join(slot.as_deref(), Some(&text));
    }

    /// `delete_element`.
    pub fn delete(&mut self, id: Id, keep_tail: bool) {
        let Some(parent) = self.parent(id) else {
            return;
        };
        if keep_tail && let Some(tail) = filled(&self.node(id).tail).cloned() {
            self.add_text_before(id, parent, Some(tail));
        }
        self.unlink(id);
    }

    /// `strip_tags`: remove elements below the top, but not what they hold.
    pub fn strip_tags(&mut self, top: Id, wanted: impl Fn(Name) -> bool) {
        let mut current = self.after(top, top);
        while let Some(id) = current {
            if !wanted(self.tag(id)) {
                current = self.after(top, id);
                continue;
            }
            current = match self.first(id) {
                Some(first) => Some(first),
                None => self.after(top, id),
            };
            self.dissolve(id);
        }
    }

    fn dissolve(&mut self, id: Id) {
        let Some(parent) = self.parent(id) else {
            return;
        };
        let (text, tail) = (self.edit(id).text.take(), self.edit(id).tail.take());
        self.add_text_before(id, parent, text);
        for child in self.child_list(id) {
            self.insert_before(id, child);
        }
        self.add_text_before(id, parent, tail);
        self.unlink(id);
    }

    /// `strip_elements`: remove elements below the top with all they hold.
    pub fn strip_elements(&mut self, top: Id, wanted: impl Fn(Name) -> bool, with_tail: bool) {
        let mut current = self.after(top, top);
        while let Some(id) = current {
            if !wanted(self.tag(id)) {
                current = self.after(top, id);
                continue;
            }
            current = self.after_subtree(top, id);
            let (tail, parent) = (self.edit(id).tail.take(), self.parent(id));
            if let (false, Some(parent)) = (with_tail, parent) {
                self.add_text_before(id, parent, tail);
            }
            self.unlink(id);
        }
    }

    /// The first element after all that an element holds.
    pub fn after_subtree(&self, top: Id, id: Id) -> Option<Id> {
        let mut current = id;
        while current != top {
            if let Some(next) = self.next(current) {
                return Some(next);
            }
            current = self.parent(current)?;
        }
        None
    }

    /// `copy.deepcopy(element)`.
    pub fn copy(&mut self, top: Id) -> Id {
        let copy = self.copy_node(top);
        let mut current = top;
        let mut parent = copy;
        loop {
            if let Some(first) = self.first(current) {
                current = first;
                let id = self.copy_node(current);
                (
                    self.edit(id).parent,
                    self.edit(parent).first,
                    self.edit(parent).last,
                ) = (Some(parent), Some(id), Some(id));
                parent = id;
                continue;
            }
            while current != top && self.next(current).is_none() {
                let Some(up) = self.parent(current) else {
                    return copy;
                };
                current = up;
                parent = self.parent(parent).unwrap_or(copy);
            }
            let (false, Some(next)) = (current == top, self.next(current)) else {
                return copy;
            };
            current = next;
            let id = self.copy_node(current);
            let above = self.parent(parent);
            let node = self.edit(id);
            (node.parent, node.previous) = (above, Some(parent));
            self.edit(parent).next = Some(id);
            if let Some(above) = above {
                self.edit(above).last = Some(id);
            }
            parent = id;
        }
    }

    fn copy_node(&mut self, id: Id) -> Id {
        let node = Node {
            parent: None,
            previous: None,
            next: None,
            first: None,
            last: None,
            ..self.node(id).clone()
        };
        self.push(node)
    }

    /// Call a function for every piece of `itertext()`.
    pub fn each_text<'a>(&'a self, top: Id, mut call: impl FnMut(&'a str)) {
        if let Some(text) = self.text(top) {
            call(text);
        }
        let mut current = self.first(top);
        while let Some(id) = current {
            if let Some(text) = self.text(id) {
                call(text);
            }
            current = self.first(id);
            let mut up = id;
            while current.is_none() && up != top {
                if let Some(tail) = self.tail(up) {
                    call(tail);
                }
                current = self.next(up);
                if current.is_none() {
                    let Some(parent) = self.parent(up) else {
                        return;
                    };
                    up = parent;
                }
            }
        }
    }

    /// `"".join(element.itertext())`, the same as `text_content()`.
    pub fn content(&self, top: Id) -> String {
        let mut out = String::new();
        self.each_text(top, |text| out.push_str(text));
        out
    }

    /// `" ".join(element.itertext())`.
    pub fn spaced_content(&self, top: Id) -> String {
        let (mut out, mut first) = (String::new(), true);
        self.each_text(top, |text| {
            if !std::mem::take(&mut first) {
                out.push(' ');
            }
            out.push_str(text);
        });
        out
    }

    /// `len(text_content())`.
    pub fn content_len(&self, top: Id) -> usize {
        let mut len = 0;
        self.each_text(top, |text| len += text::len(text));
        len
    }

    /// `len(trim(text_content()))`.
    pub fn trimmed_len(&self, top: Id) -> usize {
        let mut len = text::TrimmedLen::default();
        self.each_text(top, |text| len.add(text));
        len.get()
    }

    /// Whether the element holds any text, even an empty one.
    pub fn holds_any_text(&self, top: Id) -> bool {
        let mut found = false;
        self.each_text(top, |_| found = true);
        found
    }

    /// Whether the element holds text that shows.
    pub fn has_text(&self, top: Id) -> bool {
        let mut found = false;
        self.each_text(top, |text| found = found || text::is_visible(Some(text)));
        found
    }
}
