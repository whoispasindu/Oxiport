//! Hosts: domains, addresses, ports and what can follow them.

use super::classes::{is_break, is_letter, is_separator};
use super::{Matcher, at, is_at, run};

/// The most labels before the TLD of a link without a schema.
const LABELS: usize = 10;

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// `src_host_terminator`, a test of what is at `e`.
fn is_terminated(t: &[char], e: usize, dash: bool) -> bool {
    let Some(c) = at(t, e) else {
        return true;
    };
    if !(is_separator(c) || is_break(c)) {
        return false;
    }
    match c {
        '-' => dash && at(t, e + 1) == Some('-') && at(t, e + 2) == Some('-'),
        '_' => false,
        ':' => !is_at(t, e + 1, is_digit),
        '.' => at(t, e + 1) != Some('-') && !is_at(t, e + 1, |next| !is_break(next)),
        _ => true,
    }
}

/// The digits of `src_port`.
fn is_port(digits: &[char]) -> bool {
    match digits {
        [_] | [_, _] | [_, _, _] | [_, _, _, _] => true,
        ['1'..='5', _, _, _, _] => true,
        ['6', rest @ ..] if rest.len() == 4 => {
            let number: String = rest.iter().collect();
            number.as_str() <= "5535"
        }
        _ => false,
    }
}

/// The port, if it is wanted, and the terminator after a host that ends at `e`.
pub(super) fn close(t: &[char], e: usize, port: bool, dash: bool) -> Option<usize> {
    if port && at(t, e) == Some(':') {
        let digits = run(t, e + 1, 6, is_digit);
        let is_good = t.get(e + 1..e + 1 + digits).is_some_and(is_port);
        let end = e + 1 + digits;
        if is_good && is_terminated(t, end, dash) {
            return Some(end);
        }
    }
    is_terminated(t, e, dash).then_some(e)
}

fn is_label(c: char) -> bool {
    c == '-' || is_letter(c)
}

/// Where the next label starts, if a whole label and a dot are at `s`.
fn next_label(t: &[char], s: usize) -> Option<usize> {
    if !is_at(t, s, is_letter) {
        return None;
    }
    let length = run(t, s, 64, is_label);
    let is_good =
        length <= 63 && at(t, s + length) == Some('.') && is_at(t, s + length - 1, is_letter);
    is_good.then_some(s + length + 1)
}

/// `src_domain` at `s`: gives the first of its ends that `accept` takes.
fn domain(t: &[char], s: usize, accept: impl Fn(usize) -> Option<usize>) -> Option<usize> {
    if !is_at(t, s, is_letter) {
        return None;
    }
    accept(s + 1).or_else(|| {
        let longest = run(t, s, 63, is_label);
        (2..=longest)
            .rev()
            .filter(|&length| is_at(t, s + length - 1, is_letter))
            .find_map(|length| accept(s + length))
    })
}

fn octet(t: &[char], s: usize) -> Option<usize> {
    let length = run(t, s, 4, is_digit);
    let is_good = match t.get(s..s + length)? {
        [_] | [_, _] | ['0' | '1', _, _] => true,
        ['2', tens, ones] => (*tens, *ones) <= ('5', '5'),
        _ => false,
    };
    is_good.then_some(s + length)
}

/// `src_ip4`: where the address at `s` ends.
fn ip4(t: &[char], mut s: usize) -> Option<usize> {
    for _ in 0..3 {
        s = octet(t, s)?;
        if at(t, s) != Some('.') {
            return None;
        }
        s += 1;
    }
    octet(t, s)
}

impl Matcher<'_> {
    /// Finds where the labels from `s` on start, but not more than `most` of them.
    pub(super) fn find_labels(&mut self, s: usize, most: usize) {
        self.starts.clear();
        self.starts.push(s);
        let mut last = s;
        while self.starts.len() <= most
            && let Some(next) = next_label(self.t, last)
        {
            self.starts.push(next);
            last = next;
        }
    }

    /// `src_host`, port and terminator: the host of a link with a schema.
    pub(super) fn strict_host(&mut self, s: usize, port: bool) -> Option<usize> {
        let (t, dash) = (self.t, self.dash);
        self.find_labels(s, usize::MAX);
        self.starts
            .iter()
            .rev()
            .find_map(|&s| domain(t, s, |e| close(t, e, port, dash)))
    }

    /// `tpl_host_fuzzy` or `tpl_host_no_ip_fuzzy`, port and terminator.
    pub(super) fn fuzzy_host(&mut self, s: usize, ip: bool, port: bool) -> Option<usize> {
        let (t, dash) = (self.t, self.dash);
        if ip && let Some(end) = ip4(t, s).and_then(|e| close(t, e, port, dash)) {
            return Some(end);
        }
        self.find_labels(s, LABELS);
        for &start in self.starts.iter().skip(1).rev() {
            self.rules.tlds.find(t, start, &mut self.ends);
            let found = self.ends.iter().find_map(|&(_, e)| close(t, e, port, dash));
            if found.is_some() {
                return found;
            }
        }
        None
    }
}
