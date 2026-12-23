//! Numbers with a fixed number of decimals, rounded exactly as Python's `%` operator does it.

use crate::input::EXACT;
use crate::line::Line;

/// More decimals than this are left to Python.
pub const MOST_PLACES: u32 = 22;

/// A decimal number, held as a count of its last decimal place.
#[derive(Clone, Copy)]
pub struct Fixed {
    is_negative: bool,
    units: u128,
    places: u32,
}

/// What a format string asks for.
#[derive(Clone, Copy)]
pub enum Style {
    /// `%.2f` and the like.
    Decimals(u32),
    /// `%d` and `%i`.
    Whole,
}

fn round_to_units(value: f64, places: u32) -> Option<u128> {
    let bits = value.to_bits();
    let raw_exponent = (bits >> 52 & 0x7ff) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let (mantissa, exponent) = match raw_exponent {
        0 => (fraction, -1074),
        0x7ff => return None,
        _ => (fraction | 1 << 52, raw_exponent - 1075),
    };
    let product = u128::from(mantissa) * 10u128.pow(places);
    if exponent >= 0 {
        let shift = exponent.unsigned_abs();
        return (product.leading_zeros() > shift).then(|| product << shift);
    }
    let shift = exponent.unsigned_abs();
    if shift >= 128 {
        return Some(0);
    }
    let units = product >> shift;
    let rest = product & ((1 << shift) - 1);
    let half = 1u128 << (shift - 1);
    let is_rounded_up = rest > half || (rest == half && units & 1 == 1);
    Some(units + u128::from(is_rounded_up))
}

/// Appends digits, with a point before the last `places` of them.
fn push_digits(units: u128, places: usize, out: &mut Line) {
    let mut digits = [b'0'; 48];
    let mut start = digits.len();
    let mut rest = units;
    let mut small = u64::try_from(rest).ok();
    let mut written = 0;
    while written <= places || small.map_or(rest > 0, |small| small > 0) {
        if written == places && places > 0 {
            start -= 1;
            digits[start] = b'.';
        }
        let digit = match &mut small {
            Some(small) => {
                let digit = *small % 10;
                *small /= 10;
                digit as u8
            }
            None => {
                let digit = rest % 10;
                rest /= 10;
                digit as u8
            }
        };
        start -= 1;
        digits[start] = b'0' + digit;
        written += 1;
    }
    out.push(str::from_utf8(&digits[start..]).unwrap_or_default());
}

impl Fixed {
    /// Rounds to the given number of decimals, half to even.
    pub fn round(value: f64, places: u32) -> Option<Self> {
        if places > MOST_PLACES {
            return None;
        }
        let units = round_to_units(value.abs(), places)?;
        Some(Self {
            is_negative: value.is_sign_negative(),
            units,
            places,
        })
    }

    /// Whether the number without its sign is at least this whole number.
    pub fn reaches(&self, bound: u128) -> bool {
        self.units / 10u128.pow(self.places) >= bound
    }

    /// The nearest floating point number, as Python reads the written number.
    pub fn to_float(self) -> Option<f64> {
        if self.units > u128::from(EXACT) {
            return None;
        }
        let value = self.units as f64 / 10f64.powi(self.places as i32);
        Some(if self.is_negative { -value } else { value })
    }

    /// The digits before and after the point, with the sign.
    pub fn to_line(self) -> Line {
        let mut out = Line::new();
        if self.is_negative {
            out.push("-");
        }
        push_digits(self.units, self.places as usize, &mut out);
        out
    }
}

impl Style {
    /// Reads a format string. `None` stands for one that only Python handles.
    pub fn read(format: &str) -> Option<Self> {
        if format == "%d" || format == "%i" {
            return Some(Self::Whole);
        }
        let digits = format.strip_prefix('%')?.trim_start_matches('0');
        let digits = digits.strip_prefix('.')?.strip_suffix('f')?;
        let is_plain =
            matches!(digits.len(), 1 | 2) && digits.bytes().all(|byte| byte.is_ascii_digit());
        let places = digits
            .parse()
            .ok()
            .filter(|&places| is_plain && places <= MOST_PLACES)?;
        Some(Self::Decimals(places))
    }

    /// The number as it is written in this style.
    pub fn apply(self, value: f64) -> Option<Fixed> {
        match self {
            Self::Decimals(places) => Fixed::round(value, places),
            Self::Whole => Fixed::round(value.trunc() + 0.0, 0),
        }
    }
}

/// A whole number as text.
pub fn whole(value: i64) -> Line {
    let mut out = Line::new();
    if value < 0 {
        out.push("-");
    }
    push_digits(u128::from(value.unsigned_abs()), 0, &mut out);
    out
}
