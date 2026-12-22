//! Everything the fixers need to know about a character, in one lookup.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::categories::{
    C1, UTF8_CONTINUATION, UTF8_CONTINUATION_STRICT, UTF8_FIRST_OF_2, UTF8_FIRST_OF_3,
    UTF8_FIRST_OF_4,
};
use crate::rules::{LONGEST, NOT_LETTER, NOT_NEWLINE, RULES, START, WORD};
use crate::tables::{ENCODINGS, LIGATURES, WIDTHS};

/// What a character can be, one bit each.
pub mod traits {
    /// Outside ASCII.
    pub const NOT_ASCII: u32 = 1;
    /// May change when the text is normalized.
    pub const UNSTABLE: u32 = 1 << 1;
    /// `&`, which starts an HTML entity.
    pub const AMPERSAND: u32 = 1 << 2;
    /// A C1 control character.
    pub const C1: u32 = 1 << 3;
    /// A ligature of Latin letters.
    pub const LIGATURE: u32 = 1 << 4;
    /// A halfwidth or fullwidth character.
    pub const WIDTH: u32 = 1 << 5;
    /// A curly quote.
    pub const QUOTE: u32 = 1 << 6;
    /// A line break other than `\n`.
    pub const LINE_BREAK: u32 = 1 << 7;
    /// Escape, which starts a terminal escape sequence.
    pub const ESCAPE: u32 = 1 << 8;
    /// A control character to remove.
    pub const CONTROL: u32 = 1 << 9;
    /// What the first byte of a two-byte UTF-8 sequence turns into.
    pub const FIRST_OF_2: u32 = 1 << 10;
    /// What the first byte of a three-byte UTF-8 sequence turns into.
    pub const FIRST_OF_3: u32 = 1 << 11;
    /// What the first byte of a four-byte UTF-8 sequence turns into.
    pub const FIRST_OF_4: u32 = 1 << 12;
    /// What the other bytes of a UTF-8 sequence turn into.
    pub const CONTINUATION: u32 = 1 << 13;
    /// The same, without characters that are common in ordinary text.
    pub const CONTINUATION_STRICT: u32 = 1 << 14;
}

/// All ten encodings.
const EVERY_ENCODING: u16 = (1 << ENCODINGS.len()) - 1;
/// The byte that stands for the replacement character in the sloppy encodings.
const SUBSTITUTE: char = '\u{1a}';
/// Straight quotes and the curly ones that they replace.
pub const QUOTES: [(char, &str); 2] = [
    ('\'', "\u{2bc}\u{2018}-\u{201b}"),
    ('"', "\u{201c}-\u{201f}"),
];
const LINE_BREAKS: &str = "\r\u{85}\u{2028}\u{2029}";
const CONTROLS: &str = "\0-\u{8}\u{b}\u{e}-\u{1f}\u{7f}\u{206a}-\u{206f}\u{feff}\u{fff9}-\u{fffc}";

/// What the fixers need to know about a character.
#[derive(Clone, Copy)]
pub struct Info {
    /// The bits of `traits`.
    pub traits: u32,
    /// The encodings that have the character, one bit each.
    pub encodings: u16,
    /// Its byte in each of them.
    pub bytes: [u8; ENCODINGS.len()],
    /// For each position in a rule, the rules that accept the character there, one bit each.
    pub rules: [u64; LONGEST],
}

/// Lists the characters in a string in which `-` between two characters means a range.
fn members(set: &str) -> Vec<char> {
    let mut found = Vec::new();
    let mut rest = set.chars();
    while let Some(first) = rest.next() {
        let mut ahead = rest.clone();
        match (ahead.next(), ahead.next()) {
            (Some('-'), Some(last)) => {
                found.extend(first..=last);
                rest = ahead;
            }
            _ => found.push(first),
        }
    }
    found
}

/// The rules, by their number, that a condition holds for.
fn rules_where(condition: impl Fn(&[&[&str]]) -> bool) -> u64 {
    let numbered = RULES.iter().enumerate();
    numbered
        .filter(|(_, rule)| condition(rule))
        .fold(0, |bits, (number, _)| bits | 1 << number)
}

/// The rules that accept any character at a position, unless `letter` or `newline` excludes it.
fn open_rules(position: usize, letter: bool, newline: bool) -> u64 {
    rules_where(|rule| match rule.get(position) {
        None => true,
        Some(set) => {
            set.contains(&WORD)
                || set.contains(&NOT_LETTER) && !letter
                || set.contains(&NOT_NEWLINE) && !newline
        }
    })
}

/// Everything known about characters.
pub struct Characters {
    pages: Vec<u8>,
    blocks: Vec<[u16; 256]>,
    infos: Vec<Info>,
    /// For each number of characters, the rules that need no more than that.
    pub finished: [u64; LONGEST + 1],
    /// The rules that only match at the start of the text.
    pub at_start: u64,
    /// The rules that end with a letter, digit or underscore.
    pub before_word: u64,
}

/// Collects the information before it is packed.
struct Builder {
    known: HashMap<char, Info>,
    other: Info,
}

impl Builder {
    fn new() -> Self {
        let other = Info {
            traits: 0,
            encodings: 0,
            bytes: [0; ENCODINGS.len()],
            rules: std::array::from_fn(|position| open_rules(position, false, false)),
        };
        let mut known = HashMap::new();
        for byte in 0..0x80 {
            let character = char::from(byte);
            let (letter, newline) = (character.is_ascii_alphabetic(), character == '\n');
            known.insert(
                character,
                Info {
                    encodings: EVERY_ENCODING,
                    bytes: [byte; ENCODINGS.len()],
                    rules: std::array::from_fn(|position| open_rules(position, letter, newline)),
                    ..other
                },
            );
        }
        Self { known, other }
    }

