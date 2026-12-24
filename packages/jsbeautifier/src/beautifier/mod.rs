//! `javascript/beautifier.py`, one file for each group of handlers.

mod blocks;
mod comments;
mod expressions;
mod operators;
mod simple;
mod statements;
mod words;

use std::rc::Rc;

use crate::flags::{Flags, Frames, Mode};
use crate::output::Output;
use crate::settings::Settings;
use crate::stop::{Step, Ticks, decline};
use crate::token::{Kind, Token, Tokens};
use crate::words::is_positionable;

const SPECIAL_WORDS: &[&str] = &[
    "case", "return", "do", "if", "throw", "else", "await", "break", "continue", "async",
];
const RESTRICTED: &[&str] = &["async", "break", "continue", "return", "throw", "yield"];
const DECLARATIONS: &[&str] = &["var", "let", "const"];

pub struct Beautifier<'a> {
    settings: &'a Settings,
    keep_array_indentation: bool,
    tokens: Tokens,
    /// Where `peek` reads from in the tokens that are not comments.
    position: usize,
    output: Output,
    frames: Frames,
    last_last_text: Rc<str>,
    ticks: Ticks,
}

impl<'a> Beautifier<'a> {
    pub fn new(settings: &'a Settings, tokens: Tokens, mut output: Output) -> Self {
        output.set_indent(0, 0);
        let mut beautifier = Self {
            settings,
            keep_array_indentation: settings.keep_array_indentation,
            tokens,
            position: 0,
            frames: Frames::new(Mode::BlockStatement),
            last_last_text: "".into(),
            ticks: Ticks::default(),
            output,
        };
        let line = beautifier.output.line_number();
        beautifier.flags_mut().start_line_index = line;
        beautifier
    }

    pub fn run(mut self, eol: &str) -> Step<String> {
        while let Some(&current) = self.tokens.main.get(self.position) {
            self.position += 1;
            self.handle_token(current, false)?;
            self.last_last_text = self.last_text();
            self.flags_mut().last_token = current;
            self.ticks.add(64)?;
        }
        self.output.code(eol)
    }

    fn handle_token(&mut self, current: usize, preserve: bool) -> Step {
        match self.kind(current) {
            Kind::StartExpr => self.handle_start_expr(current),
            Kind::EndExpr => self.handle_end_expr(current),
            Kind::StartBlock => self.handle_start_block(current),
            Kind::EndBlock => self.handle_end_block(current),
            Kind::Word | Kind::Reserved => self.handle_word(current),
            Kind::Semicolon => self.handle_semicolon(current),
            Kind::Str => self.handle_string(current),
            Kind::Equals => self.handle_equals(current),
            Kind::Operator => self.handle_operator(current),
            Kind::Comma => self.handle_comma(current),
            Kind::BlockComment => self.handle_block_comment(current, preserve),
            Kind::Comment => self.handle_comment(current, preserve),
            Kind::Dot => self.handle_dot(current),
            Kind::Eof => self.handle_eof(current),
            Kind::Start | Kind::Unknown => self.handle_unknown(current, preserve),
        }
    }

    fn token(&self, id: usize) -> Step<&Token> {
        match self.tokens.all.get(id) {
            Some(token) => Ok(token),
            None => decline(),
        }
    }

    fn kind(&self, id: usize) -> Kind {
        self.tokens
            .all
            .get(id)
            .map_or(Kind::Eof, |token| token.kind)
    }

    fn text(&self, id: usize) -> Rc<str> {
        self.tokens
            .all
            .get(id)
            .map_or_else(|| "".into(), |token| token.text.clone())
    }

    fn newlines(&self, id: usize) -> usize {
        self.tokens.all.get(id).map_or(0, |token| token.newlines)
    }

    fn previous_of(&self, id: usize) -> Option<usize> {
        self.tokens.all.get(id).and_then(|token| token.previous)
    }

    /// `self._tokens.peek(ahead)`.
    fn peek(&self, ahead: isize) -> Option<usize> {
        let index = self.position.checked_add_signed(ahead)?;
        self.tokens.main.get(index).copied()
    }

    /// The token that the original reads attributes of.
    fn peeked(&self, ahead: isize) -> Step<usize> {
        match self.peek(ahead) {
            Some(id) => Ok(id),
            None => decline(),
        }
    }

    fn flags(&self) -> &Flags {
        self.frames.get(self.frames.current)
    }

    fn flags_mut(&mut self) -> &mut Flags {
        self.frames.get_mut(self.frames.current)
    }

    fn previous_flags(&self) -> &Flags {
        self.frames.get(self.frames.previous)
    }

    fn parent_flags(&self) -> Step<&Flags> {
        match self.flags().parent {
            Some(parent) => Ok(self.frames.get(parent)),
            None => decline(),
        }
    }

    fn mode(&self) -> Mode {
        self.flags().mode
    }

    fn last(&self) -> usize {
        self.flags().last_token
    }

    fn last_kind(&self) -> Kind {
        self.kind(self.last())
    }

    fn last_text(&self) -> Rc<str> {
        self.text(self.last())
    }

    /// `reserved_array`.
    fn reserved_in(&self, id: Option<usize>, words: &[&str]) -> bool {
        id.and_then(|id| self.tokens.all.get(id))
            .is_some_and(|token| token.kind == Kind::Reserved && words.contains(&&*token.text))
    }

    fn reserved(&self, id: Option<usize>, word: &str) -> bool {
        self.reserved_in(id, &[word])
    }

    fn last_reserved_in(&self, words: &[&str]) -> bool {
        self.reserved_in(Some(self.last()), words)
    }

