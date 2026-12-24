//! `handle_block_comment` and `handle_comment`.

use std::rc::Rc;

use super::Beautifier;
use crate::chars::is_space;
use crate::stop::Step;

impl Beautifier<'_> {
    pub(super) fn handle_block_comment(&mut self, current: usize, preserve: bool) -> Step {
        let token = self.token(current)?;
        let directives = token.directives.clone();
        let text = token.text.clone();
        let indent = token.whitespace_before.clone();
        let has_newlines = token.newlines > 0;
        let asks = directives
            .as_ref()
            .and_then(|found| found.preserve.as_deref());
        if self.output.raw {
            self.print_token(current)?;
            if asks == Some("end") {
                self.output.raw = false;
            }
            return Ok(());
        }
        if directives.is_some() {
            self.print_newline(false, preserve)?;
            self.print_token(current)?;
            if asks == Some("start") {
                self.output.raw = true;
            }
            return self.print_newline(false, true);
        }
        if !text.contains(crate::chars::is_newline) && !has_newlines {
            self.space();
            self.print_token(current)?;
            self.space();
            return Ok(());
        }
        let mut lines = text.split('\n');
        self.print_newline(false, preserve)?;
        let first: Rc<str> = lines.next().unwrap_or_default().into();
        self.print_as(current, first)?;
        self.print_newline(false, preserve)?;
        let rest: Vec<&str> = lines.collect();
        if !rest.is_empty() {
            self.comment_lines(current, &rest, &indent, preserve)?;
        }
        Ok(())
    }

    fn comment_lines(
        &mut self,
        current: usize,
        lines: &[&str],
        indent: &str,
        preserve: bool,
    ) -> Step {
        let javadoc = !lines.iter().any(|line| {
            let stripped = line.trim_start_matches(is_space);
            !line.is_empty() && !stripped.starts_with('*')
        });
        let starless = lines
            .iter()
            .all(|line| line.starts_with(indent) || line.trim_matches(is_space).is_empty());
        let length = indent.chars().count();
        if javadoc {
            self.flags_mut().alignment = 1;
        }
        for line in lines {
            if javadoc {
                self.print_as(current, line.trim_start_matches(is_space).into())?;
            } else if starless && line.chars().nth(length).is_some() {
                let rest: String = line.chars().skip(length).collect();
                self.print_as(current, rest.into())?;
            } else {
                self.output.clear_indent();
                self.output.add_token((*line).into())?;
            }
            self.print_newline(false, preserve)?;
            self.ticks.add(line.len())?;
        }
        self.flags_mut().alignment = 0;
        Ok(())
    }

    pub(super) fn handle_comment(&mut self, current: usize, preserve: bool) -> Step {
        if self.newlines(current) > 0 {
            self.print_newline(false, preserve)?;
        } else {
            self.output.trim(true);
        }
        self.space();
        self.print_token(current)?;
        self.print_newline(false, preserve)
    }
}
