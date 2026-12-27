//! TAR files. They begin with a file name, which can look like the signature of another format.

const SIGNATURE: usize = 257;
const HEADER: usize = 512;
const SUM: std::ops::Range<usize> = 148..156;

/// The place where a DOS header says where the program begins.
const PROGRAM: std::ops::Range<usize> = 60..64;

/// Whether the bytes have the signature of a TAR file.
pub fn is_tar(data: &[u8]) -> bool {
    let signature = data.get(SIGNATURE..SIGNATURE + 6);
    signature.is_some_and(|it| it == b"ustar\x00" || it == b"ustar ")
}

/// Whether the bytes begin with a TAR header, and the signature of another format in it can be a file name.
pub fn is_named_like_another(data: &[u8]) -> bool {
    is_tar(data) && has_name(data) && data.get(..HEADER).is_some_and(is_header)
}

/// Whether the sum in a header is right. Old programs added the bytes as signed numbers.
fn is_header(header: &[u8]) -> bool {
    let bytes = header.iter().enumerate();
    let (mut sum, mut high) = (0, 0);
    for (_, &byte) in bytes.filter(|(index, _)| !SUM.contains(index)) {
        sum += i64::from(byte);
        high += i64::from(!byte.is_ascii());
    }
    sum += SUM.len() as i64 * i64::from(b' ');
    octal(&header[SUM]).is_some_and(|found| found == sum || found == sum - 256 * high)
}

/// Reads a number like Python's `int` with base 8, after zeros and spaces are removed.
fn octal(field: &[u8]) -> Option<i64> {
    let is_padding = |byte: &u8| matches!(byte, 0 | b' ');
    let start = field.iter().position(|byte| !is_padding(byte))?;
    let end = field.iter().rposition(|byte| !is_padding(byte))? + 1;
    let text = std::str::from_utf8(&field[start..end]).ok()?;
    let text = text.trim_matches(|character| matches!(character, '\t'..='\r' | ' '));
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let short = digits
        .strip_prefix("0o")
        .or_else(|| digits.strip_prefix("0O"));
    let digits = short.map_or(digits, |rest| rest.strip_prefix('_').unwrap_or(rest));
    let mut value = 0;
    for part in digits.split('_') {
        if part.is_empty() {
            return None;
        }
        for digit in part.chars() {
            value = value * 8 + i64::from(digit.to_digit(8)?);
        }
    }
    Some(sign * value)
}

/// Whether a signature at the start is likely to be the name of a file.
fn has_name(data: &[u8]) -> bool {
    if data.starts_with(b"MZ") {
        return data[PROGRAM] == [0; 4] || super::is_text(data);
    }
    if let Some(version) = data.strip_prefix(b"%PDF-") {
        return !matches!(version, [major, b'.', minor, ..] if major.is_ascii_digit() && minor.is_ascii_digit());
    }
    let known = super::SIGNATURES.iter().map(|entry| entry.0);
    let mut names = known.filter(|it| super::is_word(it) && *it != b"dex\n");
    names.any(|name| data.starts_with(name))
}
