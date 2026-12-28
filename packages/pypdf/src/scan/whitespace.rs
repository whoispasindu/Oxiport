//! PDF whitespace skipping matching `read_non_whitespace`.

use crate::filters::is_pdf_whitespace;
use crate::scan::Scan;

/// Skips leading PDF whitespace and returns the first non-whitespace byte, if any.
pub fn read_non_whitespace(data: &[u8], is_eof: bool) -> Scan<Option<u8>> {
    for (idx, &byte) in data.iter().enumerate() {
        if !is_pdf_whitespace(byte) {
            return Scan::Done(Some(byte), idx + 1);
        }
    }
    if is_eof {
        Scan::Done(None, data.len())
    } else {
        Scan::NeedMore
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_pdf_whitespace() {
        assert_eq!(
            read_non_whitespace(b" \t\n\r\x0c\x00A", true),
            Scan::Done(Some(b'A'), 7)
        );
        assert_eq!(read_non_whitespace(b"A", true), Scan::Done(Some(b'A'), 1));
        assert_eq!(read_non_whitespace(b"   ", true), Scan::Done(None, 3));
        assert_eq!(read_non_whitespace(b"   ", false), Scan::NeedMore);
        assert_eq!(
            read_non_whitespace(b"\x0bA", true),
            Scan::Done(Some(b'\x0b'), 1)
        );
    }
}
