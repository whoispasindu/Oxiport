//! `handle_word`.

use super::{Beautifier, DECLARATIONS, RESTRICTED, SPECIAL_WORDS};
use crate::flags::Mode;
use crate::settings::Braces;
use crate::stop::Step;
use crate::token::Kind;
use crate::words::is_line_starter;

#[derive(PartialEq)]
enum Prefix {
    Nothing,
    Space,
    Newline,
}

impl Beautifier<'_> {
    /// Reserved words that are ordinary words where they stand.
    fn demote(&mut self, current: usize) -> Step {
        if self.kind(current) != Kind::Reserved {
            return Ok(());
        }
        let text = self.text(current);
        let in_object = self.mode() == Mode::ObjectLiteral;
        let is_word = (matches!(&*text, "set" | "get") && !in_object)
            || (&*text == "import" && matches!(&*self.text(self.peeked(0)?), "(" | "."))
            || (matches!(&*text, "as" | "from") && !self.flags().import_block)
            || (in_object && &*self.text(self.peeked(0)?) == ":");
        if is_word && let Some(token) = self.tokens.all.get_mut(current) {
            token.kind = Kind::Word;
        }
        Ok(())
    }

    fn before_word(&mut self, current: usize) -> Step {
        if self.start_of_statement(current)? {
            if self.last_reserved_in(DECLARATIONS) && self.kind(current) == Kind::Word {
                self.flags_mut().declaration_statement = true;
            }
            return Ok(());
        }
        let breaks = self.newlines(current) > 0
            && !self.is_expression(self.mode())
            && (self.last_kind() != Kind::Operator || matches!(&*self.last_text(), "--" | "++"))
            && self.last_kind() != Kind::Equals
            && (self.settings.preserve_newlines
                || !self.last_reserved_in(&["var", "let", "const", "set", "get"]));
        self.handle_whitespace_and_comments(current, false)?;
        if breaks {
            self.print_newline(false, false)?;
        }
        Ok(())
    }

    pub(super) fn handle_word(&mut self, current: usize) -> Step {
        self.demote(current)?;
        self.before_word(current)?;
        let id = Some(current);
        if self.flags().do_block && !self.flags().do_while {
            if self.reserved(id, "while") {
                self.space();
                self.print_token(current)?;
                self.space();
                self.flags_mut().do_while = true;
                return Ok(());
            }
            self.print_newline(false, false)?;
            self.flags_mut().do_block = false;
        }
        if self.flags().if_block {
            if !self.flags().else_block && self.reserved(id, "else") {
                self.flags_mut().else_block = true;
            } else {
                self.close_statements()?;
                self.flags_mut().if_block = false;
            }
        }
        if self.flags().in_case_statement && self.reserved_in(id, &["case", "default"]) {
            return self.case_word(current);
        }
        self.wrap_before_word(current)?;
        if self.reserved(id, "function") {
            return self.function_word(current);
        }
        self.plain_word(current)
    }

    fn case_word(&mut self, current: usize) -> Step {
        self.print_newline(false, false)?;
        if !self.flags().case_block && (self.flags().case_body || self.settings.jslint_happy) {
            self.deindent();
        }
        self.flags_mut().case_body = false;
        self.print_token(current)?;
        self.flags_mut().in_case = true;
        Ok(())
    }

    fn wrap_before_word(&mut self, current: usize) -> Step {
        if !matches!(
            self.last_kind(),
            Kind::Comma | Kind::StartExpr | Kind::Equals | Kind::Operator
        ) || self.start_of_object_property()?
        {
            return Ok(());
        }
        let is_signed_value = matches!(&*self.last_text(), "+" | "-")
            && &*self.last_last_text == ":"
            && self.parent_flags()?.mode == Mode::ObjectLiteral;
        if !is_signed_value {
            self.allow_wrap_or_preserved_newline(current, false)?;
        }
        Ok(())
    }

    fn function_word(&mut self, current: usize) -> Step {
        let text = self.last_text();
        let starts_line = self.output.just_added_newline()
            && !(matches!(&*text, "(" | "[" | "{" | ":" | "=" | ",")
                || self.last_kind() == Kind::Operator);
        if (matches!(&*text, "}" | ";") || starts_line)
            && !self.output.just_added_blankline()
            && self.token(current)?.comments_before.is_empty()
        {
            self.print_newline(false, false)?;
            self.print_newline(true, false)?;
        }
        self.before_function()?;
        self.print_token(current)?;
        self.flags_mut().last_word = self.text(current);
        Ok(())
    }

    fn before_function(&mut self) -> Step {
        if matches!(self.last_kind(), Kind::Reserved | Kind::Word) {
            if self.last_reserved_in(&["get", "set", "new", "export"])
                || self.last_reserved_in(RESTRICTED)
                || (self.last_reserved_in(&["default"]) && &*self.last_last_text == "export")
                || &*self.last_text() == "declare"
            {
                self.space();
            } else {
                self.print_newline(false, false)?;
            }
        } else if self.last_kind() == Kind::Operator || &*self.last_text() == "=" {
            self.space();
        } else if !(!self.flags().multiline_frame
            && (self.is_expression(self.mode()) || self.is_array(self.mode())))
        {
            self.print_newline(false, false)?;
        }
        Ok(())
    }

    fn prefix(&mut self, current: usize) -> Prefix {
        let kind = self.last_kind();
        let inline = self.flags().inline_frame;
        let is_generator = &*self.last_text() == "*"
            && (matches!(&*self.last_last_text, "function" | "yield")
                || (self.mode() == Mode::ObjectLiteral
                    && matches!(&*self.last_last_text, "{" | ",")));
        match kind {
            Kind::EndBlock => self.prefix_after_block(current),
            Kind::Semicolon if self.mode() == Mode::BlockStatement => Prefix::Newline,
            Kind::Semicolon if self.is_expression(self.mode()) => Prefix::Space,
            Kind::Str => Prefix::Newline,
            Kind::Reserved | Kind::Word => Prefix::Space,
            _ if is_generator => Prefix::Space,
            Kind::StartBlock if inline => Prefix::Space,
            Kind::StartBlock => Prefix::Newline,
            Kind::EndExpr => {
                self.space();
                Prefix::Newline
            }
            _ => Prefix::Nothing,
        }
    }

    fn prefix_after_block(&mut self, current: usize) -> Prefix {
        if self.previous_flags().inline_frame {
            return Prefix::Space;
        }
        if !self.reserved_in(Some(current), &["else", "catch", "finally", "from"]) {
            return Prefix::Newline;
        }
        match self.settings.braces() {
            Braces::Expand | Braces::EndExpand => Prefix::Newline,
            Braces::None if self.newlines(current) > 0 => Prefix::Newline,
            Braces::None | Braces::Collapse => {
                self.space();
                Prefix::Space
            }
        }
    }

    /// Whether the word is a reserved one which starts a line.
    fn is_starter(&self, current: usize) -> bool {
        self.kind(current) == Kind::Reserved && is_line_starter(&self.text(current))
    }

    fn plain_word(&mut self, current: usize) -> Step {
        let mut prefix = self.prefix(current);
        if self.is_starter(current) && &*self.last_text() != ")" {
            let text = self.last_text();
            prefix = if self.flags().inline_frame || matches!(&*text, "else " | "export") {
                Prefix::Space
            } else {
                Prefix::Newline
            };
        }
        if self.reserved_in(Some(current), &["else", "catch", "finally"]) {
            self.before_else(current)?;
        } else if prefix == Prefix::Newline {
            self.newline_before_word(current)?;
        } else if self.flags().multiline_frame
            && self.is_array(self.mode())
            && &*self.last_text() == ","
            && &*self.last_last_text == "}"
        {
            self.print_newline(false, false)?;
        } else if prefix == Prefix::Space {
            self.space();
        }
        self.finish_word(current)
    }

    fn before_else(&mut self, current: usize) -> Step {
        let after_block = self.last_kind() == Kind::EndBlock
            && self.previous_flags().mode == Mode::BlockStatement;
        let breaks = !after_block
            || match self.settings.braces() {
                Braces::Expand | Braces::EndExpand => true,
                Braces::None => self.newlines(current) > 0,
                Braces::Collapse => false,
            };
        if breaks && !self.flags().inline_frame {
            return self.print_newline(false, false);
        }
        self.output.trim(true);
        if self.output.last_item() != Some("}") {
            self.print_newline(false, false)?;
        }
        self.space();
        Ok(())
    }

    fn newline_before_word(&mut self, current: usize) -> Step {
        let id = Some(current);
        let text = self.last_text();
        let is_declaration = self.reserved_in(id, DECLARATIONS);
        if self.last_reserved_in(SPECIAL_WORDS) || (&*text == "declare" && is_declaration) {
            self.space();
        } else if self.last_kind() != Kind::EndExpr {
            if (self.last_kind() != Kind::StartExpr || !is_declaration) && &*text != ":" {
                if self.reserved(id, "if") && &*text == "else" {
                    self.space();
                } else {
                    self.print_newline(false, false)?;
                }
            }
        } else if self.is_starter(current) && &*text != ")" {
            self.print_newline(false, false)?;
        }
        Ok(())
    }

    fn finish_word(&mut self, current: usize) -> Step {
        if self
            .previous_of(current)
            .is_some_and(|id| matches!(self.kind(id), Kind::Word | Kind::Reserved))
        {
            self.space();
        }
        self.print_token(current)?;
        let text = self.text(current);
        self.flags_mut().last_word = text.clone();
        if self.kind(current) == Kind::Reserved {
            let flags = self.flags_mut();
            match &*text {
                "do" => flags.do_block = true,
                "if" => flags.if_block = true,
                "import" => flags.import_block = true,
                "from" if flags.import_block => flags.import_block = false,
                _ => {}
            }
        }
        Ok(())
    }
}
