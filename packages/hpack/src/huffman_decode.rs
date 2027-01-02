//! Nibble-based HPACK Huffman decoder built lazily from the 256 codes.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::huffman::CODES;
use crate::stop::Watch;

/// The end-of-string symbol in RFC 7541 Appendix B (30 one-bits).
const EOS_CODE: u32 = 0x3fff_ffff;
const EOS_LEN: u8 = 30;

const COMPLETE: u8 = 1;
const EMIT: u8 = 2;
const FAIL: u8 = 4;

#[derive(Clone, Copy, Debug)]
struct Entry {
    next: u8,
    flags: u8,
    sym: u8,
}

type Table = [[Entry; 16]; 256];

#[derive(Clone, Copy, Debug)]
enum Child {
    Empty,
    Node(u8),
    Symbol(u8),
    Eos,
}

#[derive(Clone, Copy, Debug)]
struct TreeNode {
    child: [Child; 2],
    accepting: bool,
}

static TABLE: LazyLock<Table> = LazyLock::new(build_table);

fn insert_code(nodes: &mut Vec<TreeNode>, code: u32, len: u8, leaf: Child) {
    let mut cur = 0usize;
    for shift in (1..len).rev() {
        let bit = usize::from(((code >> shift) & 1) as u8);
        let next = nodes.get(cur).and_then(|node| node.child.get(bit).copied());
        match next {
            Some(Child::Node(id)) => cur = usize::from(id),
            Some(Child::Empty) => {
                let Ok(id) = u8::try_from(nodes.len()) else {
                    return;
                };
                nodes.push(TreeNode {
                    child: [Child::Empty; 2],
                    accepting: false,
                });
                if let Some(slot) = nodes.get_mut(cur).and_then(|node| node.child.get_mut(bit)) {
                    *slot = Child::Node(id);
                }
                cur = usize::from(id);
            }
            _ => return,
        }
    }
    let bit = usize::from((code & 1) as u8);
    if let Some(slot) = nodes.get_mut(cur).and_then(|node| node.child.get_mut(bit)) {
        *slot = leaf;
    }
}

fn build_tree() -> Vec<TreeNode> {
    let mut nodes = Vec::with_capacity(256);
    nodes.push(TreeNode {
        child: [Child::Empty; 2],
        accepting: true,
    });
    for (sym, &(code, len)) in CODES.iter().enumerate() {
        if let Ok(byte) = u8::try_from(sym) {
            insert_code(&mut nodes, code, len, Child::Symbol(byte));
        }
    }
    insert_code(&mut nodes, EOS_CODE, EOS_LEN, Child::Eos);
    let mut cur = 0usize;
    for _ in 0..7 {
        match nodes.get(cur).map(|node| node.child[1]) {
            Some(Child::Node(id)) => {
                cur = usize::from(id);
                if let Some(node) = nodes.get_mut(cur) {
                    node.accepting = true;
                }
            }
            _ => break,
        }
    }
    nodes
}

fn step_nibble(nodes: &[TreeNode], start: usize, nibble: u8) -> Entry {
    let fail = Entry {
        next: 0,
        flags: FAIL,
        sym: 0,
    };
    let mut cur = start;
    let mut emitted = None;
    for shift in (0..4).rev() {
        let bit = usize::from((nibble >> shift) & 1);
        let Some(child) = nodes.get(cur).and_then(|node| node.child.get(bit).copied()) else {
            return fail;
        };
        match child {
            Child::Node(id) => cur = usize::from(id),
            Child::Symbol(byte) => {
                emitted = Some(byte);
                cur = 0;
            }
            Child::Eos | Child::Empty => return fail,
        }
    }
    let Some(end) = nodes.get(cur) else {
        return fail;
    };
    let Ok(next) = u8::try_from(cur) else {
        return fail;
    };
    let mut flags = if end.accepting { COMPLETE } else { 0 };
    let sym = match emitted {
        Some(byte) => {
            flags |= EMIT;
            byte
        }
        None => 0,
    };
    Entry { next, flags, sym }
}