    fn info(&mut self, character: char) -> &mut Info {
        self.known.entry(character).or_insert(self.other)
    }

    fn mark(&mut self, set: &str, bit: u32) {
        for character in members(set) {
            self.info(character).traits |= bit;
        }
    }

    fn add_encodings(&mut self) {
        for (number, (name, high)) in ENCODINGS.iter().enumerate() {
            for (character, byte) in high.chars().zip(0x80..=0xff) {
                let info = self.info(character);
                info.encodings |= 1 << number;
                info.bytes[number] = byte;
            }
            if is_sloppy(name) {
                self.info(SUBSTITUTE).encodings &= !(1 << number);
                let replacement = self.info(char::REPLACEMENT_CHARACTER);
                replacement.encodings |= 1 << number;
                replacement.bytes[number] = SUBSTITUTE as u8;
            }
        }
    }

    fn add_rules(&mut self) {
        for (number, rule) in RULES.iter().enumerate() {
            for (position, set) in rule.iter().enumerate() {
                let special = [START, WORD, NOT_LETTER, NOT_NEWLINE];
                for part in set.iter().filter(|part| !special.contains(part)) {
                    for character in members(part) {
                        self.info(character).rules[position] |= 1 << number;
                    }
                }
            }
        }
    }

    fn add_traits(&mut self) {
        self.mark("&", traits::AMPERSAND);
        self.mark("\u{1b}", traits::ESCAPE);
        self.mark(C1, traits::C1);
        self.mark(LINE_BREAKS, traits::LINE_BREAK);
        self.mark(CONTROLS, traits::CONTROL);
        self.mark("\u{ff01}-\u{ff5e}", traits::WIDTH);
        self.mark(UTF8_FIRST_OF_2, traits::FIRST_OF_2);
        self.mark(UTF8_FIRST_OF_3, traits::FIRST_OF_3);
        self.mark(UTF8_FIRST_OF_4, traits::FIRST_OF_4);
        self.mark(UTF8_CONTINUATION, traits::CONTINUATION);
        self.mark(UTF8_CONTINUATION_STRICT, traits::CONTINUATION_STRICT);
        for (_, curly) in QUOTES {
            self.mark(curly, traits::QUOTE);
        }
        for (character, _) in LIGATURES {
            self.info(*character).traits |= traits::LIGATURE;
        }
        for (character, _) in WIDTHS {
            self.info(*character).traits |= traits::WIDTH;
        }
    }

    fn pack(self) -> Characters {
        let mut characters = Characters {
            pages: vec![0; 0x100],
            blocks: vec![[0; 256]],
            infos: vec![self.other],
            finished: std::array::from_fn(|count| rules_where(|rule| rule.len() <= count)),
            at_start: rules_where(|rule| rule.iter().any(|set| set.contains(&START))),
            before_word: rules_where(|rule| rule.iter().any(|set| set.contains(&WORD))),
        };
        for (character, info) in self.known {
            let code = character as usize;
            let page = code >> 8;
            if characters.pages[page] == 0 {
                characters.pages[page] = characters.blocks.len() as u8;
                characters.blocks.push([0; 256]);
            }
            characters.blocks[usize::from(characters.pages[page])][code & 0xff] =
                characters.infos.len() as u16;
            characters.infos.push(info);
        }
        characters
    }
}

/// Whether an encoding is one that ftfy made, without errors.
pub fn is_sloppy(encoding: &str) -> bool {
    encoding.starts_with("sloppy")
}

/// The information about all characters.
pub static CHARACTERS: LazyLock<Characters> = LazyLock::new(|| {
    let mut builder = Builder::new();
    builder.add_encodings();
    builder.add_rules();
    builder.add_traits();
    builder.pack()
});

impl Characters {
    /// Returns what is known about a character.
    pub fn info(&self, character: char) -> &Info {
        let code = character as usize;
        let block = self.pages.get(code >> 8).copied().unwrap_or(0);
        &self.infos[usize::from(self.blocks[usize::from(block)][code & 0xff])]
    }
}

/// Whether a text of only such characters always stays the same in normal form C, in every version of Unicode.
fn is_stable(character: char) -> bool {
    matches!(character,
        '\0'..='\u{2ff}' | '\u{400}'..='\u{482}' | '\u{2010}'..='\u{2027}' | '\u{3041}'..='\u{3096}'
        | '\u{30a1}'..='\u{30fa}' | '\u{3001}'..='\u{3029}' | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')
}

/// What the characters of a text have in common.
#[derive(Clone, Copy)]
pub struct Summary {
    /// The bits of `traits` that any character has.
    pub traits: u32,
    /// The encodings that have all the characters.
    pub encodings: u16,
}

impl Summary {
    /// Goes through a text once.
    pub fn of(text: &str) -> Self {
        let characters = &*CHARACTERS;
        let mut summary = Self {
            traits: 0,
            encodings: EVERY_ENCODING,
        };
        for character in text.chars() {
            let info = characters.info(character);
            summary.traits |= info.traits;
            summary.encodings &= info.encodings;
            if !character.is_ascii() {
                summary.traits |= traits::NOT_ASCII;
                if !is_stable(character) {
                    summary.traits |= traits::UNSTABLE;
                }
            }
        }
        summary
    }

    /// Whether any character has this trait.
    pub fn has(self, bit: u32) -> bool {
        self.traits & bit != 0
    }
}
