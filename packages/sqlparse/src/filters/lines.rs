//! Lines and their lengths, in characters.

use crate::stop::Stop;
use crate::tree::{Id, ROOT, Tree};

/// A length that can be subtracted from.
pub fn signed(length: usize) -> i64 {
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// Whether `str.splitlines` breaks a line here.
pub fn is_line_break(ch: char) -> bool {
    matches!(
        ch,
        '\n'..='\r' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// The number of characters before a token on its line.
pub fn line_len(tree: &Tree<'_>, token: Id) -> Result<i64, Stop> {
    let mut length = 0;
    let mut node = token;
    while let Some(parent) = tree.node(node).parent.filter(|_| node != ROOT) {
        let index = tree.index(parent, node)?;
        let mut stack = tree
            .children(parent)
            .get(..index)
            .unwrap_or_default()
            .to_vec();
        while let Some(id) = stack.pop() {
            if tree.is_group(id) {
                stack.extend(tree.children(id));
                continue;
            }
            let value = tree.value(id);
            if !value.contains(is_line_break) {
                length += tree.len(id);
                continue;
            }
            let lines = lines(value);
            let tail = lines.last().map_or(0, |line| line.chars().count()) + length;
            if tail > 0 {
                return Ok(signed(tail));
            }
            if let [.., _, before, _] = lines.as_slice() {
                return Ok(signed(before.chars().count()));
            }
            length = lines.first().map_or(0, |line| line.chars().count());
        }
        node = parent;
    }
    Ok(signed(length))
}

/// Like `str.splitlines`, but with the empty line after a line break at the end.
fn lines(value: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = value;
    while let Some((line, after)) = rest.split_once(is_line_break) {
        lines.push(line);
        let is_pair = rest
            .get(line.len()..)
            .is_some_and(|end| end.starts_with("\r\n"));
        rest = if is_pair {
            after.get(1..).unwrap_or_default()
        } else {
            after
        };
    }
    lines.push(rest);
    lines
}
