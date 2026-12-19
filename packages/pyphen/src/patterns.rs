//! Hyphenation patterns and the search for hyphenation points.

use std::num::NonZeroU32;

const IGNORED: [&str; 6] = [
    "%",
    "#",
    "LEFTHYPHENMIN",
    "RIGHTHYPHENMIN",
    "COMPOUNDLEFTHYPHENMIN",
    "COMPOUNDRIGHTHYPHENMIN",
];

/// Files that need more steps than this to place a pattern are left to the original.
const MAX_STEPS: usize = 256;

const HASH_FACTOR: u64 = 0x517c_c1b7_2722_0a95;

/// A spelling change that takes place at a hyphenation point.
#[derive(Debug, PartialEq, Eq)]
pub struct Alternative {
    /// Replacement such as `ff=f`.
    pub change: String,
    /// Where the change starts, before counting the position inside the pattern.
    pub index: i64,
    /// How many characters the change removes.
    pub cut: i64,
}

/// One pattern: its letters, and the values between them without outer zeros.
#[derive(Debug)]
pub struct Pattern {
    letters: (usize, usize),
    values: (usize, usize),
    /// Offset of the first value that is not zero.
    pub start: usize,
    /// Spelling change of a nonstandard pattern.
    pub alternative: Option<Alternative>,
}

/// A place where a word can be hyphenated.
#[derive(Debug, PartialEq, Eq)]
pub struct Point<'a> {
    /// Position in the word, which is -1 before its first character.
    pub position: i64,
    /// Spelling change with the index where it starts.
    pub change: Option<(&'a Alternative, i64)>,
}

#[derive(Clone, Copy, Default)]
struct Reference {
    value: u8,
    source: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    hash: u32,
    pattern: Option<NonZeroU32>,
}

impl Slot {
    fn pattern(self) -> Option<usize> {
        self.pattern.map(|number| number.get() as usize - 1)
    }
}

/// The patterns of one dictionary, indexed by their letters.
#[derive(Default)]
pub struct Patterns {
    letters: Vec<u32>,
    values: Vec<u8>,
    patterns: Vec<Pattern>,
    slots: Vec<Slot>,
    steps: usize,
    longest: usize,
}

fn extend_hash(hash: u64, letter: u32) -> u64 {
    (hash.rotate_left(5) ^ u64::from(letter)).wrapping_mul(HASH_FACTOR)
}

fn finish_hash(hash: u64) -> u32 {
    (hash >> 32) as u32
}

fn is_python_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn is_hex(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f')
}

fn replace_hex(pattern: &str, output: &mut Vec<char>) {
    output.clear();
    output.extend(pattern.chars());
    if !pattern.contains("^^") {
        return;
    }
    let source = std::mem::take(output);
    let mut rest = source.as_slice();
    while let [first, tail @ ..] = rest {
        if let ['^', '^', high, low, after @ ..] = rest
            && is_hex(*high)
            && is_hex(*low)
            && let (Some(high), Some(low)) = (high.to_digit(16), low.to_digit(16))
            && let Some(c) = char::from_u32(high * 16 + low)
        {
            output.push(c);
            rest = after;
        } else {
            output.push(*first);
            rest = tail;
        }
    }
}

fn parse_integer(text: &str) -> Option<i64> {
    let text = text.trim_matches([' ', '\t']);
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_plain =
        (1..=18).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit());
    is_plain.then(|| text.parse().ok()).flatten()
}

fn parse_alternative(text: &[char]) -> Option<Alternative> {
    let text: String = text.iter().collect();
    let mut fields = text.split(',');
    Some(Alternative {
        change: fields.next()?.to_owned(),
        index: parse_integer(fields.next()?)?,
        cut: parse_integer(fields.next()?)?,
    })
}

impl Patterns {
    /// Parses the lines that follow the encoding of a `hyph_*.dic` file.
    ///
    /// Returns `None` for files that need the original parser.
    pub fn parse(lines: &str) -> Option<Self> {
        let mut parsed = Self::default();
        let mut line_letters = Vec::new();
        let mut values = Vec::new();
        for line in lines.split('\n') {
            let line = line.trim_matches(is_python_space);
            if line.is_empty() || IGNORED.iter().any(|prefix| line.starts_with(prefix)) {
                continue;
            }
            replace_hex(line, &mut line_letters);
            parsed.add(&line_letters, &mut values)?;
        }
        if parsed.patterns.is_empty() {
            return None;
        }
        Some(parsed)
    }

