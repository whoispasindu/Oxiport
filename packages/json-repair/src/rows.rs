//! Tables: arrays of rows, and the quotes in arrays.

use crate::cursor::Parser;
use crate::stop::Outcome;
use crate::value::{Dict, Value};

const GROUPED: &str =
    "While parsing an object we found row values without an inner array, grouping them into rows";
const APPENDED: &str =
    "While parsing an object we found additional rows, appending them without flattening";

/// The quotes between a place and the end of an array.
#[derive(Debug)]
pub struct Quotes {
    closing: char,
    start: isize,
    end: isize,
    places: Vec<isize>,
}

/// What is known about the lengths of the rows in a table.
#[derive(Debug, Default)]
pub struct Rows {
    checked: usize,
    length: Option<usize>,
    is_uneven: bool,
}

impl Rows {
    fn shared_length(&mut self, items: &[Value]) -> Option<usize> {
        for item in items.get(self.checked..).unwrap_or_default() {
            if let Value::List(row) = item {
                self.is_uneven |= *self.length.get_or_insert(row.len()) != row.len();
            }
        }
        self.checked = items.len();
        self.length.filter(|_| !self.is_uneven)
    }
}

fn is_list(value: &Value) -> bool {
    matches!(value, Value::List(_))
}

impl Parser {
    /// Whether the quotes after this offset up to the next `]` come in pairs with it.
    pub fn are_quotes_paired(&mut self, closing: char, offset: isize) -> bool {
        let quote = self.index + offset;
        let is_known = self.quotes.as_ref().is_some_and(|known| {
            known.closing == closing && (known.start..known.end).contains(&quote)
        });
        if !is_known {
            let mut places = Vec::new();
            let mut place = self.find(&[closing, ']'], offset + 1);
            while self.at(place) == Some(closing) {
                places.push(self.index + place);
                place = self.find(&[closing, ']'], place + 1);
            }
            self.quotes = Some(Quotes {
                closing,
                start: quote,
                end: self.index + place,
                places,
            });
        }
        self.quotes.as_ref().is_some_and(|known| {
            let before = known.places.partition_point(|place| *place <= quote);
            (known.places.len() - before) % 2 == 1
        })
    }

    /// Reads an array that stands where a key should be, and adds it to the array before it.
    pub fn merge_array(&mut self, object: &mut Dict, rows: &mut Rows) -> Outcome<bool> {
        let Some((key, Value::List(items))) = object.last_mut() else {
            return Ok(false);
        };
        if key.is_empty() || self.options.strict {
            return Ok(false);
        }
        self.index += 1;
        let new = self.nest(3, |parser| parser.read_array(']'))?;
        match rows.shared_length(items) {
            Some(length) if length > 0 => {
                self.group_rows(items, rows, length);
                self.append_rows(items, new);
            }
            _ => items.extend(unwrap_row(new)),
        }
        self.skip_blanks();
        if self.here() == Some(',') {
            self.index += 1;
        }
        self.skip_blanks();
        Ok(true)
    }

    fn group_rows(&mut self, items: &mut Vec<Value>, rows: &mut Rows, length: usize) {
        let start = items.iter().rposition(is_list).map_or(0, |last| last + 1);
        if start == items.len() {
            return;
        }
        *rows = Rows::default();
        if !(items.len() - start).is_multiple_of(length) {
            return;
        }
        self.log(GROUPED);
        let mut tail = items.split_off(start).into_iter().peekable();
        while tail.peek().is_some() {
            items.push(Value::List(tail.by_ref().take(length).collect()));
        }
    }

    fn append_rows(&mut self, items: &mut Vec<Value>, new: Vec<Value>) {
        if new.is_empty() {
            return;
        }
        if new.iter().all(is_list) {
            self.log(APPENDED);
            items.extend(new);
        } else {
            items.push(Value::List(new));
        }
    }
}

fn unwrap_row(mut items: Vec<Value>) -> Vec<Value> {
    if items.len() != 1 {
        return items;
    }
    match items.pop() {
        Some(Value::List(row)) => row,
        other => other.into_iter().collect(),
    }
}
