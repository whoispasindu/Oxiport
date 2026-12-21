//! Finds where one statement ends and the next one starts.

use std::ops::Range;

use crate::chars::is_space;
use crate::kind::Kind;
use crate::lex::Token;
use crate::word::Word;

/// Cut tokens into statements, given as ranges of tokens.
pub fn split(text: &str, tokens: &[Token]) -> Vec<Range<usize>> {
    let mut statements = Vec::new();
    let mut splitter = Splitter::default();
    let mut start = 0;
    for (index, token) in tokens.iter().enumerate() {
        if splitter.finished && !matches!(token.kind, Kind::Whitespace | Kind::LineComment) {
            statements.push(start..index);
            start = index;
            splitter = Splitter::default();
        }
        splitter.add(token, text.get(token.start..token.end).unwrap_or_default());
    }
    let last = tokens.get(start..).unwrap_or_default();
    if last.iter().any(|token| !token.kind.is_space()) {
        statements.push(start..tokens.len());
    }
    statements
}

#[derive(Default)]
struct Splitter {
    finished: bool,
    level: isize,
    blocks: Vec<Word>,
    begins: usize,
    loop_start: Option<Word>,
    is_create: bool,
    seen_begin: bool,
}

impl Splitter {
    fn add(&mut self, token: &Token, value: &str) {
        self.level += self.change(token, value);
        if token.kind == Kind::Punctuation && value == ";" {
            self.seen_begin = false;
            self.finished |= self.level <= 0 && self.begins == 0;
        } else if token.kind == Kind::Keyword
            && value.split(is_space).find(|word| !word.is_empty()) == Some("GO")
        {
            self.finished = true;
        } else if !(token.kind.is_space()
            || matches!(token.kind, Kind::LineComment | Kind::BlockComment)
            || token.kind == Kind::Keyword && token.word == Word::Begin)
        {
            self.seen_begin = false;
        }
    }

    fn change(&mut self, token: &Token, value: &str) -> isize {
        if token.kind == Kind::Punctuation {
            return match value {
                ";" => self.semicolon(),
                "(" => 1,
                ")" => -1,
                _ => 0,
            };
        }
        if !token.kind.is_keyword() {
            return 0;
        }
        if token.kind == Kind::Ddl && starts_with_create(value) {
            self.is_create = true;
            return 0;
        }
        match token.word {
            Word::Declare if self.is_create && self.blocks.is_empty() => self.open(Word::Declare),
            Word::Begin => {
                self.seen_begin = true;
                let declared = self.close(&[Word::Declare]);
                self.open(Word::Begin) + declared
            }
            Word::Transaction
            | Word::Work
            | Word::Tran
            | Word::Distributed
            | Word::Deferred
            | Word::Immediate
            | Word::Exclusive
                if self.seen_begin && token.kind == Kind::Keyword =>
            {
                self.seen_begin = false;
                self.close(&[Word::Begin])
            }
            word => self
                .nested(word)
                .unwrap_or_else(|| self.closing_keyword(word)),
        }
    }

    fn semicolon(&mut self) -> isize {
        self.loop_start = None;
        if std::mem::take(&mut self.seen_begin) {
            self.close(&[Word::Begin])
        } else {
            0
        }
    }

    fn nested(&mut self, word: Word) -> Option<isize> {
        if self.begins == 0 {
            return None;
        }
        match word {
            Word::For | Word::While => {
                self.loop_start = Some(word);
                Some(0)
            }
            Word::Loop | Word::Do => {
                let start = self.loop_start.take();
                let block = start.or((word == Word::Loop).then_some(Word::Loop))?;
                Some(self.open(block))
            }
            Word::If | Word::Case => Some(self.open(word)),
            _ => None,
        }
    }

    fn closing_keyword(&mut self, word: Word) -> isize {
        match word {
            Word::EndIf => self.close(&[Word::If]),
            Word::EndFor => self.close(&[Word::For]),
            Word::EndWhile => self.close(&[Word::While]),
            Word::EndLoop => self.close(&[Word::Loop, Word::For, Word::While]),
            Word::EndCase => self.close(&[Word::Case]),
            Word::End => {
                self.pop();
                -1
            }
            _ => 0,
        }
    }

    fn open(&mut self, block: Word) -> isize {
        self.begins += usize::from(block == Word::Begin);
        self.blocks.push(block);
        1
    }

    fn close(&mut self, wanted: &[Word]) -> isize {
        if !self.blocks.last().is_some_and(|last| wanted.contains(last)) {
            return 0;
        }
        self.pop();
        -1
    }

    fn pop(&mut self) {
        if self.blocks.pop() == Some(Word::Begin) {
            self.begins -= 1;
        }
    }
}

fn starts_with_create(value: &str) -> bool {
    value
        .get(..6)
        .is_some_and(|start| start.eq_ignore_ascii_case("CREATE"))
}
