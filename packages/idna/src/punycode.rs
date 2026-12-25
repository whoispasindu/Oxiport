//! Punycode (RFC 3492), with the results of Python's `punycode` codec.

const BASE: u64 = 36;
const MIN: u64 = 1;
const MAX: u64 = 26;
const SKEW: u64 = 38;
const DAMP: u64 = 700;
const FIRST_BIAS: u64 = 72;
const FIRST_CODE: u32 = 128;

/// Writes text of at most a few thousand characters in ASCII.
pub fn encode(text: &[char]) -> Option<String> {
    let mut output: String = text.iter().copied().filter(char::is_ascii).collect();
    let basic = output.len();
    if basic > 0 {
        output.push('-');
    }
    let mut extended: Vec<u32> = text.iter().map(|&c| u32::from(c)).collect();
    extended.retain(|&code| code >= FIRST_CODE);
    extended.sort_unstable();
    extended.dedup();
    let (mut done, mut bias, mut delta, mut code) = (basic as u64, FIRST_BIAS, 0u64, FIRST_CODE);
    for next in extended {
        delta = delta.checked_add(u64::from(next - code).checked_mul(done + 1)?)?;
        code = next;
        for &other in text {
            let other = u32::from(other);
            if other < code {
                delta = delta.checked_add(1)?;
            } else if other == code {
                push_number(&mut output, delta, bias);
                bias = adapt(delta, done + 1, done == basic as u64);
                delta = 0;
                done += 1;
            }
        }
        delta = delta.checked_add(1)?;
        code += 1;
    }
    Some(output)
}

/// Reads ASCII text. Gives nothing for text that Python would refuse, and for surrogates.
pub fn decode(text: &str) -> Option<Vec<char>> {
    let (basic, rest) = text.rsplit_once('-').unwrap_or(("", text));
    let mut output: Vec<char> = basic.chars().collect();
    let mut digits = rest.bytes().peekable();
    let (mut bias, mut code, mut at) = (FIRST_BIAS, u64::from(FIRST_CODE), 0u64);
    let mut is_first = true;
    while digits.peek().is_some() {
        let before = at;
        at = read_number(&mut digits, at, bias)?;
        let count = output.len() as u64 + 1;
        bias = adapt(at - before, count, is_first);
        is_first = false;
        code = code.checked_add(at / count)?;
        at %= count;
        let character = char::from_u32(u32::try_from(code).ok()?)?;
        let place = usize::try_from(at).ok()?;
        if place > output.len() {
            return None;
        }
        output.insert(place, character);
        at += 1;
    }
    Some(output)
}

fn read_number(digits: &mut impl Iterator<Item = u8>, start: u64, bias: u64) -> Option<u64> {
    let (mut total, mut weight) = (start, 1u64);
    for place in (BASE..).step_by(BASE as usize) {
        let value = value(digits.next()?)?;
        total = total.checked_add(value.checked_mul(weight)?)?;
        let limit = place.saturating_sub(bias).clamp(MIN, MAX);
        if value < limit {
            return Some(total).filter(|&total| total <= u64::from(u32::MAX));
        }
        weight = weight.checked_mul(BASE - limit)?;
    }
    None
}

fn push_number(text: &mut String, mut number: u64, bias: u64) {
    for place in (BASE..).step_by(BASE as usize) {
        let limit = place.saturating_sub(bias).clamp(MIN, MAX);
        if number < limit {
            break;
        }
        let rest = number - limit;
        text.push(digit(limit + rest % (BASE - limit)));
        number = rest / (BASE - limit);
    }
    text.push(digit(number));
}

fn digit(value: u64) -> char {
    let byte = if value < 26 {
        b'a' + value as u8
    } else {
        b'0' + (value - 26) as u8
    };
    char::from(byte)
}

fn value(byte: u8) -> Option<u64> {
    match byte {
        b'a'..=b'z' => Some(u64::from(byte - b'a')),
        b'A'..=b'Z' => Some(u64::from(byte - b'A')),
        b'0'..=b'9' => Some(u64::from(byte - b'0') + 26),
        _ => None,
    }
}

fn adapt(delta: u64, count: u64, is_first: bool) -> u64 {
    let mut delta = delta / if is_first { DAMP } else { 2 };
    delta += delta / count;
    let mut steps = 0;
    while delta > (BASE - MIN) * MAX / 2 {
        delta /= BASE - MIN;
        steps += BASE;
    }
    steps + (BASE - MIN + 1) * delta / (delta + SKEW)
}
