//! PDF hex string scanner matching `read_hex_string_from_stream`.

use crate::filters::is_pdf_whitespace;
use crate::scan::Scan;

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Scans a PDF hex string starting at byte 0, returning decoded bytes and bytes consumed.
pub fn scan(data: &[u8], is_eof: bool) -> Scan<Vec<u8>> {
    if data.is_empty() {
        return if is_eof {
            Scan::NotMine
        } else {
            Scan::NeedMore
        };
    }
    let mut idx = 1usize;
    let mut out = Vec::new();
    let mut high: Option<u8> = None;
    loop {
        let Some(&byte) = data.get(idx) else {
            return if is_eof {
                Scan::NotMine
            } else {
                Scan::NeedMore
            };
        };
        idx += 1;
        if byte == b'>' {
            if let Some(hi) = high {
                out.push(hi << 4);
            }
            return Scan::Done(out, idx);
        }
        if is_pdf_whitespace(byte) {
            continue;
        }
        let Some(nibble) = hex_nibble(byte) else {
            return Scan::NotMine;
        };
        if let Some(hi) = high.take() {
            out.push((hi << 4) | nibble);
        } else {
            high = Some(nibble);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_hex_strings() {
        assert_eq!(scan(b"<> /Next", true), Scan::Done(Vec::new(), 2));
        assert_eq!(scan(b"a1>", true), Scan::Done(b"\x10".to_vec(), 3));
        assert_eq!(scan(b"<414>", true), Scan::Done(b"A@".to_vec(), 5));
        assert_eq!(
            scan(b"<4 1\x00\t\n\x0c\r 42>/Next", true),
            Scan::Done(b"AB".to_vec(), 13)
        );
    }

    #[test]
    fn declines_truncated_and_invalid_hex() {
        assert_eq!(scan(b"", true), Scan::NotMine);
        assert_eq!(scan(b"<41", true), Scan::NotMine);
        assert_eq!(scan(b"<41", false), Scan::NeedMore);
        assert_eq!(scan(b"<41 4G>", true), Scan::NotMine);
        assert_eq!(scan(b"<41\x0b42>", true), Scan::NotMine);
    }
}
