//! Runs of `*` and `_`, and what they can do between the characters around them.

use super::{Stashed, lookup, placeholder};
use crate::chars::{is_space, is_word};
use crate::text::{ETX, STX, char_at, char_before, part, run_of};
use crate::tree::Tree;

/// Whether a run can open or close an element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Start,
    End,
    Both,
}

/// The text that is searched, and what the placeholders in it stand for.
pub struct Scene<'a> {
    pub text: &'a str,
    pub tree: &'a mut Tree,
    pub stashed: &'a [Stashed],
}

impl Scene<'_> {
    /// Where the placeholder of a line break ends that starts at an index.
    fn break_end(&self, at: usize) -> Option<usize> {
        let (number, end) = placeholder(self.text, at)?;
        match lookup(self.stashed, number)? {
            Stashed::Element(id) if self.tree.tag(*id) == "br" => Some(end),
            _ => None,
        }
    }

    /// The character in front of an index. A line break is white space.
    fn before(&self, at: usize) -> Option<char> {
        let letter = char_before(self.text, at)?;
        let is_break = letter == ETX
            && part(self.text, 0..at)
                .rfind(STX)
                .is_some_and(|start| self.break_end(start) == Some(at));
        Some(if is_break { ' ' } else { letter })
    }

    /// The character at an index. A line break is white space.
    fn behind(&self, at: usize) -> Option<char> {
        let letter = char_at(self.text, at)?;
        let is_break = letter == STX && self.break_end(at).is_some();
        Some(if is_break { ' ' } else { letter })
    }
}

/// `match_at`: what the run at an index can do, and where it ends.
///
/// `before` replaces the character in front of a run that starts there.
pub fn role(
    scene: &Scene<'_>,
    (letter, is_smart): (u8, bool),
    at: usize,
    before: Option<char>,
) -> Option<(Role, usize)> {
    let own = char::from(letter);
    let end = at + run_of(scene.text, at, letter);
    let before = if at > 0 && scene.text.as_bytes().get(at - 1) == Some(&letter) {
        Some(own)
    } else {
        before.or_else(|| scene.before(at))
    };
    let next = scene.behind(end);
    let can_end = before.is_some_and(|letter| letter != own && !is_space(letter));
    let can_start = next.is_some_and(|letter| !is_space(letter));
    let is_apart = |letter: Option<char>| {
        !is_smart
            || !letter.is_some_and(|letter| {
                letter == own || (is_word(letter) && (letter != '_' || own == '_'))
            })
    };
    match (can_end && is_apart(next), can_start && is_apart(before)) {
        (true, true) => Some((Role::Both, end)),
        (true, _) => Some((Role::End, end)),
        (_, true) => Some((Role::Start, end)),
        _ => None,
    }
}