fn build_table() -> Table {
    let nodes = build_tree();
    let fail = Entry {
        next: 0,
        flags: FAIL,
        sym: 0,
    };
    let mut table = [[fail; 16]; 256];
    for (state, row) in table.iter_mut().enumerate().take(nodes.len()) {
        for (nibble, slot) in row.iter_mut().enumerate() {
            if let Ok(nibble) = u8::try_from(nibble) {
                *slot = step_nibble(&nodes, state, nibble);
            }
        }
    }
    table
}

#[inline]
fn step_byte(table: &Table, state: usize, byte: u8, out: &mut Vec<u8>) -> Option<(usize, u8)> {
    let hi = table.get(state)?.get(usize::from(byte >> 4))?;
    if hi.flags & FAIL != 0 {
        return None;
    }
    if hi.flags & EMIT != 0 {
        out.push(hi.sym);
    }
    let lo = table
        .get(usize::from(hi.next))?
        .get(usize::from(byte & 0x0f))?;
    if lo.flags & FAIL != 0 {
        return None;
    }
    if lo.flags & EMIT != 0 {
        out.push(lo.sym);
    }
    Some((usize::from(lo.next), lo.flags))
}

/// Decodes HPACK Huffman bytes, returning `None` on invalid or incomplete data.
pub fn decode(data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() {
        return Some(Vec::new());
    }
    let table = &*TABLE;
    let mut state = 0usize;
    let mut flags = 0u8;
    let mut out = Vec::with_capacity(data.len());
    for &byte in data {
        (state, flags) = step_byte(table, state, byte, &mut out)?;
    }
    if flags & COMPLETE == 0 {
        return None;
    }
    Some(out)
}

/// Decodes HPACK Huffman bytes while checking for Python signals.
pub fn decode_watched(data: &[u8], watch: &mut Watch) -> PyResult<Option<Vec<u8>>> {
    if data.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let table = &*TABLE;
    let mut state = 0usize;
    let mut flags = 0u8;
    let mut out = Vec::with_capacity(data.len());
    for &byte in data {
        watch.step()?;
        let Some((next, next_flags)) = step_byte(table, state, byte, &mut out) else {
            return Ok(None);
        };
        state = next;
        flags = next_flags;
    }
    if flags & COMPLETE == 0 {
        return Ok(None);
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::{Child, build_tree, decode};
    use crate::huffman::encode;

    #[test]
    fn tree_has_256_full_internal_nodes() {
        let nodes = build_tree();
        assert_eq!(nodes.len(), 256);
        for node in &nodes {
            assert!(!matches!(node.child[0], Child::Empty));
            assert!(!matches!(node.child[1], Child::Empty));
        }
    }

    #[test]
    fn decodes_rfc_examples_and_empty() {
        assert_eq!(decode(b""), Some(Vec::new()));
        assert_eq!(
            decode(b"\xf1\xe3\xc2\xe5\xf2:k\xa0\xab\x90\xf4\xff"),
            Some(b"www.example.com".to_vec())
        );
        assert_eq!(decode(b"\xa8\xeb\x10d\x9c\xbf"), Some(b"no-cache".to_vec()));
        assert_eq!(
            decode(b"%\xa8I\xe9[\xa9}\x7f"),
            Some(b"custom-key".to_vec())
        );
        assert_eq!(
            decode(b"%\xa8I\xe9[\xb8\xe8\xb4\xbf"),
            Some(b"custom-value".to_vec())
        );
    }

    #[test]
    fn roundtrips_all_single_bytes_and_full_alphabet() {
        let all: Vec<u8> = (0..=255).collect();
        let mut encoded = Vec::new();
        encode(&all, &mut encoded);
        assert_eq!(decode(&encoded), Some(all));
        for byte in 0..=255u8 {
            let mut buf = Vec::new();
            encode(&[byte], &mut buf);
            assert_eq!(decode(&buf), Some(vec![byte]));
        }
    }

    #[test]
    fn rejects_invalid_padding_and_eos() {
        assert_eq!(decode(b"\xff"), None);
        assert_eq!(decode(b"\x5f\xff\xff\xff\xff"), None);
        assert_eq!(decode(b"\x00\x3f\xff\xff\xff"), None);
        assert_eq!(decode(b"\x07"), Some(b"0".to_vec()));
        assert_eq!(decode(b"\x06"), None);
        assert_eq!(decode(b"\x07\xff"), None);
    }
}
