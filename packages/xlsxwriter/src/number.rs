//! Numbers as `format(number, ".16G")` writes them.

use std::fmt::Write;

use crate::name::push_integer;

/// Below this, every whole number has at most 16 digits.
const LIMIT: f64 = 1e15;
const DIGITS: i32 = 16;

/// Writes a finite number.
pub fn push(text: &mut String, number: f64) {
    if number.abs() < LIMIT
        && number.fract() == 0.0
        && !(number == 0.0 && number.is_sign_negative())
    {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the number is whole and small"
        )]
        push_integer(text, number as i64);
        return;
    }
    let start = text.len();
    if write!(text, "{:.15e}", number.abs()).is_err() {
        return;
    }
    let written = text.split_off(start);
    let (mantissa, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let exponent = exponent.parse().unwrap_or(0);
    let digits = mantissa.trim_end_matches('0').trim_end_matches('.');
    if number.is_sign_negative() {
        text.push('-');
    }
    arrange(text, digits, exponent);
}

/// Puts the decimal point into digits such as `1.25`.
fn arrange(text: &mut String, digits: &str, exponent: i32) {
    let (first, rest) = digits.split_once('.').unwrap_or((digits, ""));
    if !(-4..DIGITS).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        let size = exponent.unsigned_abs();
        text.push_str(digits);
        text.push('E');
        text.push(sign);
        if size < 10 {
            text.push('0');
        }
        push_integer(text, size.into());
        return;
    }
    let Ok(whole) = usize::try_from(exponent) else {
        text.push_str("0.");
        text.extend((exponent + 1..0).map(|_| '0'));
        text.push_str(first);
        text.push_str(rest);
        return;
    };
    text.push_str(first);
    if let Some((whole, fraction)) = rest.split_at_checked(whole) {
        text.push_str(whole);
        if !fraction.is_empty() {
            text.push('.');
            text.push_str(fraction);
        }
    } else {
        text.push_str(rest);
        text.extend((rest.len()..whole).map(|_| '0'));
    }
}

#[cfg(test)]
mod tests {
    use super::push;

    #[test]
    fn numbers_are_like_in_python() {
        for (number, wanted) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.5, "1.5"),
            (-2.25, "-2.25"),
            (9.95, "9.949999999999999"),
            (0.1, "0.1"),
            (1e-5, "1E-05"),
            (0.000_123, "0.000123"),
            (1e15, "1000000000000000"),
            (1.5e15, "1500000000000000"),
            (1e16, "1E+16"),
            (1.25e300, "1.25E+300"),
            (4_503_599_627_370_497.5, "4503599627370498"),
            (4_503_599_627_370_496.5, "4503599627370496"),
        ] {
            let mut text = String::new();
            push(&mut text, number);
            assert_eq!(text, wanted);
        }
    }
}
