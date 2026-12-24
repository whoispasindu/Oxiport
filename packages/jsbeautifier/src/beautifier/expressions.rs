//! `handle_start_expr` and `handle_end_expr`.

use super::Beautifier;
use crate::flags::Mode;
use crate::stop::Step;
use crate::token::Kind;
use crate::words::is_line_starter;

impl Beautifier<'_> {
    pub(super) fn handle_start_expr(&mut self, current: usize) -> Step {
        if !self.start_of_statement(current)? {
            self.handle_whitespace_and_comments(current, false)?;
        }
        let next_mode = if &*self.text(current) == "[" {
            if self.last_kind() == Kind::Word || &*self.last_text() == ")" {
                return self.open_index(current);
            }
            self.open_array()?
        } else {
            self.before_parenthesis(current)?
        };
        let text = self.last_text();
        if &*text == ";" || self.last_kind() == Kind::StartBlock {
            self.print_newline(false, false)?;
        } else if matches!(
            self.last_kind(),
            Kind::EndExpr | Kind::StartExpr | Kind::EndBlock | Kind::Comma
        ) || &*text == "."
        {
            let force = self.newlines(current) > 0;
            self.allow_wrap_or_preserved_newline(current, force)?;
        }
        self.print_token(current)?;
        self.set_mode(next_mode);
        if self.settings.space_in_paren {
            self.space();
        }
        self.indent();
        Ok(())
    }

    /// `[` after a word or `)`.
    fn open_index(&mut self, current: usize) -> Step {
        if self.last_reserved_starter() {
            self.space();
        }
        self.print_token(current)?;
        self.set_mode(Mode::Expression);
        self.indent();
        if self.settings.space_in_paren {
            self.space();
        }
        Ok(())
    }

    fn open_array(&mut self) -> Step<Mode> {
        if self.is_array(self.mode())
            && (&*self.last_text() == "["
                || (&*self.last_text() == "," && matches!(&*self.last_last_text, "]" | "}")))
            && !self.keep_array_indentation
        {
            self.print_newline(false, false)?;
        }
        if !matches!(
            self.last_kind(),
            Kind::StartExpr | Kind::EndExpr | Kind::Word | Kind::Operator | Kind::Dot
        ) {
            self.space();
        }
        Ok(Mode::ArrayLiteral)
    }

    fn before_parenthesis(&mut self, current: usize) -> Step<Mode> {
        let mut next_mode = Mode::Expression;
        match self.last_kind() {
            Kind::Reserved => next_mode = self.after_reserved(current)?,
            Kind::Equals | Kind::Operator => {
                if !self.start_of_object_property()? {
                    self.allow_wrap_or_preserved_newline(current, false)?;
                }
            }
            Kind::Word => self.after_name()?,
            _ => self.allow_wrap_or_preserved_newline(current, false)?,
        }
        let is_keyword = self.last_kind() == Kind::Reserved
            && matches!(&*self.flags().last_word, "function" | "typeof");
        let is_generator = &*self.last_text() == "*"
            && (matches!(&*self.last_last_text, "function" | "yield")
                || (self.mode() == Mode::ObjectLiteral
                    && matches!(&*self.last_last_text, "{" | ",")));
        if is_keyword || is_generator {
            self.output.space_before_token = self.settings.space_after_anon_function;
        }
        Ok(next_mode)
    }

    fn after_reserved(&mut self, current: usize) -> Step<Mode> {
        let text = self.last_text();
        match &*text {
            "for" => {
                self.output.space_before_token = self.settings.space_before_conditional;
                return Ok(Mode::ForInitializer);
            }
            "if" | "while" | "switch" => {
                self.output.space_before_token = self.settings.space_before_conditional;
                return Ok(Mode::Conditional);
            }
            _ => {}
        }
        if matches!(&*self.flags().last_word, "await" | "async") {
            self.space();
        } else if &*text == "import" && self.token(current)?.whitespace_before.is_empty() {
            self.output.space_before_token = false;
        } else if is_line_starter(&text) || &*text == "catch" {
            self.space();
        }
        Ok(Mode::Expression)
    }

    /// `name (` or `name(`.
    fn after_name(&mut self) -> Step {
        self.output.space_before_token = false;
        if !self.settings.space_after_named_function {
            return Ok(());
        }
        let Some(two) = self.peek(-3) else {
            return Ok(());
        };
        let three = self.peek(-4);
        let words = ["async", "function"];
        let star = &*self.text(two) == "*";
        if self.reserved_in(Some(two), &words) || (star && self.reserved_in(three, &words)) {
            self.space();
        } else if self.mode() == Mode::ObjectLiteral {
            let is_first = if matches!(&*self.text(two), "{" | ",") {
                true
            } else if star {
                let three = self.peeked(-4)?;
                matches!(&*self.text(three), "{" | ",")
            } else {
                false
            };
            if is_first {
                self.space();
            }
        } else if self
            .flags()
            .parent
            .is_some_and(|parent| self.frames.get(parent).class_start_block)
        {
            self.space();
        }
        Ok(())
    }

    pub(super) fn handle_end_expr(&mut self, current: usize) -> Step {
        self.close_statements()?;
        self.handle_whitespace_and_comments(current, false)?;
        if self.flags().multiline_frame {
            let force = &*self.text(current) == "]"
                && self.is_array(self.mode())
                && !self.keep_array_indentation;
            self.allow_wrap_or_preserved_newline(current, force)?;
        }
        if self.settings.space_in_paren {
            if self.last_kind() == Kind::StartExpr && !self.settings.space_in_empty_paren {
                self.output.space_before_token = false;
                self.output.trim(false);
            } else {
                self.space();
            }
        }
        self.deindent();
        self.print_token(current)?;
        self.restore_mode()?;
        self.remove_redundant_indentation()?;
        if self.flags().do_while && self.previous_flags().mode == Mode::Conditional {
            let previous = self.frames.previous;
            self.frames.get_mut(previous).mode = Mode::Expression;
            self.flags_mut().do_block = false;
            self.flags_mut().do_while = false;
        }
        Ok(())
    }
}
