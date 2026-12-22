//! Python's texts for floats.

use std::fmt::Write as _;
use std::io::Write as _;

/// A format specification that is handled here.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FloatFormat {
    /// The empty one, which gives the shortest text.
    Shortest,
    /// `.6g`
    General(usize),
    /// `.2f`, or `,.2f` with commas.
    Fixed(usize, bool),
    /// `.1e`
    Exponent(usize),
}

const MOST_DIGITS: usize = 100;
const TIED_DIGITS: usize = 15;

impl FloatFormat {
    /// Reads a format specification, unless only Python supports it.
    pub fn read(spec: &str) -> Option<Self> {
        if spec.is_empty() {
            return Some(Self::Shortest);
        }
        let (commas, rest) = spec
            .strip_prefix(',')
            .map_or((false, spec), |rest| (true, rest));
        let kind = rest.chars().next_back()?;
        let digits = rest.strip_suffix(kind)?;
        let precision = match digits.strip_prefix('.') {
            Some(count) if !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit()) => {
                count.parse().ok()?
            }
            None if digits.is_empty() => 6,
            _ => return None,
        };
        match kind {
            _ if precision > MOST_DIGITS => None,
            'f' => Some(Self::Fixed(precision, commas)),
            'g' if !commas => Some(Self::General(precision.max(1))),
            'e' if !commas => Some(Self::Exponent(precision)),
            _ => None,
        }
    }

    /// Appends what `format` returns for a float.
    pub fn write(self, value: f64, out: &mut String) {
        if value.is_nan() {
            return out.push_str("nan");
        }
        if value.is_infinite() {
            return out.push_str(if value > 0.0 { "inf" } else { "-inf" });
        }
        match self {
            Self::Shortest => write_shortest(value, out),
            Self::General(precision) => write_general(value, precision, out),
            Self::Fixed(precision, false) => {
                let _ = write!(out, "{value:.precision$}");
            }
            Self::Fixed(precision, true) => write_with_commas(&format!("{value:.precision$}"), out),
            Self::Exponent(precision) => {
                let number = Scientific::new(value, Some(precision));
                number.write_with_exponent(number.digits(), out);
            }
        }
    }
}

const LONGEST: usize = MOST_DIGITS + 16;

/// A number as digits and the power of ten of the first one.
struct Scientific {
    is_negative: bool,
    digits: [u8; LONGEST],
    count: usize,
    exponent: i32,
}

impl Scientific {
    /// Rounds to a number of digits after the first one, or takes the shortest text that gives the same number.
    fn new(value: f64, precision: Option<usize>) -> Self {
        let mut text = [0; LONGEST];
        let mut free = text.as_mut_slice();
        let written = match precision {
            Some(precision) => write!(free, "{value:.precision$e}"),
            None => write!(free, "{value:e}"),
        };
        let used = if written.is_ok() {
            LONGEST - free.len()
        } else {
            0
        };
        let mut found = Self {
            is_negative: false,
            digits: [0; LONGEST],
            count: 0,
            exponent: 0,
        };
        let mut bytes = text.get(..used).unwrap_or_default().iter();
        for byte in bytes.by_ref() {
            match byte {
                b'-' => found.is_negative = true,
                b'e' => break,
                b'.' => {}
                digit => {
                    if let Some(place) = found.digits.get_mut(found.count) {
                        *place = *digit;
                        found.count += 1;
                    }
                }
            }
        }
        found.exponent = std::str::from_utf8(bytes.as_slice())
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0);
        found
    }

    fn digits(&self) -> &str {
        self.digits
            .get(..self.count)
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .unwrap_or_default()
    }

    fn write_sign(&self, out: &mut String) {
        if self.is_negative {
            out.push('-');
        }
    }

    fn write_with_exponent(&self, digits: &str, out: &mut String) {
        self.write_sign(out);
        let (first, rest) = digits.split_at_checked(1).unwrap_or((digits, ""));
        out.push_str(first);
        if !rest.is_empty() {
            out.extend([".", rest]);
        }
        let size = self.exponent.unsigned_abs();
        out.push_str(if self.exponent < 0 { "e-" } else { "e+" });
        if size < 10 {
            out.push('0');
        }
        out.push_str(&size.to_string());
    }

    /// Writes out the number without its exponent.
    fn write_plain(&self, digits: &str, out: &mut String) {
        self.write_sign(out);
        let Ok(exponent) = usize::try_from(self.exponent) else {
            out.push_str("0.");
            out.extend((self.exponent..-1).map(|_| '0'));
            return out.push_str(digits);
        };
        match digits.split_at_checked(exponent + 1) {
            Some((all, "")) => out.push_str(all),
            Some((before, after)) => out.extend([before, ".", after]),
            None => {
                out.push_str(digits);
                out.extend((digits.len()..=exponent).map(|_| '0'));
            }
        }
    }
}

