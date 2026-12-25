//! Compares one part of a path with one part of a pattern.

/// A set of characters, such as `[!a-z_]`.
#[derive(Debug, PartialEq, Eq)]
pub struct Set {
    pub is_negated: bool,
    pub ranges: Vec<(char, char)>,
}

impl Set {
    /// Whether the set has a character.
    pub fn has(&self, wanted: char) -> bool {
        let is_found = self
            .ranges
            .iter()
            .any(|(first, last)| (*first..=*last).contains(&wanted));
        is_found != self.is_negated
    }
}

/// A piece of a pattern between two slashes.
#[derive(Debug, PartialEq, Eq)]
pub enum Atom {
    /// The text itself.
    Text(String),
    /// One character of any kind.
    Any,
    /// Any number of characters.
    Star,
    /// One character of a set.
    OneOf(Set),
}

impl Atom {
    /// How many bytes the atom takes from the start of `text`. A star takes nothing here.
    fn length_at(&self, text: &str) -> Option<usize> {
        let first = || text.chars().next();
        match self {
            Self::Text(own) => text.starts_with(own.as_str()).then_some(own.len()),
            Self::Any => first().map(char::len_utf8),
            Self::Star => Some(0),
            Self::OneOf(set) => first().filter(|c| set.has(*c)).map(char::len_utf8),
        }
    }
}

/// A pattern for one part of a path.
#[derive(Debug, PartialEq, Eq)]
pub enum Glob {
    /// Any part that is not empty.
    Full,
    /// This text.
    Exact(String),
    /// Any part that starts with this text.
    Prefix(String),
    /// Any part that ends with this text.
    Suffix(String),
    Atoms(Vec<Atom>),
}

impl Glob {
    /// Chooses the fastest way to compare.
    pub fn new(mut atoms: Vec<Atom>) -> Self {
        match atoms.as_mut_slice() {
            [] => Self::Exact(String::new()),
            [Atom::Text(text)] => Self::Exact(std::mem::take(text)),
            [Atom::Text(text), Atom::Star] => Self::Prefix(std::mem::take(text)),
            [Atom::Star, Atom::Text(text)] => Self::Suffix(std::mem::take(text)),
            _ => Self::Atoms(atoms),
        }
    }

    /// Whether the whole part fits the pattern.
    pub fn fits(&self, part: &[u8]) -> bool {
        match self {
            Self::Full => !part.is_empty(),
            Self::Exact(text) => part.last() == text.as_bytes().last() && part == text.as_bytes(),
            Self::Prefix(text) => part.starts_with(text.as_bytes()),
            Self::Suffix(text) => {
                part.last() == text.as_bytes().last() && part.ends_with(text.as_bytes())
            }
            Self::Atoms(atoms) => std::str::from_utf8(part).is_ok_and(|part| fits(atoms, part)),
        }
    }
}

/// Compares from left to right. After a difference, only the last star has to take one more character.
fn fits(atoms: &[Atom], part: &str) -> bool {
    let (mut at, mut rest) = (0, part);
    let mut star: Option<(usize, &str)> = None;
    loop {
        let atom = atoms.get(at);
        if atom.is_none() && rest.is_empty() {
            return true;
        }
        if matches!(atom, Some(Atom::Star)) {
            star = Some((at + 1, rest));
        }
        let next = atom
            .and_then(|atom| atom.length_at(rest))
            .and_then(|length| rest.get(length..));
        if let Some(next) = next {
            (at, rest) = (at + 1, next);
            continue;
        }
        let Some((after, from)) = star else {
            return false;
        };
        let mut left = from.chars();
        if left.next().is_none() {
            return false;
        }
        star = Some((after, left.as_str()));
        (at, rest) = (after, left.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(own: &str) -> Atom {
        Atom::Text(own.to_owned())
    }

    #[test]
    fn stars_take_as_much_as_needed() {
        let glob = Glob::new(vec![text("a"), Atom::Star, text("ab"), Atom::Star]);
        assert!(glob.fits(b"aaab"));
        assert!(glob.fits(b"aabx"));
        assert!(!glob.fits(b"ab"));
        assert!(!Glob::new(vec![Atom::Star, Atom::Any, Atom::Any]).fits("é".as_bytes()));
        assert!(Glob::new(vec![Atom::Star, Atom::Any, Atom::Any]).fits("éé".as_bytes()));
    }

    #[test]
    fn simple_shapes_are_noticed() {
        assert_eq!(Glob::new(Vec::new()), Glob::Exact(String::new()));
        assert_eq!(
            Glob::new(vec![Atom::Star, text(".py")]),
            Glob::Suffix(".py".to_owned())
        );
        assert!(!Glob::Full.fits(b""));
    }
}
