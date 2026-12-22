//! Turning a pattern into a tree.

use std::iter::Peekable;
use std::str::Chars;

use super::set::Set;

/// A part of a pattern.
#[derive(Clone, Debug)]
pub enum Node {
    /// One character of a set.
    One(Set),
    /// The end of the text, or the line break at the end of it.
    End,
    /// The parts one after the other.
    All(Vec<Node>),
    /// The first part that lets the rest match.
    Any(Vec<Node>),
    /// A numbered group.
    Group(usize, Box<Node>),
    /// The part between `min` and `max` times, as often as possible.
    Repeat(Box<Node>, u32, Option<u32>),
}

/// The tree of a pattern and how many groups it has, or None if it uses something unknown.
pub fn parse(pattern: &str, ignore_case: bool) -> Option<(Node, usize)> {
    let mut parser = Parser {
        rest: pattern.chars().peekable(),
        groups: 0,
        depth: 0,
        ignore_case,
    };
    let node = parser.alternatives()?;
    parser
        .rest
        .next()
        .is_none()
        .then_some((node, parser.groups))
}

const MAX_DEPTH: usize = 60;

struct Parser<'a> {
    rest: Peekable<Chars<'a>>,
    groups: usize,
    depth: usize,
    ignore_case: bool,
}

impl Parser<'_> {
    fn alternatives(&mut self) -> Option<Node> {
        let mut found = vec![self.sequence()?];
        while self.rest.next_if_eq(&'|').is_some() {
            found.push(self.sequence()?);
        }
        if found.len() == 1 {
            return found.pop();
        }
        Some(Node::Any(found))
    }

    fn sequence(&mut self) -> Option<Node> {
        let mut parts = Vec::new();
        while let Some(&c) = self.rest.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let item = self.item()?;
            parts.push(self.repeated(item)?);
        }
        Some(Node::All(parts))
    }

    fn item(&mut self) -> Option<Node> {
        match self.rest.next()? {
            '(' => self.group(),
            '[' => Some(Node::One(self.class()?)),
            '\\' => {
                let c = self.rest.next()?;
                Some(Node::One(self.escape(c)?))
            }
            '$' => Some(Node::End),
            '.' => {
                let mut set = Set::default();
                set.add('\n');
                set.negate();
                Some(Node::One(set))
            }
            '^' | '*' | '+' | '?' | '{' => None,
            c => Some(Node::One(self.single(c))),
        }
    }

    fn single(&self, c: char) -> Set {
        let mut set = Set::default();
        self.add_range(&mut set, c, c);
        set
    }

    fn add_range(&self, set: &mut Set, low: char, high: char) {
        set.add_range(low, high);
        if self.ignore_case {
            set.add_cases(low, high);
        }
    }

    fn escape(&self, c: char) -> Option<Set> {
        let mut set = Set::default();
        if set.add_class(c.to_ascii_lowercase()) {
            if c.is_ascii_uppercase() {
                set.negate();
            }
            return Some(set);
        }
        Some(self.single(literal_escape(c)?))
    }

    fn group(&mut self) -> Option<Node> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let number = if self.rest.next_if_eq(&'?').is_some() {
            self.rest.next_if_eq(&':')?;
            None
        } else {
            self.groups += 1;
            Some(self.groups)
        };
        let inner = self.alternatives()?;
        self.rest.next_if_eq(&')')?;
        self.depth -= 1;
        Some(match number {
            Some(number) => Node::Group(number, Box::new(inner)),
            None => inner,
        })
    }

    fn class(&mut self) -> Option<Set> {
        let mut set = Set::default();
        let negated = self.rest.next_if_eq(&'^').is_some();
        let mut first = true;
        loop {
            let c = match self.rest.next()? {
                ']' if !first => break,
                '\\' => {
                    let c = self.rest.next()?;
                    if set.add_class(c) {
                        first = false;
                        if self.rest.peek() == Some(&'-') {
                            return None;
                        }
                        continue;
                    }
                    literal_escape(c)?
                }
                '[' => return None,
                c => c,
            };
            first = false;
            let high = self.range_end(c)?;
            self.add_range(&mut set, c, high);
        }
        if negated {
            set.negate();
        }
        Some(set)
    }

    fn range_end(&mut self, low: char) -> Option<char> {
        let mut ahead = self.rest.clone();
        if ahead.next() != Some('-') || ahead.next() == Some(']') {
            return Some(low);
        }
        self.rest.next();
        let high = self.rest.next().filter(|&c| c != '\\' && c != '[')?;
        (low <= high).then_some(high)
    }

    fn repeated(&mut self, item: Node) -> Option<Node> {
        let (min, max) = match self.rest.peek() {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.rest.next();
                return self.counted(item);
            }
            _ => return Some(item),
        };
        self.rest.next();
        self.end_of_repeat(Node::Repeat(Box::new(item), min, max))
    }

    fn counted(&mut self, item: Node) -> Option<Node> {
        let min = self.number()?;
        let max = if self.rest.next_if_eq(&',').is_none() {
            Some(min)
        } else if self.rest.peek() == Some(&'}') {
            None
        } else {
            Some(self.number()?)
        };
        self.rest.next_if_eq(&'}')?;
        if max.is_some_and(|max| max < min) {
            return None;
        }
        self.end_of_repeat(Node::Repeat(Box::new(item), min, max))
    }

    fn end_of_repeat(&mut self, node: Node) -> Option<Node> {
        let more = matches!(self.rest.peek(), Some('?' | '*' | '+' | '{'));
        (!more).then_some(node)
    }

    fn number(&mut self) -> Option<u32> {
        let mut value = None;
        while let Some(digit) = self.rest.peek().and_then(|c| c.to_digit(10)) {
            self.rest.next();
            value = Some(value.unwrap_or(0) * 10 + digit).filter(|&value| value <= 1000);
            value?;
        }
        value
    }
}

fn literal_escape(c: char) -> Option<char> {
    match c {
        't' => Some('\t'),
        'n' => Some('\n'),
        _ => (!c.is_alphanumeric()).then_some(c),
    }
}
