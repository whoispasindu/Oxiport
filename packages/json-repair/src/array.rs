//! Arrays.

use crate::body::next_after;
use crate::chars::is_quote;
use crate::cursor::{Parser, Place};
use crate::stop::Outcome;
use crate::value::Value;

const UNCLOSED: &str = "Closed unclosed array before object member after scalar items";
const DOTS: &str = "While parsing an array, found a stray '...'; ignoring it";

fn is_scalar(value: &Value) -> bool {
    !matches!(value, Value::Dict(_) | Value::List(_))
}

impl Parser {
    /// Reads the values up to the end of an array.
    pub fn read_array(&mut self, closing: char) -> Outcome<Vec<Value>> {
        let is_member = self.is_in(Place::Member);
        self.within(Place::Array, |parser| {
            let mut items = Vec::new();
            loop {
                parser.skip_blanks();
                let next = parser.here();
                match next {
                    Some(',') => {
                        parser.index += 1;
                        continue;
                    }
                    Some(letter) if letter != closing && letter != '}' => {}
                    _ => {
                        parser.close_array(next, closing);
                        parser.index += 1;
                        return Ok(items);
                    }
                }
                let starts_member = is_quote(next) && parser.is_key(next);
                if starts_member && is_member && !items.is_empty() && items.iter().all(is_scalar) {
                    parser.log(UNCLOSED);
                    parser.close_array(next, closing);
                    return Ok(items);
                }
                let value = if starts_member {
                    parser.nest(2, Self::read_object)?
                } else if is_quote(next) {
                    parser.read_string()?
                } else {
                    parser.nest(1, Self::read_value)?
                };
                parser.add_item(&mut items, value, closing);
            }
        })
    }

    fn is_key(&self, quote: Option<char>) -> bool {
        quote.is_some_and(|quote| next_after(self, self.find(&[quote], 1)) == Some(':'))
    }

    fn close_array(&mut self, next: Option<char>, closing: char) {
        if next != Some(closing) {
            self.log_with(|| {
                format!("While parsing an array we missed the closing {closing}, ignoring it")
            });
        }
    }

    fn add_item(&mut self, items: &mut Vec<Value>, value: Value, closing: char) {
        let is_end = |next| next == Some(closing) || next == Some(',');
        if value.is_hollow() && !is_end(self.at(self.scroll(0))) {
            self.index += 1;
        } else if matches!(&value, Value::Text(text) if text.is("...")) && self.at(-1) == Some('.')
        {
            self.log(DOTS);
        } else {
            items.push(value);
        }
    }
}
