//! HPACK variable-length prefix integers (RFC 7541 Section 5.1).

/// Maximum continuation octets allowed by hpack's `VARINT_MAX_LENGTH`.
pub const VARINT_MAX_LENGTH: usize = 5;

/// Decodes a prefix integer, returning `(value, bytes_consumed)` or `None`.
pub fn decode(data: &[u8], prefix_bits: u8) -> Option<(u64, usize)> {
    if !(1..=8).contains(&prefix_bits) {
        return None;
    }
    let first = *data.first()?;
    let mask = 0xFFu8 >> (8 - prefix_bits);
    let max_number = u64::from(mask);
    let mut number = u64::from(first & mask);
    let mut index = 1usize;
    if number == max_number {
        let mut shift = 0u32;
        loop {
            let next_byte = *data.get(index)?;
            index += 1;
            let chunk = u64::from(next_byte & 0x7F).checked_shl(shift)?;
            number = number.checked_add(chunk)?;
            if next_byte < 128 {
                break;
            }
            shift = shift.checked_add(7)?;
            if index > VARINT_MAX_LENGTH {
                return None;
            }
        }
    }
    Some((number, index))
}

/// Appends `value` encoded with `prefix_bits` and `high_bits` in the first byte.
pub fn encode(mut value: usize, prefix_bits: u8, high_bits: u8, out: &mut Vec<u8>) {
    let max_number = usize::from(0xFFu8 >> (8 - prefix_bits));
    if value < max_number {
        out.push(high_bits | (value as u8));
        return;
    }
    out.push(high_bits | (max_number as u8));
    value -= max_number;
    while value >= 128 {
        out.push(((value & 127) as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn encodes_and_decodes_rfc_examples() {
        let cases: &[(usize, u8, u8, &[u8])] = &[
            (10, 5, 0x00, b"\x0a"),
            (1337, 5, 0x00, b"\x1f\x9a\x0a"),
            (42, 8, 0x00, b"\x2a"),
            (0, 7, 0x80, b"\x80"),
            (127, 7, 0x80, b"\xff\x00"),
        ];
        for &(value, bits, high, expected) in cases {
            let mut out = Vec::new();
            encode(value, bits, high, &mut out);
            assert_eq!(out, expected);
            assert_eq!(decode(&out, bits), Some((value as u64, expected.len())));
        }
    }

    #[test]
    fn checks_truncation_and_length_limit() {
        assert_eq!(decode(b"", 8), None);
        assert_eq!(decode(b"\x1f", 5), None);
        assert_eq!(decode(b"\xff\xff\xff\xff\xff\xff", 5), None);
        assert_eq!(
            decode(b"\x1f\x80\x80\x80\x80\x01", 5),
            Some((31 + (1u64 << 28), 6))
        );
    }
}
