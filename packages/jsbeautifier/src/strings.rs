//! `_read_string` and `parse_string` of the tokenizer.

use crate::chars::{is_newline, unify_breaks};
use crate::stop::Step;
use crate::templates::Until;
use crate::token::{Kind, Token};
use crate::tokenizer::Tokenizer;

impl Tokenizer<'_> {
    pub fn read_string(&mut self, quote: char) -> Step<Token> {
        self.input.pos += 1;
        self.has_char_escapes = false;
        let mut found = String::from(quote);
        let (until, newlines, substitution) = match quote {
            '`' => (Until::Template, true, Some("${")),
            '"' => (Until::Double, false, None),
            _ => (Until::Single, false, None),
        };
        self.parse_string(&mut found, until, newlines, substitution)?;
        if self.has_char_escapes && self.settings.unescape_strings {
            found = crate::unescape::unescape(&found)?;
        }
        if self.input.peek(0) == Some(quote) {
            found.push(quote);
            self.input.pos += 1;
        }
        Ok(self.token(Kind::Str, &unify_breaks(found)))
    }

    fn parse_string(
        &mut self,
        found: &mut String,
        until: Until,
        allows_newlines: bool,
        substitution: Option<&str>,
    ) -> Step {
        let delimiter = match until {
            Until::Single => '\'',
            Until::Double => '"',
            Until::Template => '`',
            Until::Expression => '}',
        };
        *found += &self.templates.read_string(&mut self.input, until);
        while let Some(letter) = self.input.peek(0) {
            if letter == delimiter || (!allows_newlines && is_newline(letter)) {
                break;
            }
            self.input.pos += 1;
            found.push(letter);
            if letter == '\\' && self.input.has_next() {
                self.read_escaped(found);
            } else if let Some(substitution) = substitution {
                self.read_substitution(found, letter, until, allows_newlines, substitution)?;
            }
            *found += &self.templates.read_string(&mut self.input, until);
        }
        Ok(())
    }

    fn read_escaped(&mut self, found: &mut String) {
        let current = self.input.peek(0);
        if matches!(current, Some('x' | 'u')) {
            self.has_char_escapes = true;
        } else if current == Some('\r') && self.input.peek(1) == Some('\n') {
            self.input.pos += 1;
        }
        found.extend(self.input.next());
    }

    /// Goes into `${ }` of a template, or back into a template inside it.
    fn read_substitution(
        &mut self,
        found: &mut String,
        letter: char,
        until: Until,
        allows_newlines: bool,
        substitution: &str,
    ) -> Step {
        let opens = if substitution == "${" {
            let braces = letter == '$' && self.input.peek(0) == Some('{');
            if braces {
                found.extend(self.input.next());
            }
            braces
        } else {
            letter == '`'
        };
        if !opens {
            return Ok(());
        }
        self.go_deeper()?;
        if until == Until::Template {
            self.parse_string(found, Until::Expression, allows_newlines, Some("`"))?;
        } else {
            self.parse_string(found, Until::Template, allows_newlines, Some("${"))?;
        }
        self.nesting -= 1;
        found.extend(self.input.next());
        Ok(())
    }
}
