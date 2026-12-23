//! Parentheses around values.

use std::ops::ControlFlow;

use crate::chars::{is_digit, is_quote, is_space};
use crate::cursor::Parser;
use crate::stop::Outcome;
use crate::value::Value;

impl Parser {
    fn scan_group<T>(
        &self,
        may_go_below: bool,
        mut visit: impl FnMut(usize, char) -> ControlFlow<T>,
    ) -> Option<T> {
        let rest = self.slice(self.index + 1, self.end());
        self.work(rest.len().cast_signed());
        let (mut round, mut square, mut curly) = (0_isize, 0_usize, 0_usize);
        let mut quote = None;
        let mut slashes = 0;
        for (place, letter) in rest.iter().copied().enumerate() {
            if letter == '\\' {
                slashes += 1;
                continue;
            }
            let is_escaped = slashes % 2 != 0;
            slashes = 0;
            if quote.is_some() {
                quote = quote.filter(|quote| *quote != letter || is_escaped);
                continue;
            }
            if (round, square, curly) == (0, 0, 0)
                && let ControlFlow::Break(result) = visit(place, letter)
            {
                return Some(result);
            }
            match letter {
                _ if is_quote(Some(letter)) && !is_escaped => quote = Some(letter),
                '(' => round += 1,
                ')' if round > 0 || may_go_below => round -= 1,
                '[' => square += 1,
                ']' => square = square.saturating_sub(1),
                '{' => curly += 1,
                '}' => curly = curly.saturating_sub(1),
                _ => {}
            }
        }
        None
    }

    fn is_tuple(&self) -> bool {
        let mut has_content = false;
        let answer = self.scan_group(false, |_, letter| match letter {
            ',' => ControlFlow::Break(true),
            ')' => ControlFlow::Break(!has_content),
            _ => {
                has_content |= !is_space(letter);
                ControlFlow::Continue(())
            }
        });
        answer.unwrap_or(!has_content)
    }

    /// Whether the `(` here starts a value and not a remark in some text.
    pub fn starts_group(&self) -> bool {
        let before = self.slice(0, self.index).iter().rev();
        let mut line = before.take_while(|letter| !matches!(letter, '\n' | '\r'));
        if !line.all(|letter| is_space(*letter)) {
            return false;
        }
        let start = self.scroll(1);
        let Some(first) = self.at(start) else {
            return false;
        };
        let begin = self.index + start;
        let word: String = self.slice(begin, begin + 5).iter().collect();
        let word = word.to_ascii_lowercase();
        let is_value = is_quote(Some(first))
            || "){[(-.".contains(first)
            || is_digit(first)
            || ["true", "null", "none", "false"]
                .iter()
                .any(|literal| word.starts_with(literal));
        is_value && self.ends_line().unwrap_or(true)
    }

    fn ends_line(&self) -> Option<bool> {
        self.scan_group(true, |place, letter| {
            if letter != ')' {
                return ControlFlow::Continue(());
            }
            let after = self.index + place.cast_signed() + 2;
            let mut rest = self.slice(after, self.end()).iter();
            let next = rest.find(|letter| matches!(letter, '\n' | '\r') || !is_space(**letter));
            ControlFlow::Break(matches!(next, Some('\n' | '\r') | None))
        })
    }

    /// Reads the values in parentheses: a list, or the value itself if it is alone.
    pub fn read_group(&mut self) -> Outcome<Value> {
        let is_tuple = self.is_tuple();
        self.index += 1;
        let mut values = self.nest(3, |parser| parser.read_array(')'))?;
        if is_tuple || values.len() != 1 {
            return Ok(Value::List(values));
        }
        Ok(values.pop().unwrap_or(Value::Null))
    }
}
