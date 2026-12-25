//! `link_fuzzy` and `link_no_ip_fuzzy`: a link without a schema.

use super::classes::is_break;
use super::path::path;
use super::{Matcher, is_at};

fn is_symbol(c: char) -> bool {
    "$+<=>^`|\u{ff5c}".contains(c)
}

impl Matcher<'_> {
    fn link_end(&mut self, s: usize, ip: bool) -> Option<usize> {
        if is_at(self.t, s, is_symbol) {
            return None;
        }
        let host = self.fuzzy_host(s, ip, true)?;
        Some(path(self.t, host, self.dash))
    }

    /// The match that starts at `start`: where the link is.
    pub(super) fn link_at(&mut self, start: usize, ip: bool) -> Option<(usize, usize)> {
        if start == 0
            && let Some(end) = self.link_end(0, ip)
        {
            return Some((0, end));
        }
        let is_before = |c| !".:/-_@".contains(c) && (is_symbol(c) || is_break(c));
        if !is_at(self.t, start, is_before) {
            return None;
        }
        self.link_end(start + 1, ip).map(|end| (start + 1, end))
    }
}
