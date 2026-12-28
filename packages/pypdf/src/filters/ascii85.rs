//! ASCII85 stream decoder matching `ASCII85Decode.decode`.

use crate::filters::is_pdf_whitespace;
use crate::stop::{Found, Stop, Watch};

fn trim_pdf_whitespace(mut data: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = data.split_first() {
        if is_pdf_whitespace(first) {
            data = rest;
        } else {
            break;
        }
    }
    trim_end_pdf_whitespace(data)
}

fn trim_end_pdf_whitespace(mut data: &[u8]) -> &[u8] {
    while let Some((&last, rest)) = data.split_last() {
        if is_pdf_whitespace(last) {
            data = rest;
        } else {
            break;
        }
    }
    data
}

fn strip_adobe_markers(data: &[u8]) -> Found<&[u8]> {
    let trimmed = trim_pdf_whitespace(data);
    if trimmed.len() < 2 {
        return Err(Stop::NotMine);
    }
    if trimmed.len() == 2 {
        return if trimmed == b"~>" {
            Ok(&[])
        } else {
            Err(Stop::NotMine)
        };
    }
    let (&last, prefix) = trimmed.split_last().ok_or(Stop::NotMine)?;
    if last != b'>' {
        return Err(Stop::NotMine);
    }
    let before_gt = trim_end_pdf_whitespace(prefix);
    let (&tilde, without_end) = before_gt.split_last().ok_or(Stop::NotMine)?;
    if tilde != b'~' {
        return Err(Stop::NotMine);
    }
    if before_gt == b"<~" {
        return Ok(&[]);
    }
    Ok(without_end.strip_prefix(b"<~").unwrap_or(without_end))
}

fn flush_tail(acc: u64, group_len: usize, out: &mut Vec<u8>, limit: usize) -> Found<()> {
    let mut padded = acc;
    for _ in group_len..5 {
        padded = padded * 85 + 84;
    }
    let word = u32::try_from(padded).map_err(|_| Stop::NotMine)?;
    let emit = group_len - 1;
    if out
        .len()
        .checked_add(emit)
        .is_none_or(|total| total > limit)
    {
        return Err(Stop::NotMine);
    }
    let bytes = word.to_be_bytes();
    out.extend_from_slice(bytes.get(..emit).ok_or(Stop::NotMine)?);
    Ok(())
}

/// Decodes an Adobe ASCII85 stream up to `limit`, declining on missing EOD, bad digits or limits.
pub fn decode(data: &[u8], limit: usize, watch: &mut Watch) -> Found<Vec<u8>> {
    let body = strip_adobe_markers(data)?;
    let mut out = Vec::new();
    let mut acc = 0u64;
    let mut group_len = 0usize;
    for &byte in body {
        watch.step()?;
        if is_pdf_whitespace(byte) {
            continue;
        }
        if byte == b'z' {
            if group_len != 0 || out.len().checked_add(4).is_none_or(|total| total > limit) {
                return Err(Stop::NotMine);
            }
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if (b'!'..=b'u').contains(&byte) {
            acc = acc * 85 + u64::from(byte - b'!');
            group_len += 1;
            if group_len == 5 {
                let word = u32::try_from(acc).map_err(|_| Stop::NotMine)?;
                if out.len().checked_add(4).is_none_or(|total| total > limit) {
                    return Err(Stop::NotMine);
                }
                out.extend_from_slice(&word.to_be_bytes());
                acc = 0;
                group_len = 0;
            }
        } else {
            return Err(Stop::NotMine);
        }
    }
    if group_len > 0 {
        flush_tail(acc, group_len, &mut out, limit)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_valid_ascii85() {
        let mut watch = Watch::default();
        assert_eq!(decode(b"~>", 1024, &mut watch).ok(), Some(Vec::new()));
        assert_eq!(decode(b"<~~>", 1024, &mut watch).ok(), Some(Vec::new()));
        assert_eq!(decode(b"<~>", 1024, &mut watch).ok(), Some(Vec::new()));
        assert_eq!(
            decode(b"z~>", 1024, &mut watch).ok(),
            Some(vec![0, 0, 0, 0])
        );
        assert_eq!(
            decode(b"!!!!!~>", 1024, &mut watch).ok(),
            Some(vec![0, 0, 0, 0])
        );
        assert_eq!(
            decode(b"Cqa;:3k~\n>", 1024, &mut watch).ok(),
            Some(b"l\xbe`\x8d:".to_vec())
        );
        assert_eq!(
            decode(b"<~12345~>", 1024, &mut watch).ok(),
            Some(b"2i\x9b2".to_vec())
        );
        assert_eq!(decode(b"<~a~>", 1024, &mut watch).ok(), Some(Vec::new()));
    }

    #[test]
    fn declines_missing_end_overflow_and_limits() {
        let mut watch = Watch::default();
        assert!(matches!(
            decode(b"12345", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"<~u~>", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"<~12z45~>", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"<~v~>", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"<~abcdezzzzz~>", 10, &mut watch),
            Err(Stop::NotMine)
        ));
    }
}
