//! `email_fuzzy`: an address without `mailto:`.

use super::classes::{is_blank, is_separator};
use super::{Matcher, at, is_at, run};

fn is_first(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-;:&=+$,._".contains(c)
}

fn is_rest(c: char) -> bool {
    c == '"' || is_first(c)
}

impl Matcher<'_> {
    /// `src_email_name` and `@`: where the host starts.
    pub(super) fn email_name(&self, s: usize) -> Option<usize> {
        if !is_at(self.t, s, is_first) {
            return None;
        }
        let end = s + 1 + run(self.t, s + 1, 63, is_rest);
        (at(self.t, end) == Some('@')).then_some(end + 1)
    }

    fn address_end(&mut self, s: usize) -> Option<usize> {
        let host = self.email_name(s)?;
        self.fuzzy_host(host, true, false)
    }

    /// The match that starts at `start`: where the address is.
    pub(super) fn email_at(&mut self, start: usize) -> Option<(usize, usize)> {
        if start == 0
            && let Some(end) = self.address_end(0)
        {
            return Some((0, end));
        }
        let is_before = |c| is_separator(c) || c == '"' || c == '(' || is_blank(c);
        if !is_at(self.t, start, is_before) {
            return None;
        }
        self.address_end(start + 1).map(|end| (start + 1, end))
    }
}
