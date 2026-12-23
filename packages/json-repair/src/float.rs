//! Numbers with a point.

const SMALLEST: i32 = -4;
const LARGEST: i32 = 16;
const UNIQUE: usize = 16;

/// Python's `repr` of a float, with the names of JSON for infinity and for what is not a number.
pub fn describe(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value.is_infinite() {
        return format!("{sign}Infinity");
    }
    let short = shortest(value.abs());
    let (digits, exponent) = short.split_once('e').unwrap_or((&short, "0"));
    let power: i32 = exponent.parse().unwrap_or(0);
    if (SMALLEST..LARGEST).contains(&power) {
        return format!("{sign}{}", plain(&digits.replace('.', ""), power));
    }
    let direction = if power < 0 { '-' } else { '+' };
    format!("{sign}{digits}e{direction}{:02}", power.unsigned_abs())
}

/// The fewest digits that give the same number. Of two equally close ones, which have at least 16 digits, Python takes
/// the even one.
fn shortest(value: f64) -> String {
    let short = format!("{value:e}");
    let digits = short.find('e').unwrap_or(short.len());
    if digits <= UNIQUE {
        return short;
    }
    let even = format!("{value:.*e}", digits.saturating_sub(2));
    if even.parse() == Ok(value) {
        even
    } else {
        short
    }
}

fn plain(digits: &str, power: i32) -> String {
    let zeros = "0".repeat(usize::try_from(-power).unwrap_or(0));
    let digits = format!("{zeros}{digits}");
    let place = usize::try_from(power).unwrap_or(0) + 1;
    match digits.split_at_checked(place) {
        Some((whole, "")) => format!("{whole}.0"),
        Some((whole, rest)) => format!("{whole}.{rest}"),
        None => format!("{digits:0<place$}.0"),
    }
}
