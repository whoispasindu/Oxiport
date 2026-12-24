//! `handle_start_block` and `handle_end_block`.

use super::{Beautifier, SPECIAL_WORDS};
use crate::flags::Mode;
use crate::settings::Braces;
use crate::stop::Step;
use crate::token::Kind;

impl Beautifier<'_> {
    fn block_mode(&self) -> Step<Mode> {
        let kind = self.last_kind();
        if &*self.flags().last_word == "switch" && kind == Kind::EndExpr {
            return Ok(Mode::BlockStatement);
        }
        if self.flags().case_body {
            return Ok(Mode::BlockStatement);
        }
        if let Some(second) = self.peek(1) {
            let next = self.peeked(0)?;
            let text = self.text(second);
            let is_key = matches!(&*text, ":" | ",");
            if (is_key && matches!(self.kind(next), Kind::Str | Kind::Word | Kind::Reserved))
                || (matches!(&*self.text(next), "get" | "set" | "...")
                    && matches!(self.kind(second), Kind::Word | Kind::Reserved))
            {
                let is_type = matches!(&*self.last_last_text, "class" | "interface");
                return Ok(if is_type && !is_key {
                    Mode::BlockStatement
                } else {
                    Mode::ObjectLiteral
                });
            }
        }
        if kind == Kind::Operator && &*self.last_text() == "=>" {
            return Ok(Mode::BlockStatement);
        }
        let is_value = matches!(
            kind,
            Kind::Equals | Kind::StartExpr | Kind::Comma | Kind::Operator
        ) || self.last_reserved_in(&["return", "throw", "import", "default"]);
        Ok(if is_value {
            Mode::ObjectLiteral
        } else {
            Mode::BlockStatement
        })
    }

    /// Looks for a line break inside the block that opens here.
    fn is_inline(&mut self, current: usize) -> Step<bool> {
        let mut inline = true;
        let mut index = 0;
        loop {
            let check = self.peeked(index)?;
            let token = self.token(check)?;
            inline = inline && token.newlines == 0;
            let closes = token.kind == Kind::EndBlock && token.opened == Some(current);
            if token.kind == Kind::Eof || closes {
                return Ok(inline);
            }
            index += 1;
            self.ticks.add(1)?;
        }
    }

    pub(super) fn handle_start_block(&mut self, current: usize) -> Step {
        self.handle_whitespace_and_comments(current, false)?;
        let next = self.peek(0);
        let in_switch = &*self.flags().last_word == "switch" && self.last_kind() == Kind::EndExpr;
        let mode = self.block_mode()?;
        self.set_mode(mode);
        if in_switch {
            self.flags_mut().in_case_statement = true;
        }
        if self.reserved_in(self.previous_of(self.last()), &["class", "extends"]) {
            self.flags_mut().class_start_block = true;
        }
        let empty_braces = match next {
            Some(next) => {
                let token = self.token(next)?;
                token.comments_before.is_empty() && &*token.text == "}"
            }
            None => false,
        };
        let empty_function = empty_braces
            && &*self.flags().last_word == "function"
            && self.last_kind() == Kind::EndExpr;
        if self.settings.brace_preserve_inline {
            let inline = self.is_inline(current)?;
            self.flags_mut().inline_frame = inline;
        }
        let expand = match self.settings.braces() {
            Braces::Expand => true,
            Braces::None => self.newlines(current) > 0,
            Braces::Collapse | Braces::EndExpand => false,
        };
        if expand && !self.flags().inline_frame {
            self.before_expanded_brace(empty_function)?;
        } else {
            self.before_collapsed_brace(current)?;
        }
        self.print_token(current)?;
        self.indent();
        if !empty_braces && !(self.settings.brace_preserve_inline && self.flags().inline_frame) {
            self.print_newline(false, false)?;
        }
        Ok(())
    }

    fn before_expanded_brace(&mut self, empty_function: bool) -> Step {
        if self.last_kind() != Kind::Operator
            && (empty_function
                || self.last_kind() == Kind::Equals
                || (self.last_reserved_in(SPECIAL_WORDS) && &*self.last_text() != "else"))
        {
            self.space();
        } else {
            self.print_newline(false, true)?;
        }
        Ok(())
    }

    fn before_collapsed_brace(&mut self, current: usize) -> Step {
        let kind = self.last_kind();
        if self.is_array(self.previous_flags().mode)
            && matches!(kind, Kind::StartExpr | Kind::Comma)
        {
            if self.flags().inline_frame {
                self.allow_wrap_or_preserved_newline(current, false)?;
                self.flags_mut().inline_frame = true;
                let multiline = self.flags().multiline_frame;
                let previous = self.frames.previous;
                self.frames.get_mut(previous).multiline_frame |= multiline;
                self.flags_mut().multiline_frame = false;
            } else if self.last_kind() == Kind::Comma {
                self.space();
            }
        } else if !matches!(kind, Kind::Operator | Kind::StartExpr) {
            if matches!(kind, Kind::StartBlock | Kind::Semicolon) && !self.flags().inline_frame {
                self.print_newline(false, false)?;
            } else {
                self.space();
            }
        }
        Ok(())
    }

    pub(super) fn handle_end_block(&mut self, current: usize) -> Step {
        self.handle_whitespace_and_comments(current, false)?;
        self.close_statements()?;
        let empty_braces = self.last_kind() == Kind::StartBlock;
        if self.flags().inline_frame && !empty_braces {
            self.space();
        } else if self.settings.braces() == Braces::Expand {
            if !empty_braces {
                self.print_newline(false, false)?;
            }
        } else if !empty_braces {
            if self.is_array(self.mode()) && self.keep_array_indentation {
                self.keep_array_indentation = false;
                self.print_newline(false, false)?;
                self.keep_array_indentation = true;
            } else {
                self.print_newline(false, false)?;
            }
        }
        self.restore_mode()?;
        self.print_token(current)
    }
}
