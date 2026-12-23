//! Backslashes in strings.

use crate::chars::QUOTES;
use crate::cursor::Parser;
use crate::draft::Draft;

const MISTAKEN: &str =
    "Found a delimiter that was escaped but shouldn't be escaped, removing the escape";

impl Parser {
    /// Replaces the backslash at the end of the string and the character after it.
    ///
    /// Returns the character to go on with, or nothing if both have to stay.
    pub fn unescape(&mut self, draft: &mut Draft, letter: char) -> Option<Option<char>> {
        self.log("Found a stray escape sequence, normalizing it");
        let active = draft.active();
        if draft.spans > 0 && letter == '"' {
            draft.spans -= 1;
            return Some(self.swap(draft, u32::from(letter), 1));
        }
        if letter == '\\'
            && let Some(next) = self.halve_slashes(draft)
        {
            return Some(next);
        }
        let plain = match letter {
            _ if letter == active || letter == '\\' => letter,
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'b' => '\u{8}',
            'u' => return self.read_code(draft, 4),
            'x' => return self.read_code(draft, 2),
            _ if letter == '„' || QUOTES.contains(&letter) => {
                self.log(MISTAKEN);
                return Some(self.swap(draft, u32::from(letter), 1));
            }
            _ => return None,
        };
        let mut next = self.swap(draft, u32::from(plain), 1);
        while let Some(letter) = next
            && draft.ends_with('\\')
            && (letter == active || letter == '\\')
        {
            next = self.swap(draft, u32::from(letter), 1);
        }
        Some(next)
    }

    fn swap(&mut self, draft: &mut Draft, code: u32, length: isize) -> Option<char> {
        draft.pop();
        draft.push(code);
        self.index += length;
        self.here()
    }

    fn halve_slashes(&mut self, draft: &mut Draft) -> Option<Option<char>> {
        let rest = self.slice(self.index + 1, self.end());
        let more = rest.iter().take_while(|letter| **letter == '\\').count();
        let length = more + 2;
        let after = more.cast_signed() + 1;
        let is_quote = self.at(after) == Some(draft.active());
        let ends = || {
            let next = self.at(self.scroll(after + 1));
            matches!(next, Some(',' | ':' | '}' | ']') | None)
        };
        if length % 2 != 0 || (is_quote && !ends()) {
            return None;
        }
        draft.pop();
        (0..length / 2).for_each(|_| draft.push(u32::from('\\')));
        self.index += after;
        Some(self.here())
    }

    fn read_code(&mut self, draft: &mut Draft, length: isize) -> Option<Option<char>> {
        let digits = self.slice(self.index + 1, self.index + 1 + length);
        if digits.len().cast_signed() != length {
            return None;
        }
        let code = digits.iter().try_fold(0, |code, digit| {
            digit.to_digit(16).map(|digit| code * 16 + digit)
        })?;
        self.log("Found a unicode escape sequence, normalizing it");
        Some(self.swap(draft, code, length + 1))
    }
}
