//! The short handlers: semicolons, strings, equals, commas, dots, unknown text and the end.

use super::Beautifier;
use crate::flags::Mode;
use crate::stop::{Step, decline};
use crate::token::Kind;

impl Beautifier<'_> {
    pub(super) fn handle_semicolon(&mut self, current: usize) -> Step {
        if self.start_of_statement(current)? {
            self.output.space_before_token = false;
        } else {
            self.handle_whitespace_and_comments(current, false)?;
        }
        self.end_statements()?;
        self.flags_mut().import_block = false;
        self.print_token(current)
    }

    pub(super) fn handle_string(&mut self, current: usize) -> Step {
        let token = self.token(current)?;
        let is_template = token.text.starts_with('`');
        let is_tight = token.newlines == 0 && token.whitespace_before.is_empty();
        let previous = token.previous;
        let tagged = is_template
            && is_tight
            && (self.last_kind() == Kind::Word || &*self.previous_text(previous)? == ")");
        if !tagged {
            if self.start_of_statement(current)? {
                self.space();
            } else {
                self.before_string(current, is_template)?;
            }
        }
        self.print_token(current)
    }

    fn previous_text(&self, previous: Option<usize>) -> Step<std::rc::Rc<str>> {
        match previous {
            Some(id) => Ok(self.text(id)),
            None => decline(),
        }
    }

    fn before_string(&mut self, current: usize, is_template: bool) -> Step {
        self.handle_whitespace_and_comments(current, false)?;
        let kind = self.last_kind();
        if matches!(kind, Kind::Reserved | Kind::Word) || self.flags().inline_frame {
            self.space();
        } else if matches!(
            kind,
            Kind::Comma | Kind::StartExpr | Kind::Equals | Kind::Operator
        ) {
            if !self.start_of_object_property()? {
                self.allow_wrap_or_preserved_newline(current, false)?;
            }
        } else if is_template
            && kind == Kind::EndExpr
            && matches!(&*self.previous_text(self.previous_of(current))?, "]" | ")")
            && self.newlines(current) == 0
        {
            self.space();
        } else {
            self.print_newline(false, false)?;
        }
        Ok(())
    }

    pub(super) fn handle_equals(&mut self, current: usize) -> Step {
        if !self.start_of_statement(current)? {
            self.handle_whitespace_and_comments(current, false)?;
        }
        if self.flags().declaration_statement {
            self.flags_mut().declaration_assignment = true;
        }
        self.space();
        self.print_token(current)?;
        self.space();
        Ok(())
    }

    pub(super) fn handle_comma(&mut self, current: usize) -> Step {
        self.handle_whitespace_and_comments(current, true)?;
        self.print_token(current)?;
        self.space();
        if self.flags().declaration_statement {
            let mode = self.parent_flags()?.mode;
            if self.is_expression(mode) {
                self.flags_mut().declaration_assignment = false;
            }
            if self.flags().declaration_assignment {
                self.flags_mut().declaration_assignment = false;
                self.print_newline(false, true)?;
            } else if self.settings.comma_first {
                self.allow_wrap_or_preserved_newline(current, false)?;
            }
        } else if self.mode() == Mode::ObjectLiteral
            || (self.mode() == Mode::Statement && self.parent_flags()?.mode == Mode::ObjectLiteral)
        {
            if self.mode() == Mode::Statement {
                self.restore_mode()?;
            }
            if !self.flags().inline_frame {
                self.print_newline(false, false)?;
            }
        } else if self.settings.comma_first {
            self.allow_wrap_or_preserved_newline(current, false)?;
        }
        Ok(())
    }

    pub(super) fn handle_dot(&mut self, current: usize) -> Step {
        if !self.start_of_statement(current)? {
            self.handle_whitespace_and_comments(current, true)?;
        }
        let text = self.last_text();
        let digits = text.strip_suffix('\n').unwrap_or(&text);
        if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
            self.space();
        }
        if self.last_reserved_in(super::SPECIAL_WORDS) {
            self.output.space_before_token = false;
        } else {
            let force = &*self.last_text() == ")" && self.settings.break_chained_methods;
            self.allow_wrap_or_preserved_newline(current, force)?;
        }
        if self.settings.unindent_chained_methods && self.output.just_added_newline() {
            self.deindent();
        }
        self.print_token(current)
    }

    pub(super) fn handle_unknown(&mut self, current: usize, preserve: bool) -> Step {
        self.print_token(current)?;
        if self.text(current).ends_with('\n') {
            self.print_newline(false, preserve)?;
        }
        Ok(())
    }

    pub(super) fn handle_eof(&mut self, current: usize) -> Step {
        self.close_statements()?;
        self.handle_whitespace_and_comments(current, false)
    }
}
