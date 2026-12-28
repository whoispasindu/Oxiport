//! Append left-to-right runs directly and buffer right-to-left prefixes in reverse.

use crate::text::display::{is_char_neutral, is_char_rtl};

#[derive(Default)]
pub struct Text {
    pub output: String,
    pub run: String,
    prefix: String,
    rtl: bool,
    pub custom: [String; 3],
}

impl Text {
    pub fn empty(&self) -> bool {
        self.run.is_empty() && self.prefix.is_empty()
    }

    pub fn last(&self) -> Option<char> {
        self.run
            .chars()
            .next_back()
            .or_else(|| self.prefix.chars().next())
            .or_else(|| self.output.chars().next_back())
    }

    pub fn flush(&mut self) {
        self.output.extend(self.prefix.chars().rev());
        self.prefix.clear();
        self.output.push_str(&self.run);
        self.run.clear();
    }

    pub fn piece(&mut self, piece: &str) {
        let mut chars = piece.chars();
        let [min, max, special] = &self.custom;
        if let Some(c) = chars.next()
            && chars.next().is_none()
            && !is_char_neutral(c, special)
        {
            let rtl = is_char_rtl(c, piece, min, max);
            if rtl != self.rtl {
                self.flush();
                self.rtl = rtl;
            }
        }
        if self.rtl {
            self.prefix.extend(piece.chars().rev())
        } else {
            self.run.push_str(piece)
        }
    }
}
