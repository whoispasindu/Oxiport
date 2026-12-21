//! The last step: the text of a statement without spaces at the ends of lines.

use crate::chars::is_space;

/// Add a statement to `out`. Line breaks outside of quotes become `\n`.
pub fn serialize(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let mut unclosed = [0; 2];
    let mut start = 0;
    let mut pos = 0;
    while let Some(&byte) = bytes.get(pos) {
        match byte {
            b'\r' | b'\n' => {
                push_line(text, start, pos, out);
                out.push('\n');
                let is_pair = byte == b'\r' && bytes.get(pos + 1) == Some(&b'\n');
                pos += 1 + usize::from(is_pair);
                start = pos;
            }
            b'"' | b'\'' => {
                let [double, single] = &mut unclosed;
                let unclosed = if byte == b'"' { double } else { single };
                pos = after_quote(bytes, pos, unclosed);
            }
            _ => pos += 1,
        }
    }
    push_line(text, start, bytes.len(), out);
}

fn push_line(text: &str, start: usize, end: usize, out: &mut String) {
    let line = text.get(start..end).unwrap_or_default();
    out.push_str(line.trim_end_matches(is_space));
}

/// The position after a string, or after its first quote if it is never closed.
///
/// No quote before `unclosed` can be closed, so those are not looked up again.
fn after_quote(bytes: &[u8], start: usize, unclosed: &mut usize) -> usize {
    let quote = bytes.get(start);
    if start < *unclosed {
        return start + 1;
    }
    let mut pos = start + 1;
    while let Some(byte) = bytes.get(pos) {
        if Some(byte) == quote {
            return pos + 1;
        }
        if *byte == b'\\' {
            if matches!(bytes.get(pos + 1), None | Some(b'\n')) {
                break;
            }
            pos += 1;
        }
        pos += 1;
    }
    *unclosed = pos;
    start + 1
}
