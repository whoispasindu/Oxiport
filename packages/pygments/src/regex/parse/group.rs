//! Groups, and what can follow `(?`.

use super::super::node::{Look, Node};
use super::{DOTALL, IGNORE_CASE, MULTILINE, Parser, UNICODE, VERBOSE};

impl<'a> Parser<'a> {
    /// The flags for the whole pattern at its start, such as `(?s)`.
    pub fn global_flags(&mut self) -> Option<()> {
        if !self.take("(?") {
            return Some(());
        }
        let flags = self.flag_letters()?;
        if flags != 0 && self.take(")") {
            self.flags |= flags;
        } else {
            self.at = 0;
        }
        Some(())
    }

    /// A group, or None inside for a comment. The parenthesis has been read.
    #[expect(clippy::option_option, reason = "the outer one refuses the pattern")]
    pub fn group(&mut self) -> Option<Option<Node>> {
        if self.take("?#") {
            return self.skip_comment(')')?.then_some(None);
        }
        let node = if !self.take("?") {
            self.numbered()?
        } else if self.take(":") {
            self.inside()?
        } else if self.take("P<") {
            let name = self.name('>')?;
            if self.names.insert(name, self.groups + 1).is_some() {
                return None;
            }
            self.numbered()?
        } else if self.take("P=") {
            let name = self.name(')')?;
            return self.same_as(*self.names.get(name)?).map(Some);
        } else if self.take("=") {
            self.look(false)?
        } else if self.take("!") {
            self.look(true)?
        } else if self.take("<=") {
            self.look_back(false)?
        } else if self.take("<!") {
            self.look_back(true)?
        } else {
            self.with_flags()?
        };
        Some(Some(node))
    }

    fn inside(&mut self) -> Option<Node> {
        let node = match self.either()? {
            node @ (Node::At(_) | Node::Repeat(_)) => Node::Join(vec![node]),
            node => node,
        };
        self.take(")").then_some(node)
    }

    fn numbered(&mut self) -> Option<Node> {
        self.groups += 1;
        let number = self.groups;
        self.open.push(number);
        let node = self.inside()?;
        self.open.pop();
        Some(Node::Group(number, Box::new(node)))
    }

    fn name(&mut self, end: char) -> Option<&'a str> {
        let name = self.take_while(usize::MAX, |ch| ch.is_ascii_alphanumeric() || ch == '_');
        let is_valid = name.starts_with(|ch: char| !ch.is_ascii_digit());
        (is_valid && self.next() == Some(end)).then_some(name)
    }

    fn look(&mut self, negate: bool) -> Option<Node> {
        let groups = self.groups;
        let node = self.inside()?;
        let back = 0;
        if negate && self.has_leaks && self.groups > groups {
            return None;
        }
        Some(Node::Look(Box::new(Look { node, negate, back })))
    }

    fn look_back(&mut self, negate: bool) -> Option<Node> {
        let outer = self.groups_before_look;
        let groups = self.groups;
        self.groups_before_look = outer.or(Some(groups));
        let node = self.inside()?;
        self.groups_before_look = outer;
        if negate && self.has_leaks && self.groups > groups {
            return None;
        }
        let back = node.width()?;
        Some(Node::Look(Box::new(Look { node, negate, back })))
    }

    /// A group with its own flags, such as `(?i:...)`.
    fn with_flags(&mut self) -> Option<Node> {
        let outer = self.flags;
        let added = self.flag_letters()?;
        let removed = if self.take("-") {
            self.flag_letters().filter(|&flags| flags != 0)?
        } else {
            0
        };
        if !self.take(":") || (added | removed) & UNICODE != 0 || added & removed != 0 {
            return None;
        }
        self.flags = (outer | added) & !removed;
        let node = self.inside();
        self.flags = outer;
        node
    }

    fn flag_letters(&mut self) -> Option<i32> {
        self.take_while(9, |ch| ch.is_ascii_alphabetic())
            .chars()
            .try_fold(0, |flags, ch| {
                Some(
                    flags
                        | match ch {
                            'i' => IGNORE_CASE,
                            'm' => MULTILINE,
                            's' => DOTALL,
                            'u' => UNICODE,
                            'x' => VERBOSE,
                            _ => return None,
                        },
                )
            })
    }
}
