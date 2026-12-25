//! Compares a path with a whole pattern, in the same order as Python's regular expressions.

use crate::glob::Glob;
use crate::path::Path;

/// What stands between two parts of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    /// `/`
    Slash,
    /// `(?:/.+)?/`
    Deep,
}

/// What the end of a pattern takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// `/`
    Slash,
    /// `(?:/|$)`
    Boundary,
    /// `/?$`
    LastSlash,
}

/// The parts of a pattern.
#[derive(Debug, PartialEq, Eq)]
pub struct Parts {
    /// Whether the first part can be anywhere: `^(?:.+/)?`
    pub is_anywhere: bool,
    pub first: Glob,
    pub rest: Vec<(Joint, Glob)>,
    pub end: End,
    /// Whether the slash at the end is a named group.
    pub is_marked: bool,
}

/// A regular expression that Rust understands.
#[derive(Debug, PartialEq, Eq)]
pub enum Program {
    /// `.`
    Anything,
    /// A slash, which can be a named group.
    InDirectory {
        is_marked: bool,
    },
    Parts(Parts),
}

/// How a pattern fits a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The named group for directories took part.
    Directory,
    Plain,
}

impl Fit {
    fn new(is_directory: bool) -> Self {
        if is_directory {
            Self::Directory
        } else {
            Self::Plain
        }
    }
}

impl Program {
    /// Finds the pattern in a path without line breaks.
    pub fn find(&self, path: &Path<'_>) -> Option<Fit> {
        match self {
            Self::Anything => (!path.text.is_empty()).then_some(Fit::Plain),
            Self::InDirectory { is_marked } => (path.last() > 0).then(|| Fit::new(*is_marked)),
            Self::Parts(parts) => parts.find(path),
        }
    }
}

impl Parts {
    fn find(&self, path: &Path<'_>) -> Option<Fit> {
        let start = if path.is_empty(0) { 2 } else { 1 };
        let last = if self.is_anywhere { path.last() } else { 0 };
        let mut places = (start..=last).rev().chain([0]);
        if self.rest.is_empty() {
            let is_fit =
                |number: &usize| path.part(*number).is_some_and(|part| self.first.fits(part));
            return places
                .filter(is_fit)
                .find_map(|number| self.end(path, number));
        }
        let mut dead = Dead::new(self, path);
        places.find_map(|number| self.find_from(path, 0, number, &mut dead))
    }

    /// Compares the pattern from part `own` on with the path from part `number` on.
    fn find_from(
        &self,
        path: &Path<'_>,
        mut own: usize,
        mut number: usize,
        dead: &mut Dead,
    ) -> Option<Fit> {
        loop {
            let glob = match own {
                0 => &self.first,
                _ => &self.rest.get(own - 1)?.1,
            };
            if !glob.fits(path.part(number)?) {
                return None;
            }
            match self.rest.get(own) {
                None => return self.end(path, number),
                Some((Joint::Slash, _)) => number += 1,
                Some((Joint::Deep, _)) => return self.find_deep(path, own, number, dead),
            }
            own += 1;
        }
    }

    /// Lets the next part of the pattern be as far right as possible.
    fn find_deep(
        &self,
        path: &Path<'_>,
        own: usize,
        number: usize,
        dead: &mut Dead,
    ) -> Option<Fit> {
        if !dead.is_new(own, number) {
            return None;
        }
        let start = number + if path.is_empty(number + 1) { 3 } else { 2 };
        (start..=path.last())
            .rev()
            .chain([number + 1])
            .find_map(|next| self.find_from(path, own + 1, next, dead))
    }

    fn end(&self, path: &Path<'_>, number: usize) -> Option<Fit> {
        let is_last = number == path.last();
        match self.end {
            End::Slash => (!is_last).then(|| Fit::new(self.is_marked)),
            End::Boundary => Some(Fit::new(!is_last && self.is_marked)),
            End::LastSlash => {
                let is_before_last = number + 1 == path.last() && path.text.ends_with('/');
                (is_last || is_before_last).then_some(Fit::Plain)
            }
        }
    }
}

/// Places that were tried without success, so that several `**` can not try them again and again.
#[derive(Debug)]
struct Dead {
    tried: Vec<bool>,
    width: usize,
}

impl Dead {
    fn new(parts: &Parts, path: &Path<'_>) -> Self {
        let deep = parts.rest.iter().filter(|(joint, _)| *joint == Joint::Deep);
        let is_needed = deep.count() + usize::from(parts.is_anywhere) > 1;
        let width = if is_needed { path.last() + 1 } else { 0 };
        Self {
            tried: vec![false; width * parts.rest.len()],
            width,
        }
    }

    fn is_new(&mut self, own: usize, number: usize) -> bool {
        match self.tried.get_mut(own * self.width + number) {
            Some(is_tried) if self.width > 0 => !std::mem::replace(is_tried, true),
            _ => true,
        }
    }
}
