//! `StateInline`

use std::collections::HashMap;

use crate::config::Context;
use crate::token::Token;

#[derive(Clone, Copy)]
pub struct Delimiter {
    pub marker: u8,
    pub length: i64,
    pub token: usize,
    pub end: Option<usize>,
    pub open: bool,
    pub close: bool,
}

pub struct State<'s, 'c> {
    pub src: &'s str,
    pub context: &'s mut Context<'c>,
    pub tokens: Vec<Token>,
    pub pos: usize,
    pub pos_max: usize,
    pub level: i64,
    pub pending: String,
    pending_level: i64,
    pub cache: HashMap<usize, usize>,
    /// All lists of delimiters. The first one is that of the whole text.
    pub lists: Vec<Vec<Delimiter>>,
    current: usize,
    previous: Vec<usize>,
    /// The lists that belong to opening tags, in the order of the tags.
    pub tag_lists: Vec<usize>,
    /// Run length of backticks to the last place where one starts.
    pub backticks: Option<HashMap<usize, usize>>,
    /// The last places of the ends of HTML constructs.
    pub html_ends: HashMap<&'static str, Option<usize>>,
}

impl<'s, 'c> State<'s, 'c> {
    pub fn new(src: &'s str, context: &'s mut Context<'c>) -> Self {
        State {
            src,
            context,
            tokens: Vec::new(),
            pos: 0,
            pos_max: src.len(),
            level: 0,
            pending: String::new(),
            pending_level: 0,
            cache: HashMap::new(),
            lists: vec![Vec::new()],
            current: 0,
            previous: Vec::new(),
            tag_lists: Vec::new(),
            backticks: None,
            html_ends: HashMap::new(),
        }
    }

    pub fn push_pending(&mut self) {
        let mut token = Token::new("text", "", 0);
        token.content = std::mem::take(&mut self.pending);
        token.level = self.pending_level;
        self.tokens.push(token);
    }

    pub fn push(&mut self, mut token: Token) {
        if !self.pending.is_empty() {
            self.push_pending();
        }
        if token.nesting < 0 {
            self.level -= 1;
            self.current = self.previous.pop().unwrap_or(0);
        }
        token.level = self.level;
        if token.nesting > 0 {
            self.level += 1;
            self.previous.push(self.current);
            self.current = self.lists.len();
            self.lists.push(Vec::new());
            self.tag_lists.push(self.current);
        }
        self.pending_level = self.level;
        self.tokens.push(token);
    }

    pub fn add_delimiter(&mut self, delimiter: Delimiter) {
        if let Some(list) = self.lists.get_mut(self.current) {
            list.push(delimiter);
        }
    }
}
