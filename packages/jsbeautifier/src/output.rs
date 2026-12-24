//! `core/output.py`: the lines of the result.

use std::rc::Rc;

use crate::settings::Settings;
use crate::stop::{Step, decline};

/// The largest result that is built here.
const MOST_BYTES: usize = 1 << 28;

#[derive(Debug, Clone)]
struct Item {
    text: Rc<str>,
    length: i64,
}

#[derive(Debug, Default)]
struct Line {
    items: Vec<Item>,
    characters: i64,
    indent: i64,
    alignment: i64,
    wrap_point: usize,
    wrap_characters: i64,
    wrap_indent: i64,
    wrap_alignment: i64,
}

#[derive(Debug)]
pub struct Output {
    base: String,
    base_length: i64,
    indent_unit: String,
    indent_size: i64,
    wrap_length: i64,
    indent_empty_lines: bool,
    end_with_newline: bool,
    lines: Vec<Line>,
    next_indent: i64,
    next_alignment: i64,
    next_characters: i64,
    pub raw: bool,
    pub space_before_token: bool,
    pub non_breaking_space: bool,
    pub previous_token_wrapped: bool,
}

impl Output {
    pub fn new(settings: &Settings, base: &str) -> Self {
        let indent_unit = if settings.indent_with_tabs {
            settings.indent_char.clone()
        } else {
            let size = usize::try_from(settings.indent_size).unwrap_or_default();
            settings.indent_char.repeat(size)
        };
        let base = match usize::try_from(settings.indent_level) {
            Ok(level) if level > 0 => indent_unit.repeat(level),
            _ => base.to_owned(),
        };
        let mut output = Self {
            base_length: base.chars().count() as i64,
            base,
            indent_unit,
            indent_size: settings.indent_size,
            wrap_length: settings.wrap_line_length,
            indent_empty_lines: settings.indent_empty_lines,
            end_with_newline: settings.end_with_newline,
            lines: Vec::new(),
            next_indent: -1,
            next_alignment: 0,
            next_characters: 0,
            raw: false,
            space_before_token: false,
            non_breaking_space: false,
            previous_token_wrapped: false,
        };
        output.add_line();
        output
    }

    fn size(&self, indent: i64, alignment: i64) -> i64 {
        let base = if indent < 0 { 0 } else { self.base_length };
        base + indent * self.indent_size + alignment
    }

    fn add_line(&mut self) {
        let line = Line {
            characters: self.size(self.next_indent, self.next_alignment),
            indent: self.next_indent,
            alignment: self.next_alignment,
            wrap_indent: -1,
            ..Line::default()
        };
        self.lines.push(line);
    }

    pub fn line_number(&self) -> usize {
        self.lines.len()
    }

    pub fn just_added_newline(&self) -> bool {
        self.lines.last().is_none_or(|line| line.items.is_empty())
    }

    fn is_empty(&self) -> bool {
        self.lines.len() == 1 && self.just_added_newline()
    }

    fn previous_line(&mut self) -> Option<&mut Line> {
        let index = self.lines.len().checked_sub(2)?;
        self.lines.get_mut(index)
    }

    pub fn just_added_blankline(&mut self) -> bool {
        let is_blank = self.just_added_newline();
        self.is_empty() || (is_blank && self.previous_line().is_none_or(|l| l.items.is_empty()))
    }

    pub fn add_new_line(&mut self, force: bool) -> bool {
        if self.is_empty() || (!force && self.just_added_newline()) {
            return false;
        }
        if !self.raw {
            self.add_line();
        }
        true
    }

    fn set_line_indent(&mut self, indent: i64, alignment: i64) {
        let characters = self.size(indent, alignment);
        if let Some(line) = self.lines.last_mut().filter(|line| line.items.is_empty()) {
            line.indent = indent;
            line.alignment = alignment;
            line.characters = characters;
        }
    }

    /// Indents the current line with nothing, for raw text.
    pub fn clear_indent(&mut self) {
        self.set_line_indent(-1, 0);
    }

    pub fn set_indent(&mut self, indent: i64, alignment: i64) -> bool {
        self.next_indent = indent;
        self.next_alignment = alignment;
        self.next_characters = self.size(indent, alignment);
        if self.lines.len() > 1 {
            self.set_line_indent(indent, alignment);
            return true;
        }
        self.set_line_indent(0, 0);
        false
    }

    pub fn set_wrap_point(&mut self) {
        if self.wrap_length == 0 {
            return;
        }
        let (indent, alignment) = (self.next_indent, self.next_alignment);
        if let Some(line) = self.lines.last_mut() {
            line.wrap_point = line.items.len();
            line.wrap_characters = line.characters;
            line.wrap_indent = indent;
            line.wrap_alignment = alignment;
        }
    }

    /// Puts text on the current line without a space or wrapping.
    pub fn push(&mut self, text: Rc<str>) {
        let length = text.chars().count() as i64;
        let after_newline = text
            .rfind('\n')
            .map(|at| text.get(at..).map_or(0, |rest| rest.chars().count() as i64));
        if let Some(line) = self.lines.last_mut() {
            line.characters = after_newline.unwrap_or(line.characters + length);
            line.items.push(Item { text, length });
        }
    }

    fn pop_item(line: &mut Line) -> Option<Item> {
        let item = line.items.pop()?;
        line.characters -= item.length;
        Some(item)
    }

    pub fn pop(&mut self) -> Option<Rc<str>> {
        let line = self.lines.last_mut()?;
        Self::pop_item(line).map(|item| item.text)
    }

    pub fn last_item(&self) -> Option<&str> {
        let line = self.lines.last()?;
        line.items.last().map(|item| &*item.text)
    }

