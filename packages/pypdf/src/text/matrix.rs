//! Matrix multiplication and orientation helpers matching `_text_extraction`.

use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt, PyList};

use crate::stop::{Found, Stop};

/// Largest magnitude for which `i64 as f64` is exact with no rounding.
const MAX_EXACT_F64_INT: u64 = 1 << 53;

/// Exact Python `float` or `int` scalar preserving Python's `int` vs `float` result type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Num {
    Float(f64),
    Int(i64),
}

impl Num {
    /// Extracts an exact Python `float` or exact `int` (not `bool` or subclass).
    pub fn from_py(obj: &Bound<'_, PyAny>) -> Found<Self> {
        if let Ok(val) = obj.cast_exact::<PyFloat>() {
            return Ok(Self::Float(val.value()));
        }
        if obj.is_exact_instance_of::<PyInt>() {
            return obj
                .extract::<i64>()
                .map(Self::Int)
                .map_err(|_| Stop::NotMine);
        }
        Err(Stop::NotMine)
    }

    /// Converts to `f64`, matching Python's `int -> float` conversion.
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Float(v) => v,
            Self::Int(i) => i as f64,
        }
    }

    /// Converts to `f64`, declining integers whose magnitude exceeds 2^53.
    pub fn as_exact_f64(self) -> Found<f64> {
        match self {
            Self::Float(v) => Ok(v),
            Self::Int(i) if i.unsigned_abs() <= MAX_EXACT_F64_INT => Ok(i as f64),
            Self::Int(_) => Err(Stop::NotMine),
        }
    }

    /// Converts back to an exact Python `float` or `int`.
    pub fn into_py<'py>(self, py: Python<'py>) -> Bound<'py, PyAny> {
        match self {
            Self::Float(v) => PyFloat::new(py, v).into_any(),
            Self::Int(i) => match i.into_pyobject(py) {
                Ok(val) => val.into_any(),
                Err(never) => match never {},
            },
        }
    }

    /// Python `*` preserving `int * int -> int` and IEEE 754 float order.
    pub fn mul(self, rhs: Self) -> Found<Self> {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => a.checked_mul(b).map(Self::Int).ok_or(Stop::NotMine),
            _ => Ok(Self::Float(self.as_f64() * rhs.as_f64())),
        }
    }

    /// Python `+` preserving `int + int -> int` and IEEE 754 float order.
    pub fn add(self, rhs: Self) -> Found<Self> {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => a.checked_add(b).map(Self::Int).ok_or(Stop::NotMine),
            _ => Ok(Self::Float(self.as_f64() + rhs.as_f64())),
        }
    }

    /// Python `-` preserving `int - int -> int` and IEEE 754 float order.
    pub fn sub(self, rhs: Self) -> Found<Self> {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => a.checked_sub(b).map(Self::Int).ok_or(Stop::NotMine),
            _ => Ok(Self::Float(self.as_f64() - rhs.as_f64())),
        }
    }

    /// Python `self ** 2`, declining on finite float overflow or `i64` overflow.
    pub fn square(self) -> Found<Self> {
        match self {
            Self::Int(i) => i.checked_mul(i).map(Self::Int).ok_or(Stop::NotMine),
            Self::Float(v) => {
                let sq = v * v;
                if v.is_finite() && sq.is_infinite() {
                    return Err(Stop::NotMine);
                }
                Ok(Self::Float(sq))
            }
        }
    }

    /// Python `<` comparison, declining mixed comparisons when `int` loses precision in `f64`.
    pub fn lt(self, rhs: Self) -> Found<bool> {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => Ok(a < b),
            (Self::Float(a), Self::Float(b)) => Ok(a < b),
            _ => Ok(self.as_exact_f64()? < rhs.as_exact_f64()?),
        }
    }

    /// Python `>` comparison, declining mixed comparisons when `int` loses precision in `f64`.
    pub fn gt(self, rhs: Self) -> Found<bool> {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => Ok(a > b),
            (Self::Float(a), Self::Float(b)) => Ok(a > b),
            _ => Ok(self.as_exact_f64()? > rhs.as_exact_f64()?),
        }
    }
}

