//! Removal of binary-encoded `\pict` groups.

use crate::stop::{Found, Stop, Watch};

/// Maximum number of ASCII digits accepted for a `\bin` length.
const MAX_BIN_DIGITS: usize = 18;

/// Bytes whose characters are counted at once.
const COUNT_BLOCK: usize = 1024;

/// Removes `\pict` groups from RTF text that contains both `\pict` and `\bin`.
pub fn remove_pict_groups(text: &str, watch: &mut Option<&mut Watch>) -> Found<String> {
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    let mut in_pict = false;
    while pos < text.len() {
        tick(watch)?;
        if !in_pict {
            let rest = text.get(pos..).unwrap_or("");
            if let Some(rel) = rest.find("\\pict") {
                out.push_str(rest.get(..rel).unwrap_or(""));
                pos = pos.saturating_add(rel).saturating_add(5);
                in_pict = true;
            } else {
                out.push_str(rest);
                break;
            }
        } else {
            (pos, in_pict) = skip_in_pict(text, pos, watch)?;
        }
    }
    Ok(out)
}

fn skip_in_pict(
    text: &str,
    mut pos: usize,
    watch: &mut Option<&mut Watch>,
) -> Found<(usize, bool)> {
    let bytes = text.as_bytes();
    while let Some(&byte) = bytes.get(pos) {
        if byte == b'}' {
            return Ok((pos + 1, false));
        }
        if byte == b'\\' && text.get(pos..).is_some_and(|s| s.starts_with("\\bin")) {
            let (after_digits, count) = read_bin_length(text, pos + 4)?;
            pos = skip_chars(text, after_digits, count, watch)?;
            return Ok((pos, true));
        }
        pos += 1;
        if pos.is_multiple_of(4096) {
            tick(watch)?;
        }
    }
    Ok((text.len(), true))
}

fn read_bin_length(text: &str, start: usize) -> Found<(usize, u64)> {
    let bytes = text.as_bytes();
    let mut pos = start;
    let mut count: u64 = 0;
    let mut digits = 0usize;
    while let Some(&byte) = bytes.get(pos) {
        if byte.is_ascii_digit() {
            digits += 1;
            if digits > MAX_BIN_DIGITS {
                return Err(Stop::NotMine);
            }
            count = count
                .checked_mul(10)
                .and_then(|n| n.checked_add(u64::from(byte - b'0')))
                .ok_or(Stop::NotMine)?;
            pos += 1;
        } else {
            break;
        }
    }
    if text
        .get(pos..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|ch| !ch.is_ascii() && ch.is_numeric())
    {
        return Err(Stop::NotMine);
    }
    if digits == 0 {
        return Err(Stop::NotMine);
    }
    Ok((pos, count))
}

fn skip_chars(
    text: &str,
    mut pos: usize,
    count: u64,
    watch: &mut Option<&mut Watch>,
) -> Found<usize> {
    let bytes = text.as_bytes();
    let mut remaining = count;
    while let Some(block) = bytes.get(pos..pos.saturating_add(COUNT_BLOCK)) {
        tick(watch)?;
        let starts = count_chars(block);
        if starts > remaining {
            break;
        }
        remaining -= starts;
        pos += COUNT_BLOCK;
    }
    while let Some(&byte) = bytes.get(pos) {
        if starts_char(byte) {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
        }
        pos += 1;
    }
    Ok(pos)
}

fn count_chars(block: &[u8]) -> u64 {
    if block.is_ascii() {
        return block.len() as u64;
    }
    block
        .chunks(128)
        .map(|part| {
            let starts: u8 = part.iter().map(|&byte| u8::from(starts_char(byte))).sum();
            u64::from(starts)
        })
        .sum()
}

fn starts_char(byte: u8) -> bool {
    byte & 0xC0 != 0x80
}

fn tick(watch: &mut Option<&mut Watch>) -> Found<()> {
    if let Some(watch) = watch {
        watch.step()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::remove_pict_groups;
    use crate::stop::Stop;

    #[test]
    fn strips_binary_pict_group() {
        let input = r"{\rtf1 before{\pict\bin4}abc}after}";
        let result = remove_pict_groups(input, &mut None);
        assert_eq!(result.ok().as_deref(), Some(r"{\rtf1 before{after}"));
    }

    #[test]
    fn counts_characters_not_bytes() {
        let input = r"{\rtf1{\pict\bin2é€}ok}";
        let result = remove_pict_groups(input, &mut None);
        assert_eq!(result.ok().as_deref(), Some(r"{\rtf1{ok}"));
    }

    #[test]
    fn counts_characters_across_blocks() {
        for size in [340, 341, 342, 1023, 1024, 1025, 5000] {
            let data = "€".repeat(size);
            let input = format!(r"{{\pict\bin{size}{data}}}é");
            let result = remove_pict_groups(&input, &mut None);
            assert_eq!(result.ok().as_deref(), Some("{é"));
        }
    }

    #[test]
    fn bin_before_pict_stays_literal() {
        let input = r"{\rtf1 \bin3abc{\pict xyz}end}";
        let result = remove_pict_groups(input, &mut None);
        assert_eq!(result.ok().as_deref(), Some(r"{\rtf1 \bin3abc{end}"));
    }

    #[test]
    fn declines_missing_and_non_ascii_and_long_digits() {
        assert!(matches!(
            remove_pict_groups(r"{\pict\bin abc}", &mut None),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            remove_pict_groups("{\\pict\\bin\u{0662}ab}", &mut None),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            remove_pict_groups(r"{\pict\bin1234567890123456789}", &mut None),
            Err(Stop::NotMine)
        ));
    }

    #[test]
    fn handles_bin_past_end() {
        let input = r"{\rtf1{\pict\bin999999short";
        let result = remove_pict_groups(input, &mut None);
        assert_eq!(result.ok().as_deref(), Some(r"{\rtf1{"));
    }
}
