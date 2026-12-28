//! PNG row predictor decoder matching `Predictor._decode_png_prediction`.

use crate::stop::{Found, Stop, Watch};

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let left_i = i32::from(left);
    let up_i = i32::from(up);
    let up_left_i = i32::from(up_left);
    let dl = up_i - up_left_i;
    let du = left_i - up_left_i;
    let dul = (dl + du).abs();
    let dl = dl.abs();
    let du = du.abs();
    if dl <= du && dl <= dul {
        left
    } else if du <= dul {
        up
    } else {
        up_left
    }
}

fn unfilter_sub(src: &[u8], cur: &mut [u8], bpp: usize) -> Found<()> {
    cur.copy_from_slice(src);
    for i in bpp..cur.len() {
        let left = *cur.get(i - bpp).ok_or(Stop::NotMine)?;
        let cell = cur.get_mut(i).ok_or(Stop::NotMine)?;
        *cell = cell.wrapping_add(left);
    }
    Ok(())
}

fn unfilter_up(src: &[u8], prev: &[u8], cur: &mut [u8]) {
    for ((dst, &raw), &above) in cur.iter_mut().zip(src).zip(prev) {
        *dst = raw.wrapping_add(above);
    }
}

fn unfilter_average(src: &[u8], prev: &[u8], cur: &mut [u8], bpp: usize) -> Found<()> {
    for i in 0..bpp {
        let raw = *src.get(i).ok_or(Stop::NotMine)?;
        let above = *prev.get(i).ok_or(Stop::NotMine)?;
        *cur.get_mut(i).ok_or(Stop::NotMine)? = raw.wrapping_add(above >> 1);
    }
    for i in bpp..cur.len() {
        let raw = *src.get(i).ok_or(Stop::NotMine)?;
        let left = *cur.get(i - bpp).ok_or(Stop::NotMine)?;
        let above = *prev.get(i).ok_or(Stop::NotMine)?;
        let avg = ((u16::from(left) + u16::from(above)) >> 1) as u8;
        *cur.get_mut(i).ok_or(Stop::NotMine)? = raw.wrapping_add(avg);
    }
    Ok(())
}

fn unfilter_paeth(src: &[u8], prev: &[u8], cur: &mut [u8], bpp: usize) -> Found<()> {
    for i in 0..bpp {
        let raw = *src.get(i).ok_or(Stop::NotMine)?;
        let above = *prev.get(i).ok_or(Stop::NotMine)?;
        *cur.get_mut(i).ok_or(Stop::NotMine)? = raw.wrapping_add(above);
    }
    for i in bpp..cur.len() {
        let raw = *src.get(i).ok_or(Stop::NotMine)?;
        let left = *cur.get(i - bpp).ok_or(Stop::NotMine)?;
        let above = *prev.get(i).ok_or(Stop::NotMine)?;
        let up_left = *prev.get(i - bpp).ok_or(Stop::NotMine)?;
        *cur.get_mut(i).ok_or(Stop::NotMine)? = raw.wrapping_add(paeth(left, above, up_left));
    }
    Ok(())
}

fn unfilter_row(filter: u8, src: &[u8], prev: &[u8], cur: &mut [u8], bpp: usize) -> Found<()> {
    match filter {
        0 => cur.copy_from_slice(src),
        1 => unfilter_sub(src, cur, bpp)?,
        2 => unfilter_up(src, prev, cur),
        3 => unfilter_average(src, prev, cur, bpp)?,
        4 => unfilter_paeth(src, prev, cur, bpp)?,
        _ => return Err(Stop::NotMine),
    }
    Ok(())
}

/// Reverses PNG row filters for rectangular data with `bpp >= 1`.
pub fn decode(data: &[u8], columns: usize, row_length: usize, watch: &mut Watch) -> Found<Vec<u8>> {
    if columns == 0 || row_length < 2 {
        return Err(Stop::NotMine);
    }
    let payload_len = row_length - 1;
    let bpp = payload_len / columns;
    if bpp == 0 || bpp > payload_len || !data.len().is_multiple_of(row_length) {
        return Err(Stop::NotMine);
    }
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let num_rows = data.len() / row_length;
    let total = num_rows.checked_mul(payload_len).ok_or(Stop::NotMine)?;
    let mut out = vec![0u8; total];
    let zeros = vec![0u8; payload_len];
    for (row_idx, chunk) in data.chunks_exact(row_length).enumerate() {
        watch.step()?;
        let (&filter, src) = chunk.split_first().ok_or(Stop::NotMine)?;
        if row_idx == 0 {
            let cur = out.get_mut(..payload_len).ok_or(Stop::NotMine)?;
            unfilter_row(filter, src, &zeros, cur, bpp)?;
        } else {
            let split = row_idx * payload_len;
            let (before, after) = out.split_at_mut_checked(split).ok_or(Stop::NotMine)?;
            let prev = before.get(split - payload_len..).ok_or(Stop::NotMine)?;
            let cur = after.get_mut(..payload_len).ok_or(Stop::NotMine)?;
            unfilter_row(filter, src, prev, cur, bpp)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_all_five_png_filters() {
        let mut watch = Watch::default();
        let data = b"\x01\x0a\x14\x1e\x1e\x1e\x1e\x02\x01\x01\x01\x01\x01\x01";
        let expected = b"\x0a\x14\x1e\x28\x32\x3c\x0b\x15\x1f\x29\x33\x3d";
        assert_eq!(decode(data, 2, 7, &mut watch).ok(), Some(expected.to_vec()));

        let avg_and_paeth = [0u8, 10, 20, 30, 40, 3, 5, 5, 5, 5, 4, 1, 1, 1, 1];
        assert_eq!(
            decode(&avg_and_paeth, 4, 5, &mut watch).ok(),
            Some(vec![10, 20, 30, 40, 10, 20, 30, 40, 11, 21, 31, 41])
        );
    }

    #[test]
    fn declines_non_rectangular_low_bpp_and_bad_filter() {
        let mut watch = Watch::default();
        assert!(matches!(
            decode(b"\x00\x01", 2, 3, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x00\x01", 8, 2, &mut watch),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            decode(b"\x05\x01\x02", 2, 3, &mut watch),
            Err(Stop::NotMine)
        ));
    }
}
