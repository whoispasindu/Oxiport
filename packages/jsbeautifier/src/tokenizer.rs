//! `core/tokenizer.py` and `javascript/tokenizer.py`.

use std::rc::Rc;

use crate::chars::{is_digit, is_newline, unify_breaks};
use crate::literals::{identifier_end, number_end, punct_end};
use crate::scanner::Scanner;
use crate::settings::Settings;
use crate::stop::{Step, Ticks, decline};
use crate::templates::{Templates, strip};
use crate::token::{Kind, START, Token, Tokens};
use crate::words::is_reserved;
use crate::xml::{Matcher, Tag};

const MOST_NESTED: usize = 50;

#[derive(Debug)]
pub struct Tokenizer<'a> {
    pub input: Scanner,
    pub settings: &'a Settings,
    pub templates: Templates,
    pub tokens: Tokens,
    pub ticks: Ticks,
    xml: Matcher,
    newlines: usize,
    whitespace_before: Rc<str>,
    in_html_comment: bool,
    pub has_char_escapes: bool,
    pub nesting: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(text: &str, settings: &'a Settings) -> Self {
        Self {
            input: Scanner::new(text),
            settings,
            templates: settings.templates(),
            tokens: Tokens::new(),
            ticks: Ticks::default(),
            xml: Matcher::default(),
            newlines: 0,
            whitespace_before: "".into(),
            in_html_comment: false,
            has_char_escapes: false,
            nesting: 0,
        }
    }

    pub fn go_deeper(&mut self) -> Step {
        self.nesting += 1;
        if self.nesting > MOST_NESTED {
            return decline();
        }
        Ok(())
    }

    pub fn tokenize(mut self) -> Step<Tokens> {
        let mut previous = START;
        let mut open = None;
        let mut stack = Vec::new();
        loop {
            let current = self.next_with_comments(previous)?;
            if self.is_opening(current) {
                stack.push(open);
                open = Some(current);
            } else if let Some(opening) = open
                && self.closes(current, opening)
            {
                if let Some(token) = self.tokens.all.get_mut(current) {
                    token.opened = Some(opening);
                }
                open = stack.pop().flatten();
            }
            self.tokens.main.push(current);
            previous = current;
            if self.kind(current) == Kind::Eof {
                return Ok(self.tokens);
            }
        }
    }

    fn kind(&self, id: usize) -> Kind {
        self.tokens
            .all
            .get(id)
            .map_or(Kind::Eof, |token| token.kind)
    }

    fn text(&self, id: usize) -> &str {
        self.tokens.all.get(id).map_or("", |token| &token.text)
    }

    fn is_opening(&self, id: usize) -> bool {
        matches!(self.kind(id), Kind::StartBlock | Kind::StartExpr)
    }

    fn closes(&self, current: usize, open: usize) -> bool {
        matches!(self.kind(current), Kind::EndBlock | Kind::EndExpr)
            && matches!(
                (self.text(current), self.text(open)),
                ("]", "[") | (")", "(") | ("}", "{")
            )
    }

    fn next_with_comments(&mut self, previous: usize) -> Step<usize> {
        let mut comments = Vec::new();
        loop {
            let from = self.input.pos;
            let token = self.next_token(previous)?;
            self.input.count(&mut self.ticks, from)?;
            let id = self.tokens.all.len();
            let is_comment = token.is_comment();
            self.tokens.all.push(token);
            if is_comment {
                comments.push(id);
                continue;
            }
            if let Some(token) = self.tokens.all.get_mut(id) {
                token.comments_before = comments;
                token.previous = Some(previous);
            }
            return Ok(id);
        }
    }

    pub fn token(&self, kind: Kind, text: &str) -> Token {
        let mut token = Token::new(kind, text);
        token.newlines = self.newlines;
        token.whitespace_before = self.whitespace_before.clone();
        token
    }

    fn read_whitespace(&mut self) {
        let is_blank = |letter| {
            matches!(
                letter,
                '\t' | ' '
                    | '\u{a0}'
                    | '\u{1680}'
                    | '\u{180e}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
            ) || matches!(letter, '\u{2000}'..='\u{200a}')
                || is_newline(letter)
        };
        let end = self
            .input
            .find(self.input.pos, |_, letter| !is_blank(letter));
        let found = unify_breaks(self.input.take_to(end));
        let mut lines = found.rsplit('\n');
        self.whitespace_before = lines.next().unwrap_or_default().into();
        self.newlines = lines.count();
    }

    fn next_token(&mut self, previous: usize) -> Step<Token> {
        self.read_whitespace();
        let Some(letter) = self.input.peek(0) else {
            return Ok(self.token(Kind::Eof, ""));
        };
        if let Some(token) = self.read_non_javascript(letter) {
            return Ok(token);
        }
        if matches!(letter, '`' | '\'' | '"') {
            return self.read_string(letter);
        }
        if letter == '#' && self.input.peek(1) == Some('{') {
            self.input.pos += 2;
            return Ok(self.token(Kind::StartBlock, "#{"));
        }
        if let Some(token) = self.read_word(previous) {
            return Ok(token);
        }
        if let Some(token) = self.read_single(letter) {
            return Ok(token);
        }
        if let Some(token) = self.read_comment(letter) {
            return Ok(token);
        }
        if letter == '/' && self.allows_regexp(previous)? {
            return Ok(self.read_regexp());
        }
        if self.settings.e4x
            && letter == '<'
            && self.allows_regexp(previous)?
            && let Some(token) = self.read_xml()?
        {
            return Ok(token);
        }
        self.read_punctuation()
    }

    fn read_single(&mut self, letter: char) -> Option<Token> {
        let kind = match letter {
            '(' | '[' => Kind::StartExpr,
            ')' | ']' => Kind::EndExpr,
            '{' => Kind::StartBlock,
            '}' => Kind::EndBlock,
            ';' => Kind::Semicolon,
            ',' => Kind::Comma,
            '.' if self
                .input
                .peek(1)
                .is_some_and(|next| next != '.' && !is_digit(next)) =>
            {
                Kind::Dot
            }
            _ => return None,
        };
        self.input.pos += 1;
        Some(self.token(kind, letter.encode_utf8(&mut [0; 4])))
    }

    fn read_word(&mut self, previous: usize) -> Option<Token> {
        let word = self.templates.read_identifier(&mut self.input);
        if word.is_empty() {
            let end = number_end(&self.input, self.input.pos)?;
            let number = self.input.take_to(end);
            return Some(self.token(Kind::Word, &number));
        }
        let word = unify_breaks(word);
        let before = self.kind(previous);
        let is_property = before == Kind::Dot
            || (before == Kind::Reserved && matches!(self.text(previous), "set" | "get"));
        let kind = if is_property || !is_reserved(&word) {
            Kind::Word
        } else if matches!(word.as_str(), "in" | "of") && matches!(before, Kind::Word | Kind::Str) {
            Kind::Operator
        } else {
            Kind::Reserved
        };
        Some(self.token(kind, &word))
    }

    fn read_comment(&mut self, letter: char) -> Option<Token> {
        if letter != '/' {
            return None;
        }
        match self.input.peek(1)? {
            '*' => Some(self.read_block_comment()),
            '/' => {
                let start = self.input.take_to(self.input.pos + 2);
                let end = self.input.find(self.input.pos, |_, c| is_newline(c));
                let comment = start + &self.input.take_to(end);
                Some(self.token(Kind::Comment, &comment))
            }
            _ => None,
        }
    }

    fn read_block_comment(&mut self) -> Token {
        let mut comment = self.input.take_to(self.input.pos + 2);
        comment += &self.input.read_until("*/", true);
        let directives = crate::directives::read(&comment);
        if directives
            .as_ref()
            .and_then(|found| found.ignore.as_deref())
            == Some("start")
        {
            comment += &crate::directives::read_ignored(&mut self.input);
        }
        let comment = unify_breaks(comment);
        let mut token = self.token(Kind::BlockComment, &comment);
        token.directives = directives.map(Rc::new);
        token
    }

    fn allows_regexp(&self, previous: usize) -> Step<bool> {
        let Some(token) = self.tokens.all.get(previous) else {
            return decline();
        };
        Ok(match token.kind {
            Kind::Reserved => matches!(
                &*token.text,
                "return" | "case" | "throw" | "else" | "do" | "typeof" | "yield"
            ),
            Kind::EndExpr => {
                let opened = token.opened.and_then(|id| self.tokens.all.get(id));
                let before = opened.and_then(|open| open.previous);
                &*token.text == ")"
                    && before.is_some_and(|id| {
                        self.kind(id) == Kind::Reserved
                            && matches!(self.text(id), "if" | "while" | "for")
                    })
            }
            kind => matches!(
                kind,
                Kind::Comment
                    | Kind::StartExpr
                    | Kind::StartBlock
                    | Kind::Start
                    | Kind::EndBlock
                    | Kind::Operator
                    | Kind::Equals
                    | Kind::Eof
                    | Kind::Semicolon
                    | Kind::Comma
            ),
        })
    }

    fn read_regexp(&mut self) -> Token {
        let mut escaped = false;
        let mut in_class = false;
        let end = self.input.find(self.input.pos + 1, |_, letter| {
            let stops = (!escaped && !in_class && letter == '/') || is_newline(letter);
            if !stops {
                if escaped {
                    escaped = false;
                } else {
                    escaped = letter == '\\';
                    in_class = letter == '[' || (in_class && letter != ']');
                }
            }
            stops
        });
        let mut found = self.input.take_to(end);
        if self.input.peek(0) == Some('/') {
            found.push('/');
            self.input.pos += 1;
            let flags = identifier_end(&self.input, self.input.pos).unwrap_or(self.input.pos);
            found += &self.input.take_to(flags);
        }
        self.token(Kind::Str, &found)
    }

    fn next_tag(&mut self) -> Step<Option<Tag>> {
        if !self.input.has_next() {
            return Ok(None);
        }
        let (tag, tried) = self.xml.next_tag(&self.input, self.input.pos);
        self.ticks.add(tried * 16)?;
        Ok(tag)
    }

    fn slice(&self, (start, end): (usize, usize)) -> String {
        (start..end).filter_map(|at| self.input.get(at)).collect()
    }

    fn read_xml(&mut self) -> Step<Option<Token>> {
        let mut found = self.next_tag()?;
        let Some(first) = found.as_ref().filter(|tag| !tag.is_end_tag) else {
            if let Some(tag) = found {
                self.input.pos = tag.end;
            }
            return Ok(None);
        };
        let root = trim_braces(&self.slice(first.name));
        let is_curly = root.starts_with('{');
        let mut depth = 0i64;
        let mut xml = String::new();
        while let Some(tag) = &found {
            let name = self.slice(tag.name);
            let is_single = tag.is_closed || name.starts_with("![CDATA[");
            if !is_single && (name == root || (is_curly && !name.is_empty())) {
                depth += if tag.is_end_tag { -1 } else { 1 };
            }
            xml += &self.input.take_to(tag.end);
            if depth <= 0 {
                break;
            }
            found = self.next_tag()?;
        }
        if found.is_none() {
            if !self.input.has_next() {
                return decline();
            }
            xml += &self.input.take_to(self.input.len());
        }
        Ok(Some(self.token(Kind::Str, &unify_breaks(xml))))
    }

    fn read_non_javascript(&mut self, letter: char) -> Option<Token> {
        let is_first = self.tokens.main.is_empty();
        match letter {
            '#' => self.read_hash(is_first),
            '<' if is_first && self.input.starts("<!--") => {
                let end = self.input.find(self.input.pos + 4, |_, c| is_newline(c));
                let comment = self.input.take_to(end);
                self.in_html_comment = true;
                Some(self.token(Kind::Comment, &comment))
            }
            '-' if self.in_html_comment && self.input.starts("-->") => {
                self.input.pos += 3;
                self.in_html_comment = false;
                Some(self.token(Kind::Comment, "-->"))
            }
            _ => None,
        }
    }

    fn read_hash(&mut self, is_first: bool) -> Option<Token> {
        if (is_first && self.input.starts("#!")) || self.input.starts("#include") {
            let line = self.input.read_line();
            return Some(self.token(Kind::Unknown, &format!("{}\n", strip(&line))));
        }
        if !self.input.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            return None;
        }
        let end = self
            .input
            .find(self.input.pos + 2, |_, c| matches!(c, '#' | '='));
        let mut sharp = self.input.take_to(end + 1);
        if !sharp.ends_with('#') {
            for pair in ["[]", "{}"] {
                if self.input.starts(pair) {
                    sharp += pair;
                    self.input.pos += 2;
                    break;
                }
            }
        }
        Some(self.token(Kind::Word, &sharp))
    }

    /// Declines at the end of the text, which an end tag of E4X can leave: the original has no text there.
    fn read_punctuation(&mut self) -> Step<Token> {
        let Some(end) = punct_end(&self.input, self.input.pos) else {
            let Some(letter) = self.input.next() else {
                return decline();
            };
            return Ok(self.token(Kind::Unknown, letter.encode_utf8(&mut [0; 4])));
        };
        let found = self.input.take_to(end);
        let kind = match found.as_str() {
            "=" => Kind::Equals,
            "?." => Kind::Dot,
            _ => Kind::Operator,
        };
        Ok(self.token(kind, &found))
    }
}

/// `re.sub(r"^{\s+", "{", re.sub(r"\s+}$", "}", name))`.
fn trim_braces(name: &str) -> String {
    let mut result = name.to_owned();
    let (body, newline) = match name.strip_suffix('\n') {
        Some(body) => (body, "\n"),
        None => (name, ""),
    };
    if let Some(inner) = body.strip_suffix('}') {
        result = format!(
            "{}}}{newline}",
            inner.trim_end_matches(crate::chars::is_space)
        );
    }
    match result.strip_prefix('{') {
        Some(inner) => format!("{{{}", inner.trim_start_matches(crate::chars::is_space)),
        None => result,
    }
}
