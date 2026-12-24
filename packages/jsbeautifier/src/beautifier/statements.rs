//! `handle_whitespace_and_comments` and `start_of_statement`.

use super::{Beautifier, DECLARATIONS, RESTRICTED};
use crate::flags::Mode;
use crate::stop::Step;
use crate::token::Kind;

impl Beautifier<'_> {
    pub(super) fn handle_whitespace_and_comments(
        &mut self,
        current: usize,
        preserve: bool,
    ) -> Step {
        let mut newlines = self.newlines(current);
        let keep = self.keep_array_indentation && self.is_array(self.mode());
        let comments = self.token(current)?.comments_before.clone();
        for comment in comments {
            self.handle_whitespace_and_comments(comment, preserve)?;
            self.handle_token(comment, preserve)?;
            self.ticks.add(64)?;
        }
        if keep {
            for index in 0..newlines {
                self.print_newline(index > 0, preserve)?;
            }
            return Ok(());
        }
        let most = self.settings.max_preserve_newlines;
        if most != 0 && i64::try_from(newlines).is_ok_and(|found| found > most) {
            newlines = usize::try_from(most).unwrap_or_default();
        }
        if self.settings.preserve_newlines && newlines > 1 {
            self.print_newline(false, preserve)?;
            for _ in 1..newlines {
                self.print_newline(true, preserve)?;
            }
        }
        Ok(())
    }

    pub(super) fn start_of_object_property(&mut self) -> Step<bool> {
        Ok(self.parent_flags()?.mode == Mode::ObjectLiteral
            && self.mode() == Mode::Statement
            && self.is_after_key())
    }

    /// After the `:` of a property, or after `get` or `set`.
    fn is_after_key(&self) -> bool {
        (&*self.last_text() == ":" && self.flags().ternary_depth == 0)
            || self.last_reserved_in(&["get", "set"])
    }

    fn starts_statement(&mut self, current: usize) -> Step<bool> {
        let id = Some(current);
        let kind = self.kind(current);
        let is_word = kind == Kind::Word;
        if (self.last_reserved_in(DECLARATIONS) && is_word) || self.last_reserved_in(&["do"]) {
            return Ok(true);
        }
        if self.last_reserved_in(RESTRICTED)
            && self.newlines(current) == 0
            && !(self.parent_flags()?.mode == Mode::ObjectLiteral && self.mode() == Mode::Statement)
        {
            return Ok(true);
        }
        let comments = !self.token(current)?.comments_before.is_empty();
        if self.last_reserved_in(&["else"]) && !(self.reserved(id, "if") && !comments) {
            return Ok(true);
        }
        let after_condition = self.last_kind() == Kind::EndExpr
            && matches!(
                self.previous_flags().mode,
                Mode::ForInitializer | Mode::Conditional
            );
        let after_word = self.last_kind() == Kind::Word
            && self.mode() == Mode::BlockStatement
            && !self.flags().in_case
            && !matches!(&*self.text(current), "--" | "++")
            && &*self.last_last_text != "function"
            && !matches!(kind, Kind::Word | Kind::Reserved);
        let in_object = self.mode() == Mode::ObjectLiteral && self.is_after_key();
        Ok(after_condition || after_word || in_object)
    }

    pub(super) fn start_of_statement(&mut self, current: usize) -> Step<bool> {
        if !self.starts_statement(current)? {
            return Ok(false);
        }
        self.set_mode(Mode::Statement);
        self.indent();
        self.handle_whitespace_and_comments(current, true)?;
        if !self.start_of_object_property()? {
            let force = self.reserved_in(Some(current), &["do", "for", "if", "while"]);
            self.allow_wrap_or_preserved_newline(current, force)?;
        }
        Ok(true)
    }
}
