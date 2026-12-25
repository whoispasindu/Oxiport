//! Reads the regular expressions that the original makes from patterns. Others are left to Python.

use crate::glob::{Atom, Glob, Set};
use crate::program::{End, Joint, Parts, Program};

const ANYWHERE: &str = "^(?:.+/)?";
const DEEP: &str = "(?:/.+)?/";
const MARK: &str = "(?P<ps_d>/)";
const MARK_OR_END: &str = "(?:(?P<ps_d>/)|$)";
/// More parts than this are left to Python.
const MOST_PARTS: usize = 200;

/// Reads a regular expression.
pub fn read(text: &str) -> Option<Program> {
    match text {
        "." => return Some(Program::Anything),
        "/" => return Some(Program::InDirectory { is_marked: false }),
        MARK => return Some(Program::InDirectory { is_marked: true }),
        _ => (),
    }
    let anywhere = text.strip_prefix(ANYWHERE);
    let mut reader = Reader {
        rest: anywhere.or_else(|| text.strip_prefix('^'))?,
    };
    let first = reader.glob()?;
    let mut rest = Vec::new();
    loop {
        if let Some((end, is_marked)) = reader.end() {
            return Some(Program::Parts(Parts {
                is_anywhere: anywhere.is_some(),
                first,
                rest,
                end,
                is_marked,
            }));
        }
        if rest.len() > MOST_PARTS {
            return None;
        }
        let joint = if reader.take(DEEP) {
            Joint::Deep
        } else if reader.take("/") {
            Joint::Slash
        } else {
            return None;
        };
        rest.push((joint, reader.glob()?));
    }
}

struct Reader<'t> {
    rest: &'t str,
}

impl Reader<'_> {
    fn take(&mut self, wanted: &str) -> bool {
        let rest = self.rest.strip_prefix(wanted);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn end(&self) -> Option<(End, bool)> {
        match self.rest {
            "/" => Some((End::Slash, false)),
            MARK => Some((End::Slash, true)),
            "(?:/|$)" => Some((End::Boundary, false)),
            MARK_OR_END => Some((End::Boundary, true)),
            "/?$" => Some((End::LastSlash, false)),
            _ => None,
        }
    }

    /// Reads everything up to the next slash or group.
    fn glob(&mut self) -> Option<Glob> {
        if self.take("[^/]+") {
            return Some(Glob::Full);
        }
        let mut atoms = Vec::new();
        let mut text = String::new();
        while let Some(atom) = self.atom()? {
            if let Atom::Text(more) = atom {
                text.push_str(&more);
                continue;
            }
            if !text.is_empty() {
                atoms.push(Atom::Text(std::mem::take(&mut text)));
            }
            if atom != Atom::Star || atoms.last() != Some(&Atom::Star) {
                atoms.push(atom);
            }
        }
        if !text.is_empty() {
            atoms.push(Atom::Text(text));
        }
        Some(Glob::new(atoms))
    }

    /// The next atom, or `Some(None)` where the part ends.
    fn atom(&mut self) -> Option<Option<Atom>> {
        let mut left = self.rest.chars();
        let atom = match left.next() {
            None | Some('/' | '(') => return Some(None),
            Some('\\') => {
                let escaped = left.next().filter(|c| !c.is_alphanumeric())?;
                Atom::Text(escaped.to_string())
            }
            Some('[') => {
                self.rest = left.as_str();
                let atom = self.set()?;
                left = self.rest.chars();
                atom
            }
            Some('.' | '^' | '$' | '*' | '+' | '?' | '{' | '}' | '|' | ')') => return None,
            Some(other) => Atom::Text(other.to_string()),
        };
        self.rest = left.as_str();
        let is_repeated = self.rest.starts_with(['*', '+', '?', '{']);
        (!is_repeated).then_some(Some(atom))
    }

    /// Reads a set like Python does, after its opening bracket.
    fn set(&mut self) -> Option<Atom> {
        if self.take("^/]*") {
            return Some(Atom::Star);
        }
        if self.take("^/]") {
            return Some(Atom::Any);
        }
        let is_negated = self.take("^");
        let mut ranges = Vec::new();
        while ranges.is_empty() || !self.take("]") {
            let first = self.character()?;
            let mut last = first;
            if self.rest.starts_with('-') && !self.rest.starts_with("-]") {
                self.take("-");
                last = self.character()?;
            }
            ranges.push((first, last));
        }
        let set = Set { is_negated, ranges };
        (!set.has('/')).then_some(Atom::OneOf(set))
    }

    fn character(&mut self) -> Option<char> {
        let mut left = self.rest.chars();
        let mut found = left.next()?;
        if found == '\\' {
            found = left.next().filter(|c| *c == '\\')?;
        }
        self.rest = left.as_str();
        Some(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::Bounds;
    use crate::program::Fit;

    fn find(regex: &str, text: &str) -> Option<Fit> {
        read(regex)?.find(&Bounds::default().split(text))
    }

    #[test]
    fn ordinary_patterns_are_read() {
        let python = r"^(?:.+/)?[^/]*\.py(?:(?P<ps_d>/)|$)";
        assert_eq!(find(python, "a/b.py"), Some(Fit::Plain));
        assert_eq!(find(python, "a.py/b.py"), Some(Fit::Plain));
        assert_eq!(find(python, "a.py/b.c"), Some(Fit::Directory));
        assert_eq!(find(python, "a.pyc"), None);
        assert_eq!(find(r"^a(?:/.+)?/b(?:/|$)", "a/x/y/b"), Some(Fit::Plain));
        assert_eq!(find(r"^a(?:/.+)?/b(?:/|$)", "a//b"), None);
        assert_eq!(find(r"^[^/]+/?$", "a/"), Some(Fit::Plain));
        assert_eq!(find(r"^[^/]+/?$", "a/b"), None);
    }

    #[test]
    fn sets_are_read_like_in_python() {
        assert!(find(r"^[]a](?:/|$)", "]").is_some());
        assert!(find(r"^[^]a][a-](?:/|$)", "b-").is_none());
        assert!(find(r"^[a-c\\-](?:/|$)", "\\").is_some());
        assert_eq!(read(r"^[^a](?:/|$)"), None);
        assert_eq!(read(r"^[+-9](?:/|$)"), None);
    }

    #[test]
    fn other_expressions_are_left_to_python() {
        for regex in [
            "",
            "a",
            "^a",
            "^a+(?:/|$)",
            r"^\d(?:/|$)",
            "^a|b(?:/|$)",
            "^(a)(?:/|$)",
        ] {
            assert_eq!(read(regex), None, "{regex}");
        }
    }
}
