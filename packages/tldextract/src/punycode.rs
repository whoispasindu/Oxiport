//! Writes names in ASCII, as described in RFC 3492.

const BASE: u32 = 36;
const MIN: u32 = 1;
const MAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const FIRST_BIAS: u32 = 72;
const FIRST_CODE: u32 = 128;

const LONGEST: usize = 1000;

/// The name with its `xn--`, or nothing if it is too long.
pub fn encode(name: &str) -> Option<String> {
    let codes: Vec<u32> = name.chars().map(u32::from).collect();
    if codes.len() > LONGEST {
        return None;
    }
    let mut text = String::from("xn--");
    text.extend(name.chars().filter(char::is_ascii));
    let basic = u32::try_from(text.len() - 4).ok()?;
    if basic > 0 {
        text.push('-');
    }
    let (mut done, mut bias, mut delta, mut code) = (basic, FIRST_BIAS, 0u32, FIRST_CODE);
    while (done as usize) < codes.len() {
        let next = codes.iter().copied().filter(|&other| other >= code).min()?;
        delta = delta.checked_add((next - code).checked_mul(done + 1)?)?;
        code = next;
        for &other in &codes {
            if other < code {
                delta = delta.checked_add(1)?;
            } else if other == code {
                push_number(&mut text, delta, bias);
                bias = adapt(delta, done + 1, done == basic);
                delta = 0;
                done += 1;
            }
        }
        delta = delta.checked_add(1)?;
        code += 1;
    }
    Some(text)
}

fn push_number(text: &mut String, mut number: u32, bias: u32) {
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

fn digit(value: u32) -> char {
    let byte = if value < 26 {
        b'a' + value as u8
    } else {
        b'0' + (value - 26) as u8
    };
    char::from(byte)
}

fn adapt(delta: u32, count: u32, is_first: bool) -> u32 {
    let mut delta = delta / if is_first { DAMP } else { 2 };
    delta += delta / count;
    let mut steps = 0;
    while delta > (BASE - MIN) * MAX / 2 {
        delta /= BASE - MIN;
        steps += BASE;
    }
    steps + (BASE - MIN + 1) * delta / (delta + SKEW)
}
