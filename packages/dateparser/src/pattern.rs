//! Backtracking regex parser and compiled pattern tree.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::chars::{Chars, fold_char};

const MAX_PARSE_DEPTH: usize = 128;
const MAX_REPEAT_BOUND: usize = 100_000;
const MAX_NEEDS: usize = 64;
const DIGIT_BIT: u128 = 1;

static ASCII: LazyLock<Chars> = LazyLock::new(Chars::ascii);

/// A regex match with start/end character offsets and captured group spans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Start character index of the match.
    pub start: usize,
    /// Exclusive end character index of the match.
    pub end: usize,
    pub(crate) groups: Vec<Option<(usize, usize)>>,
}

impl Found {
    /// Returns the `(start, end)` span of capturing group `n`, or the whole match for `0`.
    pub fn group(&self, n: usize) -> Option<(usize, usize)> {
        if n == 0 {
            Some((self.start, self.end))
        } else {
            self.groups.get(n - 1).copied().flatten()
        }
    }
}

/// A compiled regular expression using Python `regex` VERSION0 semantics.
#[derive(Clone, Debug)]
pub struct Pattern {
    pub(crate) root: Node,
    pub(crate) group_count: usize,
    pub(crate) ignore_case: bool,
    pub(crate) first: FirstSet,
    pub(crate) needs: Vec<u128>,
    pub(crate) min_len: usize,
    pub(crate) max_len: Option<usize>,
    pub(crate) anchored_start: bool,
}

impl Pattern {
    /// Compiles `source` with optional case-insensitive matching, or returns `None` if unsupported.
    pub fn new(source: &str, ignore_case: bool) -> Option<Self> {
        let mut parser = Parser {
            src: source.chars().collect(),
            pos: 0,
            depth: 0,
            group_count: 0,
            names: HashMap::new(),
            ignore_case,
        };
        let mut root = parser.parse_expr()?;
        if parser.pos != parser.src.len() {
            return None;
        }
        let (first_raw, nullable) = compute_first(&mut root, ignore_case);
        let first = if nullable { FirstSet::any() } else { first_raw };
        let needs = needs_of(&root);
        let (min_len, max_len) = len_bounds(&root);
        let anchored_start = is_anchored_start(&root);
        Some(Self {
            root,
            group_count: parser.group_count,
            ignore_case,
            first,
            needs,
            min_len,
            max_len,
            anchored_start,
        })
    }

