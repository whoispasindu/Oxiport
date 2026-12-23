//! The encoding in the first two lines of Python source.

use super::skip;

fn is_indent(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\x0c')
}

/// Returns the encoding that Python source declares.
pub fn declaration(data: &[u8]) -> Option<&str> {
    let mut lines = data.split(|byte| *byte == b'\n');
    let first = lines.next()?;
    let value = in_line(first).or_else(|| {
        let start = skip(first, 0, is_indent);
        let is_blank = matches!(first.get(start), None | Some(b'#' | b'\r'));
        in_line(lines.next().filter(|_| is_blank)?)
    })?;
    std::str::from_utf8(value).ok()
}

/// The original looks for `^[ \t\f]*#.*?coding[:=][ \t]*([-\w.]+)`.
fn in_line(line: &[u8]) -> Option<&[u8]> {
    let start = skip(line, 0, is_indent);
    line.get(start).filter(|byte| **byte == b'#')?;
    (start + 1..line.len()).find_map(|at| {
        let is_declared =
            line[at..].starts_with(b"coding") && matches!(line.get(at + 6), Some(b':' | b'='));
        if !is_declared {
            return None;
        }
        let start = skip(line, at + 7, |byte| matches!(byte, b' ' | b'\t'));
        let end = skip(line, start, |byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
        });
        (end > start).then(|| &line[start..end])
    })
}
