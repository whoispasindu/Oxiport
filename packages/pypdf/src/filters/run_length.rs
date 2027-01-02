//! RunLength stream decoder matching `RunLengthDecode.decode`.

use crate::stop::{Found, Stop, Watch};

const EOD_MARKER: u8 = 128;

/// Decodes a RunLength stream up to `limit`, declining on warnings, truncation or overflow.
pub fn decode(data: &[u8], limit: usize, watch: &mut Watch) -> Found<Vec<u8>> {
    let mut out = Vec::new();
    let mut index = 0usize;
    loop {
        watch.step()?;
        let Some(&tag) = data.get(index) else {
            return Err(Stop::NotMine);
        };
        index += 1;
        if tag == EOD_MARKER {
            if index < data.len() {
                return Err(Stop::NotMine);
            }
            return Ok(out);
        }
        if tag < EOD_MARKER {
            let count = usize::from(tag) + 1;
            let end = index.checked_add(count).ok_or(Stop::NotMine)?;
            let literal = data.get(index..end).ok_or(Stop::NotMine)?;
            if out
                .len()
                .checked_add(count)
                .is_none_or(|total| total > limit)
            {
                return Err(Stop::NotMine);
            }
            out.extend_from_slice(literal);
            index = end;
        } else {
            let Some(&byte) = data.get(index) else {
                return Err(Stop::NotMine);
            };
            index += 1;
            let count = 257usize - usize::from(tag);
            if out
                .len()
                .checked_add(count)
                .is_none_or(|total| total > limit)
            {
                return Err(Stop::NotMine);
            }
            out.resize(out.len() + count, byte);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_literal_and_repeat_runs() {
        let mut watch = Watch::default();
        assert_eq!(decode(b"\x80", 1024, &mut watch).ok(), Some(Vec::new()));
        assert_eq!(
            decode(b"\x02ABC\xfeZ\x80", 1024, &mut watch).ok(),
            Some(b"ABCZZZ".to_vec())
        );
        assert_eq!(
            decode(b"\x81A\x80", 128, &mut watch).ok(),
            Some(vec![b'A'; 128])
        );
    }

    #[test]
    fn declines_warnings_and_limits() {
        let mut watch = Watch::default();
        assert!(matches!(decode(b"", 1024, &mut watch), Err(Stop::NotMine)));
        assert!(matches!(
            decode(b"\x00A", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x80\n", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x80extra", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x00A\xff", 1024, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x81A\x80", 127, &mut watch),
            Err(Stop::NotMine)
        ));
    }
}