    pub(crate) fn group_count(&self) -> usize {
        self.group_count
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShortClass {
    Digit,
    NotDigit,
    Space,
    NotSpace,
    Word,
    NotWord,
}

impl ShortClass {
    pub(crate) fn matches(self, c: char, chars: &Chars) -> bool {
        match self {
            Self::Digit => chars.is_digit(c),
            Self::NotDigit => !chars.is_digit(c),
            Self::Space => chars.is_space(c),
            Self::NotSpace => !chars.is_space(c),
            Self::Word => chars.is_word(c),
            Self::NotWord => !chars.is_word(c),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ClassItem {
    Single(char),
    Range(char, char),
    Short(ShortClass),
}

impl ClassItem {
    fn matches(&self, c: char, chars: &Chars, ignore_case: bool) -> bool {
        match self {
            Self::Single(lit) => c == *lit || (ignore_case && chars.fold(c) == chars.fold(*lit)),
            Self::Range(lo, hi) => {
                if !ignore_case {
                    return (*lo..=*hi).contains(&c);
                }
                (*lo..=*hi).contains(&c)
                    || (*lo..=*hi).contains(&chars.fold(c))
                    || single_upper(c).is_some_and(|u| (*lo..=*hi).contains(&u))
            }
            Self::Short(sc) => sc.matches(c, chars),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CharClass {
    pub(crate) negated: bool,
    pub(crate) items: Vec<ClassItem>,
}

impl CharClass {
    pub(crate) fn matches(&self, c: char, chars: &Chars, ignore_case: bool) -> bool {
        let hit = self
            .items
            .iter()
            .any(|item| item.matches(c, chars, ignore_case));
        if self.negated { !hit } else { hit }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Atom {
    Literal(char),
    Any,
    Short(ShortClass),
    Class(CharClass),
}

impl Atom {
    pub(crate) fn matches(&self, c: char, chars: &Chars, ignore_case: bool) -> bool {
        match self {
            Self::Literal(lit) => c == *lit || (ignore_case && chars.fold(c) == *lit),
            Self::Any => c != '\n',
            Self::Short(sc) => sc.matches(c, chars),
            Self::Class(class) => class.matches(c, chars, ignore_case),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    Start,
    End,
    TextEnd,
    WordBoundary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RepeatMode {
    Greedy,
    Lazy,
    Possessive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LookDir {
    Ahead,
    Behind,
}

#[derive(Clone, Debug)]
pub(crate) struct Branch {
    pub(crate) node: Node,
    pub(crate) first: FirstSet,
    pub(crate) needs: u128,
}

#[derive(Clone, Debug)]
pub(crate) struct RepeatSpec {
    pub(crate) body: Box<Node>,
    pub(crate) min: usize,
    pub(crate) max: Option<usize>,
    pub(crate) mode: RepeatMode,
}

#[derive(Clone, Debug)]
pub(crate) struct AtomRepeatSpec {
    pub(crate) atom: Atom,
    pub(crate) min: usize,
    pub(crate) max: Option<usize>,
    pub(crate) mode: RepeatMode,
}

#[derive(Clone, Debug)]
pub(crate) struct LookSpec {
    pub(crate) dir: LookDir,
    pub(crate) positive: bool,
    pub(crate) body: Box<Node>,
    pub(crate) min_len: usize,
    pub(crate) max_len: Option<usize>,
    pub(crate) first: FirstSet,
    pub(crate) has_captures: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Node {
    Empty,
    Atom(Atom),
    Anchor(Anchor),
    Seq(Vec<Node>),
    Alt(Vec<Branch>),
    Group { index: usize, body: Box<Node> },
    Repeat(RepeatSpec),
    AtomRepeat(AtomRepeatSpec),
    Look(LookSpec),
}

/// Characters a match can start with. Every non-ASCII character is allowed when `other` is set.
#[derive(Clone, Debug)]
pub(crate) struct FirstSet {
    ascii: u128,
    chars: Vec<char>,
    other: bool,
    at_end: bool,
}

impl FirstSet {
    fn none() -> Self {
        Self {
            ascii: 0,
            chars: Vec::new(),
            other: false,
            at_end: false,
        }
    }

    fn any() -> Self {
        Self {
            ascii: u128::MAX,
            chars: Vec::new(),
            other: true,
            at_end: true,
        }
    }

    fn of_atom(atom: &Atom, ignore_case: bool) -> Self {
        let ascii = (0..128u8)
            .filter(|&code| atom.matches(char::from(code), &ASCII, ignore_case))
            .fold(0, |set, code| set | (1 << code));
        let (chars, other) = match atom {
            Atom::Literal(c) if c.is_ascii() => (Vec::new(), false),
            Atom::Literal(c) => (vec![*c], false),
            _ => (Vec::new(), true),
        };
        Self {
            ascii,
            chars,
            other,
            at_end: false,
        }
    }

    fn union(mut self, mut other: Self) -> Self {
        self.ascii |= other.ascii;
        self.chars.append(&mut other.chars);
        self.other |= other.other;
        self.at_end |= other.at_end;
        self
    }

    pub(crate) fn allows(&self, ch: Option<char>, chars: &Chars, ignore_case: bool) -> bool {
        match ch {
            None => self.at_end,
            Some(c) if c.is_ascii() => self.ascii & (1 << c as u32) != 0,
            Some(c) => {
                self.other
                    || self.chars.contains(&c)
                    || (ignore_case && self.chars.contains(&chars.fold(c)))
            }
        }
    }
}

fn single_upper(c: char) -> Option<char> {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(ch), None) => Some(ch),
        _ => None,
    }
}

enum GroupKind {
    Capturing(usize),
    NonCapturing,
    Look(LookDir, bool),
}

struct Parser {
    src: Vec<char>,
    pos: usize,
    depth: usize,
    group_count: usize,
    names: HashMap<String, usize>,
    ignore_case: bool,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.src.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.pos
            .checked_add(offset)
            .and_then(|idx| self.src.get(idx).copied())
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn eat(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_expr(&mut self) -> Option<Node> {
        let first = self.parse_branch()?;
        if !self.eat('|') {
            return Some(first);
        }
        let mut branches = vec![Branch {
            node: first,
            first: FirstSet::none(),
            needs: 0,
        }];
        loop {
            branches.push(Branch {
                node: self.parse_branch()?,
                first: FirstSet::none(),
                needs: 0,
            });
            if !self.eat('|') {
                break;
            }
        }
        Some(Node::Alt(branches))
    }

    fn parse_branch(&mut self) -> Option<Node> {
        let mut items = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == '|' || ch == ')' {
                break;
            }
            items.push(self.parse_piece()?);
        }
        match items.len() {
            0 => Some(Node::Empty),
            1 => items.into_iter().next(),
            _ => Some(Node::Seq(items)),
        }
    }

    fn parse_piece(&mut self) -> Option<Node> {
        let atom = self.parse_atom()?;
        if !matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
            return Some(atom);
        }
        let (min, max) = self.parse_quantifier()?;
        let mode = if self.eat('?') {
            RepeatMode::Lazy
        } else if self.eat('+') {
            RepeatMode::Possessive
        } else {
            RepeatMode::Greedy
        };
        if matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
            return None;
        }
        if min == 0 && max == Some(0) {
            return Some(Node::Empty);
        }
        if min == 1 && max == Some(1) && mode != RepeatMode::Possessive {
            return Some(atom);
        }
        match atom {
            Node::Atom(inner) => Some(Node::AtomRepeat(AtomRepeatSpec {
                atom: inner,
                min,
                max,
                mode,
            })),
            body => Some(Node::Repeat(RepeatSpec {
                body: Box::new(body),
                min,
                max,
                mode,
            })),
        }
    }

    fn parse_quantifier(&mut self) -> Option<(usize, Option<usize>)> {
        match self.next()? {
            '*' => Some((0, None)),
            '+' => Some((1, None)),
            '?' => Some((0, Some(1))),
            '{' => self.parse_braces(),
            _ => None,
        }
    }

    fn parse_braces(&mut self) -> Option<(usize, Option<usize>)> {
        let min = self.parse_uint()?;
        if self.eat('}') {
            let bound = min?;
            return Some((bound, Some(bound)));
        }
        if !self.eat(',') {
            return None;
        }
        if self.eat('}') {
            let bound = min?;
            return Some((bound, None));
        }
        let max = self.parse_uint()??;
        if !self.eat('}') {
            return None;
        }
        let lo = min.unwrap_or(0);
        if lo > max {
            return None;
        }
        Some((lo, Some(max)))
    }

    fn parse_uint(&mut self) -> Option<Option<usize>> {
        let mut value: usize = 0;
        let mut any = false;
        while let Some(ch) = self.peek() {
            let Some(digit) = ch.to_digit(10) else {
                break;
            };
            self.pos += 1;
            any = true;
            value = value.checked_mul(10)?.checked_add(digit as usize)?;
            if value > MAX_REPEAT_BOUND {
                return None;
            }
        }
        Some(any.then_some(value))
    }

    fn parse_atom(&mut self) -> Option<Node> {
        match self.peek()? {
            '(' => self.parse_group(),
            '[' => self.parse_class().map(|c| Node::Atom(Atom::Class(c))),
            '.' => {
                self.pos += 1;
                Some(Node::Atom(Atom::Any))
            }
            '^' => {
                self.pos += 1;
                Some(Node::Anchor(Anchor::Start))
            }
            '$' => {
                self.pos += 1;
                Some(Node::Anchor(Anchor::End))
            }
            '\\' => self.parse_escape(),
            '*' | '+' | '?' | '{' => None,
            ch => {
                self.pos += 1;
                Some(self.literal(ch))
            }
        }
    }

    fn literal(&self, c: char) -> Node {
        Node::Atom(Atom::Literal(if self.ignore_case {
            fold_char(c)
        } else {
            c
        }))
    }

    fn parse_group(&mut self) -> Option<Node> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            return None;
        }
        self.pos += 1;
        let kind = self.parse_group_kind()?;
        let body = self.parse_expr()?;
        if !self.eat(')') {
            return None;
        }
        self.depth -= 1;
        match kind {
            GroupKind::NonCapturing => Some(body),
            GroupKind::Capturing(index) => Some(Node::Group {
                index,
                body: Box::new(body),
            }),
            GroupKind::Look(dir, positive) => {
                let (min_len, max_len) = len_bounds(&body);
                let has_captures = node_has_captures(&body);
                Some(Node::Look(LookSpec {
                    dir,
                    positive,
                    body: Box::new(body),
                    min_len,
                    max_len,
                    first: FirstSet::none(),
                    has_captures,
                }))
            }
        }
    }

    fn parse_group_kind(&mut self) -> Option<GroupKind> {
        if !self.eat('?') {
            let index = self.group_count;
            self.group_count += 1;
            return Some(GroupKind::Capturing(index));
        }
        match self.next()? {
            ':' => Some(GroupKind::NonCapturing),
            '=' => Some(GroupKind::Look(LookDir::Ahead, true)),
            '!' => Some(GroupKind::Look(LookDir::Ahead, false)),
            '<' => match self.next()? {
                '=' => Some(GroupKind::Look(LookDir::Behind, true)),
                '!' => Some(GroupKind::Look(LookDir::Behind, false)),
                _ => None,
            },
            'P' => {
                if !self.eat('<') {
                    return None;
                }
                let name = self.parse_group_name()?;
                let index = if let Some(&existing) = self.names.get(&name) {
                    existing
                } else {
                    let idx = self.group_count;
                    self.group_count += 1;
                    self.names.insert(name, idx);
                    idx
                };
                Some(GroupKind::Capturing(index))
            }
            _ => None,
        }
    }

    fn parse_group_name(&mut self) -> Option<String> {
        let mut name = String::new();
        while let Some(ch) = self.next() {
            if ch == '>' {
                return (!name.is_empty()).then_some(name);
            }
            let valid = if name.is_empty() {
                ch.is_alphabetic() || ch == '_'
            } else {
                ch.is_alphanumeric() || ch == '_'
            };
            if !valid {
                return None;
            }
            name.push(ch);
        }
        None
    }

    fn parse_escape(&mut self) -> Option<Node> {
        self.pos += 1;
        let ch = self.next()?;
        match ch {
            'b' => Some(Node::Anchor(Anchor::WordBoundary)),
            'A' => Some(Node::Anchor(Anchor::Start)),
            'Z' => Some(Node::Anchor(Anchor::TextEnd)),
            _ => match self.parse_char_escape(ch)? {
                ClassItem::Single(c) => Some(self.literal(c)),
                ClassItem::Short(sc) => Some(Node::Atom(Atom::Short(sc))),
                ClassItem::Range(_, _) => None,
            },
        }
    }

    fn parse_char_escape(&mut self, ch: char) -> Option<ClassItem> {
        match ch {
            'd' => Some(ClassItem::Short(ShortClass::Digit)),
            'D' => Some(ClassItem::Short(ShortClass::NotDigit)),
            's' => Some(ClassItem::Short(ShortClass::Space)),
            'S' => Some(ClassItem::Short(ShortClass::NotSpace)),
            'w' => Some(ClassItem::Short(ShortClass::Word)),
            'W' => Some(ClassItem::Short(ShortClass::NotWord)),
            't' => Some(ClassItem::Single('\t')),
            'n' => Some(ClassItem::Single('\n')),
            'r' => Some(ClassItem::Single('\r')),
            'f' => Some(ClassItem::Single('\x0C')),
            'v' => Some(ClassItem::Single('\x0B')),
            'x' => self.parse_hex(2).map(ClassItem::Single),
            'u' => self.parse_hex(4).map(ClassItem::Single),
            'U' => self.parse_hex(8).map(ClassItem::Single),
            other if !other.is_alphanumeric() => Some(ClassItem::Single(other)),
            _ => None,
        }
    }

    fn parse_hex(&mut self, count: usize) -> Option<char> {
        let mut code: u32 = 0;
        for _ in 0..count {
            let digit = self.next()?.to_digit(16)?;
            code = (code << 4) | digit;
        }
        char::from_u32(code)
    }

    fn parse_class(&mut self) -> Option<CharClass> {
        self.pos += 1;
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let ch = self.peek()?;
            if ch == ']' && !first {
                self.pos += 1;
                return Some(CharClass { negated, items });
            }
            if ch == '[' && matches!(self.peek_at(1), Some(':' | '=' | '.')) {
                return None;
            }
            let item = self.parse_class_item()?;
            if self.peek() == Some('-') && self.peek_at(1).is_some_and(|n| n != ']') {
                self.pos += 1;
                let ClassItem::Single(lo) = item else {
                    return None;
                };
                let ClassItem::Single(hi) = self.parse_class_item()? else {
                    return None;
                };
                if lo > hi {
                    return None;
                }
                items.push(ClassItem::Range(lo, hi));
            } else {
                items.push(item);
            }
            first = false;
        }
    }

    fn parse_class_item(&mut self) -> Option<ClassItem> {
        let ch = self.next()?;
        if ch != '\\' {
            return Some(ClassItem::Single(ch));
        }
        let escaped = self.next()?;
        self.parse_char_escape(escaped)
    }
}

fn compute_first(node: &mut Node, ignore_case: bool) -> (FirstSet, bool) {
    match node {
        Node::Empty | Node::Anchor(_) => (FirstSet::none(), true),
        Node::Atom(atom) => (FirstSet::of_atom(atom, ignore_case), false),
        Node::AtomRepeat(spec) => (FirstSet::of_atom(&spec.atom, ignore_case), spec.min == 0),
        Node::Group { body, .. } => compute_first(body, ignore_case),
        Node::Repeat(spec) => {
            let (first, nullable) = compute_first(&mut spec.body, ignore_case);
            (first, spec.min == 0 || nullable)
        }
        Node::Look(spec) => {
            let (first, nullable) = compute_first(&mut spec.body, ignore_case);
            spec.first = if nullable { FirstSet::any() } else { first };
            (FirstSet::none(), true)
        }
        Node::Seq(items) => {
            let mut acc = FirstSet::none();
            let mut all_nullable = true;
            for item in items {
                let (first, nullable) = compute_first(item, ignore_case);
                if all_nullable {
                    acc = acc.union(first);
                    if !nullable {
                        all_nullable = false;
                    }
                }
            }
            (acc, all_nullable)
        }
        Node::Alt(branches) => {
            let mut acc = FirstSet::none();
            let mut any_nullable = false;
            for branch in branches {
                let (first, nullable) = compute_first(&mut branch.node, ignore_case);
                branch.first = if nullable {
                    FirstSet::any()
                } else {
                    first.clone()
                };
                branch.needs = common_needs(&needs_of(&branch.node));
                acc = acc.union(first);
                any_nullable |= nullable;
            }
            (acc, any_nullable)
        }
    }
}

fn char_bit(c: char) -> u128 {
    if c.is_ascii() {
        1 << c as u32
    } else {
        1 << (u32::from(b'A') + c as u32 % 26)
    }
}

/// The set of characters in `text`, in the form that `Pattern::needs` uses.
pub(crate) fn letters_of(chars: &Chars, text: &[char], ignore_case: bool) -> u128 {
    text.iter().fold(0, |set, &c| {
        let digit = if chars.is_digit(c) { DIGIT_BIT } else { 0 };
        set | digit | char_bit(if ignore_case { chars.fold(c) } else { c })
    })
}

fn common_needs(sets: &[u128]) -> u128 {
    sets.iter().fold(u128::MAX, |common, set| common & set)
}

fn needs_of_atom(atom: &Atom) -> Vec<u128> {
    vec![match atom {
        Atom::Literal(c) => char_bit(*c),
        Atom::Short(ShortClass::Digit) => DIGIT_BIT,
        _ => 0,
    }]
}

/// Character sets of which a text must contain at least one in full to match `node`.
fn needs_of(node: &Node) -> Vec<u128> {
    match node {
        Node::Atom(atom) => needs_of_atom(atom),
        Node::AtomRepeat(spec) if spec.min > 0 => needs_of_atom(&spec.atom),
        Node::Group { body, .. } => needs_of(body),
        Node::Repeat(spec) if spec.min > 0 => needs_of(&spec.body),
        Node::Look(spec) if spec.positive => needs_of(&spec.body),
        Node::Seq(items) => items.iter().fold(vec![0], |acc, item| {
            let sets = needs_of(item);
            let (many, one) = if acc.len() == 1 {
                (sets, common_needs(&acc))
            } else {
                (acc, common_needs(&sets))
            };
            many.into_iter().map(|set| set | one).collect()
        }),
        Node::Alt(branches) => {
            let sets: Vec<u128> = branches.iter().flat_map(|b| needs_of(&b.node)).collect();
            if sets.contains(&0) || sets.len() > MAX_NEEDS {
                vec![common_needs(&sets)]
            } else {
                sets
            }
        }
        _ => vec![0],
    }
}

fn len_bounds(node: &Node) -> (usize, Option<usize>) {
    match node {
        Node::Empty | Node::Anchor(_) | Node::Look(_) => (0, Some(0)),
        Node::Atom(_) => (1, Some(1)),
        Node::AtomRepeat(spec) => (spec.min, spec.max),
        Node::Group { body, .. } => len_bounds(body),
        Node::Repeat(spec) => {
            let (bmin, bmax) = len_bounds(&spec.body);
            let min = bmin.saturating_mul(spec.min);
            let max = match (bmax, spec.max) {
                (Some(0), _) | (_, Some(0)) => Some(0),
                (Some(bm), Some(m)) => bm.checked_mul(m),
                _ => None,
            };
            (min, max)
        }
        Node::Seq(items) => {
            let mut min: usize = 0;
            let mut max: Option<usize> = Some(0);
            for item in items {
                let (imin, imax) = len_bounds(item);
                min = min.saturating_add(imin);
                max = max.and_then(|acc| imax.and_then(|v| acc.checked_add(v)));
            }
            (min, max)
        }
        Node::Alt(branches) => {
            let mut min = usize::MAX;
            let mut max: Option<usize> = Some(0);
            for branch in branches {
                let (bmin, bmax) = len_bounds(&branch.node);
                min = min.min(bmin);
                max = max.and_then(|acc| bmax.map(|v| acc.max(v)));
            }
            (if min == usize::MAX { 0 } else { min }, max)
        }
    }
}

fn is_zero_width(node: &Node) -> bool {
    matches!(node, Node::Empty | Node::Anchor(_) | Node::Look(_))
}

fn is_anchored_start(node: &Node) -> bool {
    match node {
        Node::Anchor(Anchor::Start) => true,
        Node::Group { body, .. } => is_anchored_start(body),
        Node::Repeat(spec) => spec.min >= 1 && is_anchored_start(&spec.body),
        Node::Alt(branches) => {
            !branches.is_empty() && branches.iter().all(|b| is_anchored_start(&b.node))
        }
        Node::Seq(items) => {
            for item in items {
                if is_anchored_start(item) {
                    return true;
                }
                if !is_zero_width(item) {
                    return false;
                }
            }
            false
        }
        _ => false,
    }
}

fn node_has_captures(node: &Node) -> bool {
    match node {
        Node::Group { .. } => true,
        Node::Seq(items) => items.iter().any(node_has_captures),
        Node::Alt(branches) => branches.iter().any(|b| node_has_captures(&b.node)),
        Node::Repeat(spec) => node_has_captures(&spec.body),
        Node::Look(spec) if spec.positive => node_has_captures(&spec.body),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{Pattern, letters_of};
    use crate::chars::{Chars, text_of};

    #[test]
    fn parses_supported_syntax_and_rejects_unsupported() {
        assert!(Pattern::new(r"(?<=\A|\W|_)(?P<n>\d++[.,]?\d*+) days?(?=\Z|\W|_)", true).is_some());
        assert!(Pattern::new(r"(?P<n>a)|(?P<n>b)", false).is_some_and(|p| p.group_count == 1));
        assert!(Pattern::new(r"[\d:/.-]", false).is_some());
        assert!(Pattern::new(r"[]a][^]a][-a][a-]", false).is_some());
        assert!(Pattern::new(r"a}|b", false).is_some());
        assert!(Pattern::new(r"(?i)abc", false).is_none());
        assert!(Pattern::new(r"(a)\1", false).is_none());
        assert!(Pattern::new(r"(?P<n>a)(?P=n)", false).is_none());
        assert!(Pattern::new(r"a++?", false).is_none());
        assert!(Pattern::new(r"[z-a]", false).is_none());
        assert!(Pattern::new(r"(", false).is_none());
        assert!(Pattern::new(r")", false).is_none());
        assert!(Pattern::new(r"a{5,2}", false).is_none());
        assert!(Pattern::new(r"[[:alpha:]]", false).is_none());
    }

    #[test]
    fn computes_needs_and_bounds() {
        let p = Pattern::new(r"(?<=\A|\W|_)\d++\s*days?(?=\Z|\W|_)", true);
        assert!(p.as_ref().is_some_and(|pat| {
            let letters = |text: &str| letters_of(&Chars::ascii(), &text_of(text), true);
            let fits = |text: &str| pat.needs.iter().all(|&set| set & letters(text) == set);
            fits("3 DAY") && !fits("3 da") && !fits("a day")
        }));
        assert!(
            p.as_ref()
                .is_some_and(|pat| pat.min_len == 4 && pat.max_len.is_none())
        );
        let fixed = Pattern::new(r"^(\d{4})-(\d{2})$", false);
        assert!(fixed.as_ref().is_some_and(|pat| {
            pat.anchored_start && pat.min_len == 7 && pat.max_len == Some(7)
        }));
    }
}
