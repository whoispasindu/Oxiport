//! The patterns that check what follows a prefix.

use super::classes::{fold, is_blank, is_letter};
use super::host::close;
use super::path::path;
use super::tld::punycode_length;
use super::{Matcher, at, is_at, run};

/// A validator, and the `---` option of the pattern that it has compiled.
#[derive(Debug, Clone, Copy)]
pub struct Validator {
    pub kind: Kind,
    pub dash: bool,
}

/// A validator of the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Http,
    DoubleSlash,
    Mailto,
}

/// What `src_auth` takes, if it takes something.
fn auth_end(t: &[char], s: usize) -> Option<usize> {
    let length = run(t, s, 50, |c| !(is_blank(c) || "@/[]()".contains(c)));
    (length >= 1 && at(t, s + length) == Some('@')).then_some(s + length + 1)
}

fn is_localhost(t: &[char], s: usize) -> bool {
    let found = t.get(s..s + 9);
    found.is_some_and(|found| found.iter().map(|&c| fold(c)).eq("localhost".chars()))
}

/// `src_domain_root`, port and terminator.
fn root_end(t: &[char], s: usize, dash: bool) -> Option<usize> {
    let punycode = punycode_length(t, s);
    let found = (1..=punycode)
        .rev()
        .find_map(|length| close(t, s + 4 + length, true, dash));
    found.or_else(|| {
        let longest = run(t, s, 63, is_letter);
        (1..=longest)
            .rev()
            .find_map(|length| close(t, s + length, true, dash))
    })
}

impl Matcher<'_> {
    /// `MAX_LENGTH`: how far a pattern can see after a prefix.
    pub const MOST: usize = 10_000;

    /// `(?:localhost|(?:(?:src_domain)\.)+src_domain_root)`, port and terminator.
    fn slash_host(&mut self, s: usize) -> Option<usize> {
        let (t, dash) = (self.t, self.dash);
        if is_localhost(t, s)
            && let Some(end) = close(t, s + 9, true, dash)
        {
            return Some(end);
        }
        self.find_labels(s, usize::MAX);
        let mut roots = self.starts.iter().skip(1).rev();
        roots.find_map(|&start| root_end(t, start, dash))
    }

    /// Where the host after `s` ends, with `src_auth` before it if that works.
    fn with_auth(
        &mut self,
        s: usize,
        host: fn(&mut Self, usize) -> Option<usize>,
    ) -> Option<usize> {
        if let Some(after) = auth_end(self.t, s)
            && let Some(end) = host(self, after)
        {
            return Some(end);
        }
        host(self, s)
    }

    fn end_of(&mut self, kind: Kind, s: usize) -> Option<usize> {
        let dash = self.dash;
        match kind {
            Kind::Http => {
                if at(self.t, s) != Some('/') || at(self.t, s + 1) != Some('/') {
                    return None;
                }
                let end = self.with_auth(s + 2, |m, s| m.strict_host(s, true))?;
                Some(path(self.t, end, dash))
            }
            Kind::DoubleSlash => {
                let end = self.with_auth(s, Self::slash_host)?;
                Some(path(self.t, end, dash))
            }
            Kind::Mailto => {
                let after = self.email_name(s)?;
                self.strict_host(after, false)
            }
        }
    }

    /// The length that the validator gives for the prefix that ends at `s`.
    pub fn validate(&mut self, validator: Validator, s: usize) -> usize {
        let Validator { kind, dash } = validator;
        let whole = self.t;
        if kind == Kind::DoubleSlash && s >= 3 && is_at(whole, s - 3, |c| c == ':' || c == '/') {
            return 0;
        }
        self.t = whole
            .get(..whole.len().min(s + Self::MOST))
            .unwrap_or(whole);
        self.dash = dash;
        let end = self.end_of(kind, s);
        self.dash = self.rules.dash;
        self.t = whole;
        end.map_or(0, |end| end - s)
    }
}