    fn add(&mut self, line: &[char], values: &mut Vec<u8>) -> Option<()> {
        let mut pattern = line;
        let mut alternative = None;
        if line.contains(&'=')
            && let Some(slash) = line.iter().position(|&c| c == '/')
        {
            pattern = &line[..slash];
            let mut change = parse_alternative(&line[slash + 1..])?;
            if pattern.first() == Some(&'.') {
                change.index += 1;
            }
            alternative = Some(change);
        }

        let first_letter = self.letters.len();
        values.clear();
        let mut pending = None;
        for &c in pattern {
            if let Some(digit) = c.to_digit(10) {
                if let Some(value) = pending.replace(u8::try_from(digit).ok()?) {
                    values.push(value);
                }
            } else if !c.is_ascii() && c.is_numeric() {
                return None;
            } else {
                values.push(pending.take().unwrap_or(0));
                self.letters.push(c.into());
            }
        }
        values.extend(pending);
        values.push(0);

        let Some(start) = values.iter().position(|&value| value != 0) else {
            self.letters.truncate(first_letter);
            return Some(());
        };
        let end = values.iter().rposition(|&value| value != 0)? + 1;
        let first_value = self.values.len();
        self.values.extend_from_slice(&values[start..end]);
        let number = u32::try_from(self.patterns.len() + 1).ok()?;
        let pattern = Pattern {
            letters: (first_letter, self.letters.len()),
            values: (first_value, self.values.len()),
            start,
            alternative,
        };
        self.insert(pattern, NonZeroU32::new(number)?)
    }

    fn insert(&mut self, mut pattern: Pattern, number: NonZeroU32) -> Option<()> {
        if self.slots.len() <= self.patterns.len() * 2 {
            self.grow()?;
        }
        let letters = &self.letters[pattern.letters.0..pattern.letters.1];
        self.longest = self.longest.max(letters.len());
        let hash = finish_hash(letters.iter().copied().fold(0, extend_hash));
        if let Some(known) = self.find(hash, letters) {
            self.letters.truncate(pattern.letters.0);
            pattern.letters = self.patterns[known].letters;
            self.patterns[known] = pattern;
        } else {
            self.place(Slot {
                hash,
                pattern: Some(number),
            })?;
            self.patterns.push(pattern);
        }
        Some(())
    }

    fn grow(&mut self) -> Option<()> {
        let slots = vec![Slot::default(); (self.slots.len() * 4).max(1024)];
        self.steps = 0;
        std::mem::replace(&mut self.slots, slots)
            .into_iter()
            .filter(|slot| slot.pattern.is_some())
            .try_for_each(|slot| self.place(slot))
    }

    fn slots_for(&self, hash: u32, steps: usize) -> impl Iterator<Item = usize> {
        let mask = self.slots.len().wrapping_sub(1);
        (0..steps).map(move |step| (hash as usize).wrapping_add(step) & mask)
    }

    fn place(&mut self, slot: Slot) -> Option<()> {
        let (step, free) = self
            .slots_for(slot.hash, MAX_STEPS)
            .enumerate()
            .find(|&(_, i)| self.slots[i].pattern.is_none())?;
        self.steps = self.steps.max(step + 1);
        self.slots[free] = slot;
        Some(())
    }

    fn find(&self, hash: u32, letters: &[u32]) -> Option<usize> {
        for i in self.slots_for(hash, self.steps) {
            let slot = self.slots[i];
            let pattern = slot.pattern()?;
            if slot.hash == hash && self.letters(&self.patterns[pattern]) == letters {
                return Some(pattern);
            }
        }
        None
    }

    /// The number of letters in the longest pattern.
    pub fn longest(&self) -> usize {
        self.longest
    }

    /// All patterns in the order a Python dictionary would hold them.
    pub fn iter(&self) -> impl Iterator<Item = &Pattern> {
        self.patterns.iter()
    }

    /// The code points of a pattern's letters.
    pub fn letters(&self, pattern: &Pattern) -> &[u32] {
        &self.letters[pattern.letters.0..pattern.letters.1]
    }

    /// The values of a pattern, from `start` on.
    pub fn values(&self, pattern: &Pattern) -> &[u8] {
        &self.values[pattern.values.0..pattern.values.1]
    }

    /// Finds the hyphenation points of a lowercase word, given as code points.
    ///
    /// Patterns longer than `longest` letters are not used.
    pub fn points(&self, word: impl Iterator<Item = u32>, longest: usize) -> Vec<Point<'_>> {
        let dot = || std::iter::once(u32::from('.'));
        let letters: Vec<u32> = dot().chain(word).chain(dot()).collect();
        let mut references = vec![Reference::default(); letters.len() + 1];

        for first in 0..letters.len() - 1 {
            let end = first.saturating_add(longest).min(letters.len());
            let mut hash = 0;
            for last in first..end {
                hash = extend_hash(hash, letters[last]);
                if let Some(id) = self.find(finish_hash(hash), &letters[first..=last]) {
                    self.apply(id, &mut references[first..]);
                }
            }
        }

