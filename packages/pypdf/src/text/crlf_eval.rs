//! Pure numeric evaluation for `crlf_space_check` matching Python float order.

use crate::stop::Found;
use crate::text::matrix::Num;

/// Parsed line-span baseline range along `axis_index`.
pub struct LineSpan {
    pub axis_index: i32,
    pub bounds: Option<(Num, Num)>,
}

/// Font and text width metrics passed to `crlf_space_check`.
pub struct Metrics {
    pub font_size: Num,
    pub str_widths: Num,
    pub spacewidth: Num,
    pub str_height: Num,
}

/// Combined matrix scale factors.
pub struct Scales {
    pub prev_x: f64,
    pub prev_y: f64,
    pub y: f64,
}

/// Computed geometric decision inputs for line-break and space insertion.
pub struct Decision {
    pub distance: f64,
    pub threshold: f64,
    pub moved_height: f64,
    pub moved_width: f64,
    pub axis_index: i32,
    pub axis: Num,
    pub scales: Scales,
}

/// Python's `min(a, b)` semantics for `f64` (returns `a` when equal or on `NaN` tie).
pub fn py_min_f64(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// Python's `min(a, b)` for `Num` values.
pub fn py_min_num(a: Num, b: Num) -> Found<Num> {
    Ok(if b.lt(a)? { b } else { a })
}

/// Python's `max(a, b)` for `Num` values.
pub fn py_max_num(a: Num, b: Num) -> Found<Num> {
    Ok(if b.gt(a)? { b } else { a })
}

/// Computes `math.sqrt(a**2 + b**2)` with Python overflow checking.
pub fn norm2(a: Num, b: Num) -> Found<f64> {
    let sum = a.square()?.add(b.square()?)?;
    Ok(sum.as_exact_f64()?.sqrt())
}

fn compute_distance(moved_height: f64, axis: Num, span: Option<&LineSpan>) -> Found<f64> {
    let Some(LineSpan {
        bounds: Some((lower, upper)),
        ..
    }) = span
    else {
        return Ok(moved_height.abs());
    };
    let ax = axis.as_exact_f64()?;
    let lo = lower.as_exact_f64()?;
    let hi = upper.as_exact_f64()?;
    if lo <= ax && ax <= hi {
        Ok(0.0)
    } else {
        Ok(py_min_f64((ax - lo).abs(), (ax - hi).abs()))
    }
}

/// Evaluates deltas, scales, baseline distance and line-break threshold.
pub fn evaluate(
    m_prev: &[Num; 6],
    m: &[Num; 6],
    orientation: i32,
    metrics: &Metrics,
    span: Option<&LineSpan>,
) -> Found<Decision> {
    let delta_x = m[4].sub(m_prev[4])?;
    let delta_y = m[5].sub(m_prev[5])?;
    let scales = Scales {
        prev_x: norm2(m_prev[0], m_prev[1])?,
        prev_y: norm2(m_prev[2], m_prev[3])?,
        y: norm2(m[2], m[3])?,
    };
    let (moved_height, moved_width, axis_index) = if orientation == 0 || orientation == 180 {
        (delta_y.as_exact_f64()?, delta_x.as_exact_f64()?, 5i32)
    } else {
        (delta_x.as_exact_f64()?, delta_y.as_exact_f64()?, 4i32)
    };
    let axis = if axis_index == 5 { m[5] } else { m[4] };
    let distance = compute_distance(moved_height, axis, span)?;
    let h_prev = metrics.str_height.as_exact_f64()? * scales.prev_y;
    let h_curr = metrics.font_size.as_exact_f64()? * scales.y;
    let threshold = 0.8 * py_min_f64(h_prev, h_curr);
    Ok(Decision {
        distance,
        threshold,
        moved_height,
        moved_width,
        axis_index,
        axis,
        scales,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stop::Stop;

    #[test]
    fn py_min_matches_python_nan_and_signed_zero() {
        assert!(py_min_f64(f64::NAN, 1.0).is_nan());
        assert_eq!(py_min_f64(1.0, f64::NAN), 1.0);
        assert!(py_min_f64(-0.0, 0.0).is_sign_negative());
        assert!(py_min_f64(0.0, -0.0).is_sign_positive());
        assert_eq!(py_min_f64(2.5, -1.0), -1.0);
    }

    #[test]
    fn norm2_declines_overflowing_float_square() {
        assert_eq!(norm2(Num::Float(3.0), Num::Float(4.0)).ok(), Some(5.0));
        assert!(matches!(
            norm2(Num::Float(1e200), Num::Float(0.0)),
            Err(Stop::NotMine)
        ));
    }
}
