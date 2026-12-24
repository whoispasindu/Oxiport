//! `handle_operator`.

use super::{Beautifier, SPECIAL_WORDS};
use crate::flags::Mode;
use crate::settings::OperatorPosition;
use crate::stop::Step;
use crate::token::Kind;
use crate::words::{is_line_starter, is_positionable};

/// What an operator is where it stands.
struct Operator {
    is_generator: bool,
    is_unary: bool,
    in_ternary: bool,
}

impl Beautifier<'_> {
    fn classify(&self, current: usize) -> Operator {
        let text = self.text(current);
        let kind = self.last_kind();
        let last = self.last_text();
        let is_generator = &*text == "*"
            && (self.last_reserved_in(&["function", "yield"])
                || matches!(
                    kind,
                    Kind::StartBlock | Kind::Comma | Kind::EndBlock | Kind::Semicolon
                ));
        let is_unary = matches!(&*text, "+" | "-")
            && (matches!(
                kind,
                Kind::StartBlock | Kind::StartExpr | Kind::Equals | Kind::Operator
            ) || is_line_starter(&last)
                || &*last == ",");
        Operator {
            is_generator,
            is_unary,
            in_ternary: false,
        }
    }

    pub(super) fn handle_operator(&mut self, current: usize) -> Step {
        let mut operator = self.classify(current);
        if !self.start_of_statement(current)? {
            self.handle_whitespace_and_comments(current, !operator.is_generator)?;
        }
        let text = self.text(current);
        if &*text == "*" && self.last_kind() == Kind::Dot {
            return self.print_token(current);
        }
        if &*text == "::" {
            return self.print_token(current);
        }
        if matches!(&*text, "-" | "+") && self.start_of_object_property()? {
            return self.print_token(current);
        }
        if self.last_kind() == Kind::Operator
            && self.settings.operator_position() != OperatorPosition::After
        {
            self.allow_wrap_or_preserved_newline(current, false)?;
        }
        if &*text == ":" && self.flags().in_case {
            return self.case_colon(current);
        }
        let mut space_before = true;
        if &*text == ":" {
            if self.flags().ternary_depth == 0 {
                space_before = false;
            } else {
                self.flags_mut().ternary_depth -= 1;
                operator.in_ternary = true;
            }
        } else if &*text == "?" {
            self.flags_mut().ternary_depth += 1;
        }
        if !operator.is_unary
            && !operator.is_generator
            && self.settings.preserve_newlines
            && is_positionable(&text)
        {
            return self.positioned(current, &text, operator.in_ternary);
        }
        let (space_before, space_after) = self.spaces(current, &text, &operator, space_before)?;
        if space_before {
            self.space();
        }
        self.print_token(current)?;
        if space_after {
            self.space();
        }
        Ok(())
    }

    fn case_colon(&mut self, current: usize) -> Step {
        self.print_token(current)?;
        self.flags_mut().in_case = false;
        self.flags_mut().case_body = true;
        if self.kind(self.peeked(0)?) != Kind::StartBlock {
            self.indent();
            self.print_newline(false, false)?;
            self.flags_mut().case_block = false;
        } else {
            self.space();
            self.flags_mut().case_block = true;
        }
        Ok(())
    }

    /// An operator that `operator_position` places.
    fn positioned(&mut self, current: usize, text: &str, in_ternary: bool) -> Step {
        let is_colon = text == ":";
        let is_other_colon = is_colon && !in_ternary;
        match self.settings.operator_position() {
            OperatorPosition::Before => {
                self.output.space_before_token = !is_other_colon;
                self.print_token(current)?;
                if !is_other_colon {
                    self.allow_wrap_or_preserved_newline(current, false)?;
                }
            }
            OperatorPosition::After => {
                self.space();
                if is_other_colon {
                    self.output.space_before_token = false;
                } else if self.newlines(self.peeked(0)?) > 0 {
                    self.print_newline(false, true)?;
                } else {
                    self.allow_wrap_or_preserved_newline(current, false)?;
                }
                self.print_token(current)?;
            }
            OperatorPosition::Preserve => {
                if !is_other_colon {
                    self.allow_wrap_or_preserved_newline(current, false)?;
                }
                self.output.space_before_token =
                    !(self.output.just_added_newline() || is_other_colon);
                self.print_token(current)?;
            }
        }
        self.space();
        Ok(())
    }

    /// Whether there are spaces before and after the operator.
    fn spaces(
        &mut self,
        current: usize,
        text: &str,
        operator: &Operator,
        space_before: bool,
    ) -> Step<(bool, bool)> {
        if operator.is_generator {
            self.allow_wrap_or_preserved_newline(current, false)?;
            let after = self
                .peek(0)
                .is_some_and(|next| matches!(self.kind(next), Kind::Word | Kind::Reserved));
            Ok((false, after))
        } else if text == "..." {
            self.allow_wrap_or_preserved_newline(current, false)?;
            Ok((self.last_kind() == Kind::StartBlock, false))
        } else if matches!(text, "--" | "++" | "!" | "~") || operator.is_unary {
            self.unary_spaces(current, text)
        } else {
            Ok((space_before, true))
        }
    }

    fn unary_spaces(&mut self, current: usize, text: &str) -> Step<(bool, bool)> {
        if matches!(self.last_kind(), Kind::Comma | Kind::StartExpr) {
            self.allow_wrap_or_preserved_newline(current, false)?;
        }
        let mut before = false;
        let mut after = false;
        if self.newlines(current) > 0 && matches!(text, "--" | "++" | "~") {
            let needed = self.last_reserved_in(SPECIAL_WORDS);
            if needed && (self.previous_flags().if_block || self.previous_flags().else_block) {
                self.restore_mode()?;
            }
            self.print_newline(needed, true)?;
        }
        if &*self.last_text() == ";" && self.is_expression(self.mode()) {
            before = true;
        }
        let last = self.last_text();
        match self.last_kind() {
            Kind::Reserved => before = true,
            Kind::EndExpr => before = !(&*last == "]" && matches!(text, "--" | "++")),
            Kind::Operator => {
                let signs = ["--", "-", "++", "+"];
                before = signs.contains(&text) && signs.contains(&&*last);
                if matches!(text, "-" | "+") && matches!(&*last, "--" | "++") {
                    after = true;
                }
            }
            _ => {}
        }
        let mode = self.mode();
        if ((mode == Mode::BlockStatement && !self.flags().inline_frame) || mode == Mode::Statement)
            && matches!(&*self.last_text(), "{" | ";")
        {
            self.print_newline(false, false)?;
        }
        Ok((before, after))
    }
}
