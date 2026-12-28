//! PDF literal string scanner matching `read_string_from_stream`.

use crate::scan::Scan;

fn escape_byte(byte: u8) -> Option<u8> {
    match byte {
        b'n' => Some(b'\n'),
        b'r' => Some(b'\r'),
        b't' => Some(b'\t'),
        b'b' => Some(0x08),
        b'f' => Some(0x0c),
        b'(' | b')' | b'/' | b'\\' | b' ' | b'%' | b'<' | b'>' | b'[' | b']' | b'#' | b'_'
        | b'&' | b'$' => Some(byte),
        _ => None,
    }
}

fn scan_octal(
    data: &[u8],
    is_eof: bool,
    first: u8,
    idx: &mut usize,
    out: &mut Vec<u8>,
) -> Option<Scan<Vec<u8>>> {
    let sav = *idx - 1;
    let mut val = u16::from(first - b'0');
    for _ in 0..2 {
        let Some(&next) = data.get(*idx) else {
            return Some(if is_eof {
                Scan::NotMine
            } else {
                Scan::NeedMore
            });
        };
        if (b'0'..=b'7').contains(&next) {
            val = val * 8 + u16::from(next - b'0');
            *idx += 1;
        } else {
            break;
        }
    }
    if val > 255 {
        out.push(b'\\');
        *idx = sav;
    } else {
        out.push(val as u8);
    }
    None
}

fn scan_escape(
    data: &[u8],
    is_eof: bool,
    idx: &mut usize,
    out: &mut Vec<u8>,
) -> Option<Scan<Vec<u8>>> {
    let Some(&esc) = data.get(*idx) else {
        return Some(if is_eof {
            Scan::NotMine
        } else {
            Scan::NeedMore
        });
    };
    *idx += 1;
    if let Some(mapped) = escape_byte(esc) {
        out.push(mapped);
        return None;
    }
    if (b'0'..=b'7').contains(&esc) {
        return scan_octal(data, is_eof, esc, idx, out);
    }
    if esc == b'\n' || esc == b'\r' {
        let Some(&next) = data.get(*idx) else {
            return Some(if is_eof {
                Scan::NotMine
            } else {
                Scan::NeedMore
            });
        };
        if next == b'\n' || next == b'\r' {
            *idx += 1;
        }
        return None;
    }
    Some(Scan::NotMine)
}

/// Scans a PDF literal string starting at byte 0, returning raw bytes and bytes consumed.
pub fn scan(data: &[u8], is_eof: bool) -> Scan<Vec<u8>> {
    if data.is_empty() {
        return if is_eof {
            Scan::NotMine
        } else {
            Scan::NeedMore
        };
    }
    let mut idx = 1usize;
    let mut parens = 1usize;
    let mut out = Vec::new();
    loop {
        let Some(&byte) = data.get(idx) else {
            return if is_eof {
                Scan::NotMine
            } else {
                Scan::NeedMore
            };
        };
        idx += 1;
        match byte {
            b'(' => {
                let Some(next) = parens.checked_add(1) else {
                    return Scan::NotMine;
                };
                parens = next;
                out.push(b'(');
            }
            b')' => {
                parens -= 1;
                if parens == 0 {
                    return Scan::Done(out, idx);
                }
                out.push(b')');
            }
            b'\\' => {
                if let Some(early) = scan_escape(data, is_eof, &mut idx, &mut out) {
                    return early;
                }
            }
            _ => out.push(byte),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_literal_strings_and_escapes() {
        assert_eq!(scan(b"()tail", true), Scan::Done(Vec::new(), 2));
        assert_eq!(
            scan(b"(hello (nested) world)!", true),
            Scan::Done(b"hello (nested) world".to_vec(), 22)
        );
        assert_eq!(
            scan(b"(\\n\\r\\t\\b\\f\\(\\)\\\\)", true),
            Scan::Done(b"\n\r\t\x08\x0c()\\".to_vec(), 18)
        );
        assert_eq!(scan(b"x\\\n )", true), Scan::Done(b" ".to_vec(), 5));
        assert_eq!(scan(b"x\\\n\n)", true), Scan::Done(Vec::new(), 5));
        assert_eq!(
            scan(b"(hello \\1\\2\\3\\4)", true),
            Scan::Done(b"hello \x01\x02\x03\x04".to_vec(), 16)
        );
        assert_eq!(scan(b"(\\101)", true), Scan::Done(b"A".to_vec(), 6));
        assert_eq!(scan(b"(\\777)", true), Scan::Done(b"\\777".to_vec(), 6));
    }

    #[test]
    fn declines_truncated_and_unknown_escapes() {
        assert_eq!(scan(b"", true), Scan::NotMine);
        assert_eq!(scan(b"(abc", true), Scan::NotMine);
        assert_eq!(scan(b"(abc", false), Scan::NeedMore);
        assert_eq!(scan(b"(\\y)", true), Scan::NotMine);
    }
}
