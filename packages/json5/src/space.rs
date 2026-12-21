//! Skipping JSON5 whitespace and comments.

use crate::cursor::{Cursor, Stop};
use crate::unicode::{self, Group};

/// Skip any number of JSON5 spaces, line terminators and comments.
pub fn skip_space(cur: &mut Cursor<'_>) -> Result<(), Stop> {
    loop {
        cur.skip_bytes(is_ascii_space);
        match cur.peek() {
            None => {
                cur.mark();
                return Ok(());
            }
            Some('/') => {
                if !skip_comment(cur) {
                    return Ok(());
                }
            }
            Some('\u{00a0}' | '\u{feff}' | '\u{2028}' | '\u{2029}') => {
                cur.next();
            }
            Some(ch) if ch >= '\u{0080}' && unicode::group(ch)? == Group::Space => {
                cur.next();
            }
            Some(_) => {
                cur.mark();
                return Ok(());
            }
        }
    }
}

fn is_ascii_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn skip_comment(cur: &mut Cursor<'_>) -> bool {
    let start = cur.pos();
    cur.next();
    match cur.peek() {
        Some('/') => {
            cur.next();
            skip_line_comment(cur);
            true
        }
        Some('*') => {
            cur.next();
            if skip_block_comment(cur) {
                true
            } else {
                cur.mark();
                cur.go_to(start);
                false
            }
        }
        _ => {
            cur.mark();
            cur.go_to(start);
            false
        }
    }
}

fn skip_line_comment(cur: &mut Cursor<'_>) {
    loop {
        cur.skip_bytes(|byte| byte < 0x80 && byte != b'\r' && byte != b'\n');
        match cur.peek() {
            None | Some('\r' | '\n' | '\u{2028}' | '\u{2029}') => return,
            Some(_) => {
                cur.next();
            }
        }
    }
}

fn skip_block_comment(cur: &mut Cursor<'_>) -> bool {
    loop {
        cur.skip_bytes(|byte| byte != b'*');
        match cur.next() {
            None => return false,
            Some('*') => {
                if cur.peek() == Some('/') {
                    cur.next();
                    return true;
                }
            }
            Some(_) => {}
        }
    }
}
