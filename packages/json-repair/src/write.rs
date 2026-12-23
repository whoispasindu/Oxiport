//! JSON text, as Python's `json.dumps` writes it.

use crate::float;
use crate::text::Text;
use crate::value::Value;

/// How to write.
#[derive(Clone, Debug, Default)]
pub struct Style {
    /// Write everything but ASCII as escapes.
    pub ascii: bool,
    /// Write every value on a line of its own, with this in front of it for each level.
    pub indent: Option<String>,
}

struct Writer<'a> {
    text: Text,
    style: &'a Style,
}

/// Writes a value as JSON.
pub fn dump(value: &Value, style: &Style) -> Text {
    let mut writer = Writer {
        text: Text::default(),
        style,
    };
    writer.write(value, 0);
    writer.text
}

impl Writer<'_> {
    fn write(&mut self, value: &Value, level: usize) {
        match value {
            Value::Null => self.text.push_str("null"),
            Value::Bool(true) => self.text.push_str("true"),
            Value::Bool(false) => self.text.push_str("false"),
            Value::Int(number) => self.text.push_str(&number.to_string()),
            Value::Long(digits) => self.text.push_str(digits),
            Value::Float(number) => self.text.push_str(&float::describe(*number)),
            Value::Text(text) => self.write_text(text),
            Value::List(items) => {
                self.write_all(('[', ']'), items, level, |writer, item| {
                    writer.write(item, level + 1);
                });
            }
            Value::Dict(dict) => {
                self.write_all(('{', '}'), dict.entries(), level, |writer, (key, item)| {
                    writer.write_text(key);
                    writer.text.push_str(": ");
                    writer.write(item, level + 1);
                });
            }
        }
    }

    fn write_all<T>(
        &mut self,
        brackets: (char, char),
        items: &[T],
        level: usize,
        write: impl Fn(&mut Self, &T),
    ) {
        self.text.push(u32::from(brackets.0));
        for (place, item) in items.iter().enumerate() {
            if place > 0 {
                let has_lines = self.style.indent.is_some();
                self.text.push_str(if has_lines { "," } else { ", " });
            }
            self.start_line(level + 1);
            write(self, item);
        }
        if !items.is_empty() {
            self.start_line(level);
        }
        self.text.push(u32::from(brackets.1));
    }

    fn start_line(&mut self, level: usize) {
        if let Some(indent) = &self.style.indent {
            self.text.push_str("\n");
            for _ in 0..level {
                self.text.push_str(indent);
            }
        }
    }

    fn write_text(&mut self, text: &Text) {
        self.text.push_str("\"");
        if self.text.push_plain(text) {
            self.text.push_str("\"");
            return;
        }
        for part in text.parts() {
            let is_plain = |letter: char| {
                !matches!(letter, '"' | '\\' | '\0'..='\x1f')
                    && (!self.style.ascii || matches!(letter, ' '..='~'))
            };
            match part {
                Ok(letter) if is_plain(letter) => self.text.push(u32::from(letter)),
                Ok(letter) => self.escape(letter),
                Err(half) if self.style.ascii => self.escape_unit(half),
                Err(half) => self.text.push(half),
            }
        }
        self.text.push_str("\"");
    }

    fn escape(&mut self, letter: char) {
        let short = match letter {
            '"' => "\\\"",
            '\\' => "\\\\",
            '\n' => "\\n",
            '\r' => "\\r",
            '\t' => "\\t",
            '\x08' => "\\b",
            '\x0c' => "\\f",
            _ => {
                for unit in letter.encode_utf16(&mut [0; 2]) {
                    self.escape_unit(u32::from(*unit));
                }
                return;
            }
        };
        self.text.push_str(short);
    }

    fn escape_unit(&mut self, unit: u32) {
        self.text.push_str(&format!("\\u{unit:04x}"));
    }
}