fn write_shortest(value: f64, out: &mut String) {
    let mut number = Scientific::new(value, None);
    if number.count >= TIED_DIGITS {
        number = even_tie(value, number);
    }
    if !(-4..16).contains(&number.exponent) {
        return number.write_with_exponent(number.digits(), out);
    }
    number.write_plain(number.digits(), out);
    if usize::try_from(number.exponent).is_ok_and(|exponent| number.count <= exponent + 1) {
        out.push_str(".0");
    }
}

/// Of two shortest texts that are equally close, Python takes the one with the even digit.
fn even_tie(value: f64, shortest: Scientific) -> Scientific {
    let precision = shortest.count - 1;
    let is_same = format!("{value:.precision$e}").parse() == Ok(value);
    if is_same {
        Scientific::new(value, Some(precision))
    } else {
        shortest
    }
}

fn write_general(value: f64, precision: usize, out: &mut String) {
    let number = Scientific::new(value, Some(precision - 1));
    let digits = match number.digits().trim_end_matches('0') {
        "" => "0",
        digits => digits,
    };
    let is_long = i32::try_from(precision).is_ok_and(|precision| number.exponent >= precision);
    if number.exponent < -4 || is_long {
        number.write_with_exponent(digits, out);
    } else {
        number.write_plain(digits, out);
    }
}

/// Appends a number with commas between the thousands.
pub fn write_with_commas(text: &str, out: &mut String) {
    let (sign, number) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let whole = number.split('.').next().unwrap_or(number).len();
    out.push_str(sign);
    for (index, c) in number.chars().enumerate() {
        if index > 0 && index < whole && (whole - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(spec: &str, value: f64) -> String {
        let mut out = String::new();
        if let Some(format) = FloatFormat::read(spec) {
            format.write(value, &mut out);
        }
        out
    }

    #[test]
    fn writes_like_python() {
        for (spec, value, wanted) in [
            ("g", 1.9891e9, "1.9891e+09"),
            ("g", 123456.5, "123456"),
            ("g", 1e-5, "1e-05"),
            ("g", 0.0001, "0.0001"),
            ("g", -0.0, "-0"),
            ("g", 100000.0, "100000"),
            (".1f", 0.25, "0.2"),
            (",.2f", -1234567.891, "-1,234,567.89"),
            (",.0f", 123.0, "123"),
            (".1e", 12345.0, "1.2e+04"),
            ("", 1e16, "1e+16"),
            ("", 0.1, "0.1"),
            ("", 1e15, "1000000000000000.0"),
            ("", 1.5e-7, "1.5e-07"),
            ("", 757_681_384_206_847.0 + 0.25, "757681384206847.2"),
        ] {
            assert_eq!(write(spec, value), wanted, "{spec} {value}");
        }
    }

    #[test]
    fn leaves_other_formats_to_python() {
        for spec in ["10.2f", "+f", "%", ".f", ".2", "n", ",g", ".101f", "é"] {
            assert_eq!(FloatFormat::read(spec), None, "{spec}");
        }
    }
}
