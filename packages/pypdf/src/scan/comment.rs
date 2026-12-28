//! PDF comment scanners matching `skip_over_comment` and `skip_over_comments`.

use crate::scan::{Scan, whitespace};

/// Skips a single `%...\r` or `%...\n` comment, declining if EOF is hit before a line break.
pub fn skip_one(data: &[u8], is_eof: bool) -> Scan<()> {
    let Some(&first) = data.first() else {
        return if is_eof {
            Scan::Done((), 0)
        } else {
            Scan::NeedMore
        };
    };
    if first != b'%' {
        return Scan::Done((), 0);
    }
    let Some(rest) = data.get(1..) else {
        return if is_eof {
            Scan::NotMine
        } else {
            Scan::NeedMore
        };
    };
    if let Some(rel) = rest.iter().position(|&b| b == b'\n' || b == b'\r') {
        Scan::Done((), rel + 2)
    } else if is_eof {
        Scan::NotMine
    } else {
        Scan::NeedMore
    }
}

/// Skips consecutive leading comments and following whitespace up to `limit`.
pub fn skip_many(data: &[u8], is_eof: bool, limit: Option<usize>) -> Scan<()> {
    let mut idx = 0usize;
    let mut count = 0usize;
    loop {
        let Some(&byte) = data.get(idx) else {
            return if is_eof {
                Scan::Done((), idx)
            } else {
                Scan::NeedMore
            };
        };
        if byte != b'%' {
            return Scan::Done((), idx);
        }
        if limit.is_some_and(|max| count >= max) {
            return Scan::NotMine;
        }
        let Some(slice) = data.get(idx..) else {
            return Scan::NotMine;
        };
        match skip_one(slice, is_eof) {
            Scan::Done((), used) => idx += used,
            Scan::NeedMore => return Scan::NeedMore,
            Scan::NotMine => return Scan::NotMine,
        }
        let Some(after) = data.get(idx..) else {
            return Scan::NotMine;
        };
        match whitespace::read_non_whitespace(after, is_eof) {
            Scan::Done(Some(_), used) => {
                idx += used - 1;
                count += 1;
            }
            Scan::Done(None, used) => {
                return Scan::Done((), idx + used - 1);
            }
            Scan::NeedMore => return Scan::NeedMore,
            Scan::NotMine => return Scan::NotMine,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_single_comment() {
        assert_eq!(skip_one(b"", true), Scan::Done((), 0));
        assert_eq!(skip_one(b"42", true), Scan::Done((), 0));
        assert_eq!(skip_one(b"% hi\nrest", true), Scan::Done((), 5));
        assert_eq!(skip_one(b"% hi\r\nrest", true), Scan::Done((), 5));
        assert_eq!(skip_one(b"% hi", true), Scan::NotMine);
        assert_eq!(skip_one(b"% hi", false), Scan::NeedMore);
    }

    #[test]
    fn skips_multiple_comments_and_respects_limit() {
        assert_eq!(skip_many(b"42", true, None), Scan::Done((), 0));
        assert_eq!(
            skip_many(b"% c1\n \t% c2\r\n42", true, None),
            Scan::Done((), 13)
        );
        assert_eq!(skip_many(b"% comment\n", true, None), Scan::Done((), 9));
        assert_eq!(
            skip_many(b"% comment\r\n \t", true, None),
            Scan::Done((), 12)
        );
        assert_eq!(skip_many(b"% c1\n% c2\n42", true, Some(1)), Scan::NotMine);
        assert_eq!(skip_many(b"% c1\n42", true, Some(1)), Scan::Done((), 5));
        assert_eq!(skip_many(b"% c1\n42", true, Some(0)), Scan::NotMine);
        assert_eq!(skip_many(b"% truncated", true, None), Scan::NotMine);
    }
}