    fn last_reserved_starter(&self) -> bool {
        self.last_kind() == Kind::Reserved && crate::words::is_line_starter(&self.last_text())
    }

    fn is_array(&self, mode: Mode) -> bool {
        mode == Mode::ArrayLiteral
    }

    fn is_expression(&self, mode: Mode) -> bool {
        matches!(
            mode,
            Mode::Expression | Mode::ForInitializer | Mode::Conditional
        )
    }

    fn space(&mut self) {
        self.output.space_before_token = true;
    }

    fn set_output_indent(&mut self) -> bool {
        let (level, alignment) = (self.flags().indentation_level, self.flags().alignment);
        self.output.set_indent(level, alignment)
    }

    fn indent(&mut self) {
        self.flags_mut().indentation_level += 1;
        self.set_output_indent();
    }

    fn deindent(&mut self) {
        let level = self.flags().indentation_level;
        let above = self
            .flags()
            .parent
            .is_none_or(|parent| level > self.frames.get(parent).indentation_level);
        if level > 0 && above {
            self.flags_mut().indentation_level -= 1;
        }
        self.set_output_indent();
    }

    fn set_mode(&mut self, mode: Mode) {
        let added_newline = self.output.just_added_newline();
        self.frames.push(mode, added_newline);
        let line = self.output.line_number();
        self.flags_mut().start_line_index = line;
        self.set_output_indent();
    }

    fn restore_mode(&mut self) -> Step {
        if self.frames.pop() && self.previous_flags().mode == Mode::Statement {
            self.remove_redundant_indentation()?;
        }
        self.set_output_indent();
        Ok(())
    }

    fn remove_redundant_indentation(&mut self) -> Step {
        let frame = self.previous_flags();
        if frame.multiline_frame || matches!(frame.mode, Mode::ForInitializer | Mode::Conditional) {
            return Ok(());
        }
        let start = frame.start_line_index;
        self.ticks
            .add(self.output.line_number().saturating_sub(start))?;
        self.output.remove_indent(start);
        Ok(())
    }

    fn allow_wrap_or_preserved_newline(&mut self, current: usize, force: bool) -> Step {
        if self.output.just_added_newline() {
            return Ok(());
        }
        let settings = self.settings;
        let mut should = (settings.preserve_newlines && self.newlines(current) > 0) || force;
        let last_is = is_positionable(&self.last_text());
        let current_is = is_positionable(&self.text(current));
        if last_is || current_is {
            let before = settings.operator_position() != crate::settings::OperatorPosition::After;
            should = should && ((last_is && before) || current_is);
        }
        if should {
            self.print_newline(false, true)?;
        } else if settings.wrap_line_length > 0 && !self.last_reserved_in(RESTRICTED) {
            self.output.set_wrap_point();
        }
        Ok(())
    }

    /// Ends statements that are open, as far as the next word allows it.
    fn end_statements(&mut self) -> Step {
        let next = self.peek(0);
        while self.mode() == Mode::Statement
            && !(self.flags().if_block && self.reserved(next, "else"))
            && !self.flags().do_block
        {
            self.restore_mode()?;
        }
        Ok(())
    }

    /// Ends all statements when a container closes.
    fn close_statements(&mut self) -> Step {
        while self.mode() == Mode::Statement {
            self.restore_mode()?;
        }
        Ok(())
    }

    fn print_newline(&mut self, force: bool, preserve: bool) -> Step {
        if !preserve {
            let text = self.last_text();
            if !matches!(&*text, ";" | "," | "=")
                && (self.last_kind() != Kind::Operator || matches!(&*text, "--" | "++"))
            {
                self.end_statements()?;
            }
        }
        if self.output.add_new_line(force) {
            self.flags_mut().multiline_frame = true;
        }
        Ok(())
    }

    fn print_token_line_indentation(&mut self, current: usize) -> Step {
        if !self.output.just_added_newline() {
            return Ok(());
        }
        let is_array = self.is_array(self.mode());
        let token = self.token(current)?;
        if self.keep_array_indentation && token.newlines > 0 && (is_array || &*token.text == "[") {
            let whitespace = token.whitespace_before.clone();
            self.output.clear_indent();
            self.output.push(whitespace);
            self.output.space_before_token = false;
        } else if self.set_output_indent() {
            self.flags_mut().line_indent_level = self.flags().indentation_level;
        }
        Ok(())
    }

    fn print_token(&mut self, current: usize) -> Step {
        let text = self.text(current);
        self.print_as(current, text)
    }

    /// `print_token` with a string.
    fn print_as(&mut self, current: usize, text: Rc<str>) -> Step {
        if self.output.raw {
            let token = self.token(current)?;
            let (newlines, whitespace) = (token.newlines, token.whitespace_before.clone());
            let text = token.text.clone();
            self.output.add_raw_token(newlines, whitespace, text);
            return Ok(());
        }
        let after_comma = self
            .previous_of(current)
            .is_some_and(|id| self.kind(id) == Kind::Comma);
        if self.settings.comma_first
            && after_comma
            && self.output.just_added_newline()
            && self.output.previous_ends_with_comma()?
        {
            self.output.pull_back_comma();
            self.print_token_line_indentation(current)?;
            self.output.add_token(",".into())?;
            self.space();
        }
        self.print_token_line_indentation(current)?;
        self.output.non_breaking_space = true;
        self.output.add_token(text)?;
        if self.output.previous_token_wrapped {
            self.flags_mut().multiline_frame = true;
        }
        Ok(())
    }
}
