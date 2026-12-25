//! `src_tlds`: the TLDs of the pattern, in their order.

use std::collections::HashMap;

use super::classes::fold;
use super::{at, is_at, run};

/// `tlds_2ch_src_re`.
pub const TWO_LETTERS: &str = "a[cdefgilmnoqrstuwxz]|b[abdefghijmnorstvwyz]|c[acdfghiklmnoruvwxyz]|d[ejkmoz]|e[cegrstu]|f[ijkmor]|g[abdefghilmnpqrstuwy]|h[kmnrtu]|i[delmnoqrst]|j[emop]|k[eghimnprwyz]|l[abcikrstuvy]|m[acdeghklmnopqrstuvwxyz]|n[acefgilopruz]|om|p[aefghklmnrstwy]|qa|r[eosuw]|s[abcdeghijklmnortuvxyz]|t[cdfghjklmnortvwz]|u[agksyz]|v[aceginu]|w[fs]|y[et]|z[amw]";

/// How long `src_xn` can be after its `xn--`, which is at `s`. Without one this is 0.
pub(super) fn punycode_length(t: &[char], s: usize) -> usize {
    let is_prefix = is_at(t, s, |c| c == 'x' || c == 'X')
        && is_at(t, s + 1, |c| c == 'n' || c == 'N')
        && at(t, s + 2) == Some('-')
        && at(t, s + 3) == Some('-');
    if !is_prefix {
        return 0;
    }
    run(t, s + 4, 59, |c| c.is_ascii_alphanumeric() || c == '-')
}

/// Names, one character after the other. The rank is the place in the pattern.
#[derive(Debug, Default)]
struct Tree {
    next: HashMap<(u32, char), u32>,
    ranks: HashMap<u32, u32>,
    nodes: u32,
}

impl Tree {
    fn add(&mut self, name: &[char], rank: u32) {
        let mut node = 0;
        for &c in name {
            let fresh = self.nodes + 1;
            let found = *self.next.entry((node, c)).or_insert(fresh);
            self.nodes = self.nodes.max(found);
            node = found;
        }
        self.ranks.entry(node).or_insert(rank);
    }

    fn find(&self, t: &[char], s: usize, key: fn(char) -> char, ends: &mut Vec<(u32, usize)>) {
        let mut node = 0;
        let rest = t.get(s..).unwrap_or_default();
        for (length, &c) in rest.iter().enumerate() {
            let Some(&next) = self.next.get(&(node, key(c))) else {
                return;
            };
            node = next;
            if let Some(&rank) = self.ranks.get(&node) {
                ends.push((rank, s + length + 1));
            }
        }
    }
}

/// All alternatives of `src_tlds`.
#[derive(Debug, Default)]
pub struct Tlds {
    /// Names that are `(?a:...)`: only ASCII letters ignore case.
    ascii: Tree,
    other: Tree,
    two_letters: Option<u32>,
    punycode: Option<u32>,
}

/// Whether `tlds_2ch_src_re` matches these two letters.
fn is_country(first: char, second: char) -> bool {
    second.is_ascii_lowercase()
        && TWO_LETTERS.split('|').any(|group| {
            let mut rest = group.chars();
            rest.next() == Some(first) && rest.any(|c| c == second)
        })
}

impl Tlds {
    pub fn add_ascii(&mut self, name: &str, rank: u32) {
        let name: Vec<char> = name.chars().map(|c| c.to_ascii_lowercase()).collect();
        self.ascii.add(&name, rank);
    }

    pub fn add_other(&mut self, name: &str, rank: u32) {
        let name: Vec<char> = name.chars().map(fold).collect();
        self.other.add(&name, rank);
    }

    pub fn add_two_letters(&mut self, rank: u32) {
        self.two_letters.get_or_insert(rank);
    }

    pub fn add_punycode(&mut self, rank: u32) {
        self.punycode.get_or_insert(rank);
    }

    /// All TLDs at `s`, in the order in which the pattern tries them.
    pub fn find(&self, t: &[char], s: usize, ends: &mut Vec<(u32, usize)>) {
        ends.clear();
        self.ascii.find(t, s, |c| c.to_ascii_lowercase(), ends);
        self.other.find(t, s, fold, ends);
        if let Some(rank) = self.two_letters
            && let Some(&[first, second]) = t.get(s..s + 2)
            && is_country(first.to_ascii_lowercase(), second.to_ascii_lowercase())
        {
            ends.push((rank, s + 2));
        }
        if let Some(rank) = self.punycode {
            let longest = punycode_length(t, s);
            ends.extend((1..=longest).rev().map(|length| (rank, s + 4 + length)));
        }
        if ends.len() > 1 {
            ends.sort_by_key(|&(rank, _)| rank);
        }
    }
}