        (-1..)
            .zip(references)
            .filter(|(_, reference)| reference.value % 2 == 1)
            .map(|(position, reference)| Point {
                position,
                change: reference
                    .source
                    .and_then(|(id, step)| self.change(&self.patterns[id], step)),
            })
            .collect()
    }

    fn apply(&self, id: usize, references: &mut [Reference]) {
        let pattern = &self.patterns[id];
        let steps = (pattern.start..).zip(self.values(pattern));
        for (reference, (step, &value)) in references.iter_mut().skip(pattern.start).zip(steps) {
            if value >= reference.value {
                let source = pattern.alternative.is_some().then_some((id, step));
                *reference = Reference { value, source };
            }
        }
    }

    /// The spelling change of a pattern for its value number `step`.
    pub fn change<'a>(&self, pattern: &'a Pattern, step: usize) -> Option<(&'a Alternative, i64)> {
        let alternative = pattern.alternative.as_ref()?;
        let index = alternative.index.checked_sub_unsigned(step as u64 + 1)?;
        Some((alternative, index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(lines: &str) -> Patterns {
        Patterns::parse(lines).unwrap_or_default()
    }

    fn points<'a>(patterns: &'a Patterns, word: &str) -> Vec<Point<'a>> {
        patterns.points(word.chars().map(u32::from), patterns.longest())
    }

    fn positions(patterns: &Patterns, word: &str) -> Vec<i64> {
        let points = points(patterns, word);
        points.iter().map(|point| point.position).collect()
    }

    fn entries(patterns: &Patterns) -> Vec<(String, usize, Vec<u8>)> {
        let describe = |pattern: &Pattern| {
            let letters = patterns
                .letters(pattern)
                .iter()
                .copied()
                .filter_map(char::from_u32)
                .collect();
            (letters, pattern.start, patterns.values(pattern).to_vec())
        };
        patterns.iter().map(describe).collect()
    }

    #[test]
    fn reads_values_between_letters() {
        let patterns = parse("a1b\n.c2d3\n12e");
        let expected = [
            ("ab".to_owned(), 1, vec![1]),
            (".cd".to_owned(), 2, vec![2, 3]),
            ("e".to_owned(), 0, vec![1, 2]),
        ];
        assert_eq!(entries(&patterns), expected);
        assert_eq!(patterns.longest(), 3);
    }

    #[test]
    fn skips_comments_settings_and_zeros() {
        assert!(Patterns::parse("%a1b\n#a1b\nLEFTHYPHENMIN 2\nNEXTLEVEL\na0b\n \n").is_none());
    }

    #[test]
    fn last_duplicate_wins_in_the_first_place() {
        let patterns = parse("a1b\nc1d\na3b");
        let expected = [("ab".to_owned(), 1, vec![3]), ("cd".to_owned(), 1, vec![1])];
        assert_eq!(entries(&patterns), expected);
    }

    #[test]
    fn decodes_hexadecimal_letters() {
        let patterns = parse("^^e91b\n^^^411c\n^^E91d");
        let letters: Vec<String> = entries(&patterns)
            .into_iter()
            .map(|entry| entry.0)
            .collect();
        assert_eq!(letters, ["éb", "^Ac", "^^Ed"]);
    }

    #[test]
    fn finds_points() {
        let patterns = parse("hy3ph\nhe2n\nhena4\nhen5at\n1na\nn2at\n1tio\n2io\no2n");
        assert_eq!(positions(&patterns, "hyphenation"), [2, 6]);
        assert!(positions(&patterns, "").is_empty());
    }

    #[test]
    fn a_later_equal_value_replaces_the_spelling_change() {
        let changed = parse("a1b/x=y,1,2");
        let alternative = Alternative {
            change: "x=y".to_owned(),
            index: 1,
            cut: 2,
        };
        assert_eq!(
            points(&changed, "ab"),
            [Point {
                position: 1,
                change: Some((&alternative, -1))
            }]
        );
        let spaced = parse("a1b/x=y, 1,2 ,9");
        assert_eq!(points(&spaced, "ab"), points(&changed, "ab"));
        let replaced = parse("a1b/x=y,1,2\n1b");
        assert_eq!(
            points(&replaced, "ab"),
            [Point {
                position: 1,
                change: None
            }]
        );
    }

    #[test]
    fn leaves_unusual_files_to_the_original() {
        for lines in [
            "",
            "a1b/x=y",
            "a1b/x=y,one,2",
            "a1b/x=y,+1,2",
            "a\u{663}b",
            "a1b/x=y,1 0,2",
            "a1b/x=y,\u{1c}1,2",
            "a1b/x=y,-9223372036854775808,2",
        ] {
            assert!(Patterns::parse(lines).is_none(), "{lines}");
        }
    }

    #[test]
    fn leaves_colliding_patterns_to_the_original() {
        let colliding = |count| -> String {
            (1..=count)
                .map(|n| format!("1{}\n", "^^00".repeat(n)))
                .collect()
        };
        assert!(Patterns::parse(&colliding(MAX_STEPS)).is_some());
        assert!(Patterns::parse(&colliding(MAX_STEPS + 1)).is_none());
    }

    #[test]
    fn empty_patterns_have_no_points() {
        assert_eq!(Patterns::default().points([97].into_iter(), 5), []);
    }

    #[test]
    fn grows_with_many_patterns() {
        let letters = ('a'..='z').collect::<Vec<_>>();
        let mut lines = String::new();
        for a in &letters {
            for b in &letters {
                for c in &letters {
                    lines.extend([a, &'1', b, c, &'\n']);
                }
            }
        }
        let patterns = parse(&lines);
        assert_eq!(patterns.iter().count(), 26 * 26 * 26);
        assert_eq!(positions(&patterns, "qrst"), [1, 2]);
    }
}
