//! Excel column letters and cell coordinates.

use crate::stop::{Found, Stop};
use crate::write::number::write_decimal_i64;

/// Maximum valid 1-based Excel column index (`ZZZ`).
const MAX_COLUMN: i64 = 18_278;

/// Whether `col` is a valid 1-based Excel column index.
pub fn is_valid_column(col: i64) -> bool {
    (1..=MAX_COLUMN).contains(&col)
}

/// Writes the 1-based Excel column letters (`A` to `ZZZ`) into `out`.
pub fn write_column_letter(out: &mut Vec<u8>, col: i64) -> Found<()> {
    if !is_valid_column(col) {
        return Err(Stop::NotMine);
    }
    let mut bytes = [0u8; 3];
    let mut idx = bytes.len();
    let mut n = col as u32;
    while n > 0 {
        n -= 1;
        idx = idx.saturating_sub(1);
        if let Some(slot) = bytes.get_mut(idx) {
            *slot = b'A' + (n % 26) as u8;
        }
        n /= 26;
    }
    if let Some(slice) = bytes.get(idx..) {
        out.extend_from_slice(slice);
    }
    Ok(())
}

/// Writes an Excel cell coordinate such as `B1` into `out`.
pub fn write_coordinate(out: &mut Vec<u8>, col: i64, row: i64) -> Found<()> {
    write_column_letter(out, col)?;
    write_decimal_i64(out, row);
    Ok(())
}