/// Extracts the first 6 elements of an exact Python `list` as `Num`.
pub fn extract_matrix(obj: &Bound<'_, PyAny>) -> Found<[Num; 6]> {
    let list = obj.cast_exact::<PyList>().map_err(|_| Stop::NotMine)?;
    if list.len() < 6 {
        return Err(Stop::NotMine);
    }
    Ok([
        Num::from_py(&list.get_item(0)?)?,
        Num::from_py(&list.get_item(1)?)?,
        Num::from_py(&list.get_item(2)?)?,
        Num::from_py(&list.get_item(3)?)?,
        Num::from_py(&list.get_item(4)?)?,
        Num::from_py(&list.get_item(5)?)?,
    ])
}

/// Multiplies two 6-element PDF affine matrices with the exact Python operation order.
pub fn mult_nums(m: &[Num; 6], n: &[Num; 6]) -> Found<[Num; 6]> {
    Ok([
        m[0].mul(n[0])?.add(m[1].mul(n[2])?)?,
        m[0].mul(n[1])?.add(m[1].mul(n[3])?)?,
        m[2].mul(n[0])?.add(m[3].mul(n[2])?)?,
        m[2].mul(n[1])?.add(m[3].mul(n[3])?)?,
        m[4].mul(n[0])?.add(m[5].mul(n[2])?)?.add(n[4])?,
        m[4].mul(n[1])?.add(m[5].mul(n[3])?)?.add(n[5])?,
    ])
}

/// Computes orientation (0, 90, 180 or 270) from `m[3]` and `m[1]`.
pub fn orient_nums(m: &[Num; 6]) -> i32 {
    match m[3] {
        Num::Float(v) if v > 1e-6 => return 0,
        Num::Float(v) if v < -1e-6 => return 180,
        Num::Int(i) if i > 0 => return 0,
        Num::Int(i) if i < 0 => return 180,
        _ => {}
    }
    match m[1] {
        Num::Float(v) if v > 0.0 => 90,
        Num::Int(i) if i > 0 => 90,
        _ => 270,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplies_matrices_preserving_types_and_ieee_order() {
        let m = [
            Num::Float(1.5),
            Num::Float(2.0),
            Num::Float(-0.5),
            Num::Float(3.0),
            Num::Float(10.0),
            Num::Float(20.0),
        ];
        let n = [
            Num::Float(0.25),
            Num::Float(-1.0),
            Num::Float(4.0),
            Num::Float(0.5),
            Num::Float(100.0),
            Num::Float(-50.0),
        ];
        let got = mult_nums(&m, &n);
        assert_eq!(
            got.ok(),
            Some([
                Num::Float(1.5 * 0.25 + 2.0 * 4.0),
                Num::Float(-1.5 + 2.0 * 0.5),
                Num::Float(-0.5 * 0.25 + 3.0 * 4.0),
                Num::Float(0.5 + 3.0 * 0.5),
                Num::Float((10.0 * 0.25 + 20.0 * 4.0) + 100.0),
                Num::Float((-10.0 + 20.0 * 0.5) + -50.0),
            ])
        );
        let mi = [
            Num::Int(1),
            Num::Int(0),
            Num::Int(0),
            Num::Int(1),
            Num::Int(3),
            Num::Int(4),
        ];
        let ni = [
            Num::Int(2),
            Num::Int(0),
            Num::Int(0),
            Num::Int(2),
            Num::Int(5),
            Num::Int(6),
        ];
        assert_eq!(
            mult_nums(&mi, &ni).ok(),
            Some([
                Num::Int(2),
                Num::Int(0),
                Num::Int(0),
                Num::Int(2),
                Num::Int(11),
                Num::Int(14),
            ])
        );
    }

    #[test]
    fn computes_all_four_orientations() {
        let z = Num::Float(0.0);
        assert_eq!(orient_nums(&[z, z, z, Num::Float(1.0), z, z]), 0);
        assert_eq!(orient_nums(&[z, z, z, Num::Float(-1.0), z, z]), 180);
        assert_eq!(orient_nums(&[z, Num::Float(1.0), z, z, z, z]), 90);
        assert_eq!(orient_nums(&[z, Num::Float(-1.0), z, z, z, z]), 270);
        assert_eq!(orient_nums(&[z, z, z, Num::Float(1e-6), z, z]), 270);
        assert_eq!(
            orient_nums(&[z, Num::Float(1.0), z, Num::Float(f64::NAN), z, z]),
            90
        );
    }
}
