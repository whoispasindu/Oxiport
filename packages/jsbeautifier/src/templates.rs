//! `core/templatablepattern.py`: reading that steps over the tags of templating languages.

use crate::chars::is_space;
use crate::scanner::Scanner;

/// The templating languages that are on. Smarty crashes in the original, so it never comes here.
#[derive(Debug, Clone, Copy, Default)]
pub struct Templates {
    pub django: bool,
    pub erb: bool,
    pub handlebars: bool,
    pub php: bool,
}

/// Where a text ends: the `until` patterns of strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    Single,
    Double,
    Template,
    Expression,
}

impl Until {
    fn matches(self, letter: char) -> bool {
        let newline = crate::chars::is_newline(letter);
        match self {
            Self::Single => matches!(letter, '\'' | '\\') || newline,
            Self::Double => matches!(letter, '"' | '\\') || newline,
            Self::Template => matches!(letter, '`' | '\\' | '$'),
            Self::Expression => matches!(letter, '`' | '}' | '\\'),
        }
    }
}

fn opens_php(input: &Scanner, at: usize) -> bool {
    input.starts_at(at, "<?")
        && (matches!(input.get(at + 2), Some('=' | ' ')) || input.starts_at(at + 2, "php"))
}

fn opens_erb(input: &Scanner, at: usize) -> bool {
    input.starts_at(at, "<%") && input.get(at + 2).is_some_and(|letter| letter != '%')
}

impl Templates {
    fn opens(self, input: &Scanner, at: usize, letter: char) -> bool {
        match letter {
            '<' => (self.php && opens_php(input, at)) || (self.erb && opens_erb(input, at)),
            '{' => match input.get(at + 1) {
                Some('{') => self.handlebars || self.django,
                Some('%' | '#') => self.django,
                _ => false,
            },
            _ => false,
        }
    }

    /// `readUntil` with the pattern of all starts of tags and the end of the string.
    fn read_text(self, input: &mut Scanner, until: Until) -> String {
        let end = input.find(input.pos, |at, letter| {
            until.matches(letter) || self.opens(input, at, letter)
        });
        input.take_to(end)
    }

    fn read_tag(input: &mut Scanner, start: &str, end: &str) -> Option<String> {
        if !input.starts(start) {
            return None;
        }
        let mut found = input.take_to(input.pos + start.chars().count());
        found += &input.read_until(end, true);
        Some(found)
    }

    /// The tag at the position, if there is one.
    fn read_template(self, input: &mut Scanner) -> Option<String> {
        match input.peek(0)? {
            '<' if self.php && opens_php(input, input.pos) => {
                let long = if input.starts("<?php") { 5 } else { 3 };
                let mut found = input.take_to(input.pos + long);
                found += &input.read_until("?>", true);
                Some(found)
            }
            '<' if self.erb && opens_erb(input, input.pos) => {
                let mut found = input.take_to(input.pos + 3);
                found += &input.read_erb_end();
                Some(found)
            }
            '{' => self.read_braces(input),
            _ => None,
        }
    }

    fn read_braces(self, input: &mut Scanner) -> Option<String> {
        let handlebars = [("{{!--", "--}}"), ("{{{", "}}}"), ("{{", "}}")];
        let django = [("{{", "}}"), ("{#", "#}"), ("{%", "%}")];
        let first = handlebars.iter().filter(|_| self.handlebars);
        first
            .chain(django.iter().filter(|_| self.django))
            .find_map(|(start, end)| Self::read_tag(input, start, end))
    }

    /// `read` of a string pattern.
    pub fn read_string(self, input: &mut Scanner, until: Until) -> String {
        let mut result = self.read_text(input, until);
        while let Some(tag) = self.read_template(input) {
            result += &tag;
            result += &self.read_text(input, until);
        }
        result
    }

    /// `read` of the identifier pattern.
    pub fn read_identifier(self, input: &mut Scanner) -> String {
        let mut result = crate::literals::identifier_end(input, input.pos)
            .map_or_else(String::new, |end| input.take_to(end));
        while let Some(tag) = self.read_template(input) {
            result += &tag;
            let end = crate::literals::identifier_part_end(input, input.pos);
            result += &input.take_to(end);
        }
        result
    }
}

/// `str.strip` of Python.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}
