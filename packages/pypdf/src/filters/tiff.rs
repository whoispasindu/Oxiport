//! TIFF horizontal differencing predictor matching `Predictor.decode` for predictor 2.

use crate::stop::{Found, Stop, Watch};

/// Reverses TIFF horizontal differencing for `bpp >= 1`.
pub fn decode(data: &[u8], columns: usize, row_length: usize, watch: &mut Watch) -> Found<Vec<u8>> {
    if columns == 0 || row_length == 0 {
        return Err(Stop::NotMine);
    }
    let bpp = row_length / columns;
    if bpp == 0 {
        return Err(Stop::NotMine);
    }
    let mut out = data.to_vec();
    for row in out.chunks_mut(row_length) {
        watch.step()?;
        for i in bpp..row.len() {
            let left = *row.get(i - bpp).ok_or(Stop::NotMine)?;
            let cell = row.get_mut(i).ok_or(Stop::NotMine)?;
            *cell = cell.wrapping_add(left);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_tiff_rows_and_partial_tail() {
        let mut watch = Watch::default();
        let data = b"\x0a\x14\x1e\x1e\x1e\x1e\x0b\x15\x1f\x1e\x1e\x1e";
        let expected = b"\x0a\x14\x1e\x28\x32\x3c\x0b\x15\x1f\x29\x33\x3d";
        assert_eq!(decode(data, 2, 6, &mut watch).ok(), Some(expected.to_vec()));

        let partial = b"\x01\x02\x03\x04\x05";
        assert_eq!(
            decode(partial, 3, 3, &mut watch).ok(),
            Some(vec![1, 3, 6, 4, 9])
        );
    }

    #[test]
    fn declines_zero_params_and_low_bpp() {
        let mut watch = Watch::default();
        assert!(matches!(
            decode(b"\x01", 0, 1, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x01", 1, 0, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x01", 8, 1, &mut watch),
            Err(Stop::NotMine)
        ));
    }
}