    pub fn previous_ends_with_comma(&mut self) -> Step<bool> {
        let Some(line) = self.previous_line() else {
            return decline();
        };
        Ok(line.items.last().is_some_and(|item| &*item.text == ","))
    }

    /// Takes the comma off the previous line, and goes back to that line when nothing else is on it.
    pub fn pull_back_comma(&mut self) {
        let Some(line) = self.previous_line() else {
            return;
        };
        let Some(comma) = Self::pop_item(line) else {
            return;
        };
        if line.items.is_empty() {
            line.characters += comma.length;
            line.items.push(comma);
            self.trim(true);
            self.pop();
            self.trim(false);
        }
    }

    fn should_wrap(&self, line: &Line) -> bool {
        line.wrap_point > 0
            && line.characters > self.wrap_length
            && line.wrap_characters > self.next_characters
    }

    fn allow_wrap(&mut self) -> Step<bool> {
        let Some(line) = self.lines.last() else {
            return decline();
        };
        if !self.should_wrap(line) {
            return Ok(false);
        }
        let (indent, alignment) = (line.wrap_indent, line.wrap_alignment);
        if self.raw || !self.add_new_line(false) {
            return decline();
        }
        self.set_line_indent(indent, alignment);
        let Some(index) = self.lines.len().checked_sub(2) else {
            return decline();
        };
        let Some((before, after)) = self.lines.split_at_mut_checked(index + 1) else {
            return decline();
        };
        let (Some(line), Some(next)) = (before.last_mut(), after.first_mut()) else {
            return decline();
        };
        next.items = line.items.split_off(line.wrap_point.min(line.items.len()));
        next.characters += line.characters - line.wrap_characters;
        line.characters = line.wrap_characters;
        match next.items.first() {
            Some(first) if &*first.text == " " => {
                next.items.remove(0);
                next.characters -= 1;
            }
            Some(_) => {}
            None => return decline(),
        }
        Ok(true)
    }

    pub fn add_token(&mut self, text: Rc<str>) -> Step {
        if self.space_before_token && !self.just_added_newline() {
            if !self.non_breaking_space {
                self.set_wrap_point();
            }
            self.push(" ".into());
        }
        self.space_before_token = false;
        self.push(text);
        self.non_breaking_space = false;
        self.previous_token_wrapped = self.allow_wrap()?;
        Ok(())
    }

    pub fn add_raw_token(&mut self, newlines: usize, whitespace: Rc<str>, text: Rc<str>) {
        for _ in 0..newlines {
            self.add_line();
        }
        self.clear_indent();
        self.push(whitespace);
        self.push(text);
        self.space_before_token = false;
        self.non_breaking_space = false;
        self.previous_token_wrapped = false;
    }

    pub fn remove_indent(&mut self, from: usize) {
        let size = self.indent_size;
        for line in self.lines.iter_mut().skip(from) {
            if line.indent > 0 {
                line.indent -= 1;
                line.characters -= size;
            }
        }
        if let Some(line) = self.lines.last_mut().filter(|line| line.wrap_indent > 0) {
            line.wrap_indent -= 1;
        }
    }

    fn trim_line(&mut self) {
        let Some(line) = self.lines.last_mut() else {
            return;
        };
        while line.items.last().is_some_and(|item| &*item.text == " ") {
            line.items.pop();
            line.characters -= 1;
        }
    }

    pub fn trim(&mut self, eat_newlines: bool) {
        self.trim_line();
        while eat_newlines && self.lines.len() > 1 && self.just_added_newline() {
            self.lines.pop();
            self.trim_line();
        }
    }

    /// Writes the indentation, as `get_indent_string` gives it. `repeated` keeps the longest run of units so far.
    fn write_indent(
        &self,
        out: &mut String,
        repeated: &mut String,
        level: i64,
        alignment: i64,
    ) -> Step {
        if level >= 0 {
            out.push_str(&self.base);
        }
        let column = alignment + level.max(0) * self.indent_size;
        let Ok(mut column) = usize::try_from(column) else {
            return decline();
        };
        let size = usize::try_from(self.indent_size).unwrap_or_default();
        if size > 0 && column >= size {
            let units = column / size;
            if units.saturating_mul(self.indent_unit.len()) > MOST_BYTES {
                return decline();
            }
            let length = units * self.indent_unit.len();
            while repeated.len() < length {
                repeated.push_str(&self.indent_unit);
            }
            out.push_str(repeated.get(..length).unwrap_or_default());
            column -= units * size;
        }
        out.extend(std::iter::repeat_n(' ', column));
        Ok(())
    }

    pub fn code(mut self, eol: &str) -> Step<String> {
        self.trim(true);
        if let Some(last) = self.pop().filter(|last| !last.is_empty()) {
            let trimmed = last.trim_end_matches('\n');
            let text = if trimmed.len() == last.len() {
                last.clone()
            } else {
                trimmed.into()
            };
            self.push(text);
        }
        if self.end_with_newline {
            self.add_line();
        }
        let mut code = String::new();
        let mut repeated = String::new();
        for (number, line) in self.lines.iter().enumerate() {
            if number > 0 {
                code.push('\n');
            }
            if !line.items.is_empty() {
                self.write_indent(&mut code, &mut repeated, line.indent, line.alignment)?;
                code.extend(line.items.iter().map(|item| &*item.text));
            } else if self.indent_empty_lines {
                self.write_indent(&mut code, &mut repeated, line.indent, 0)?;
            }
            if code.len() > MOST_BYTES {
                return decline();
            }
        }
        if eol == "\n" {
            return Ok(code);
        }
        if code.matches('\n').count().saturating_mul(eol.len()) > MOST_BYTES {
            return decline();
        }
        Ok(code.replace('\n', eol))
    }
}
