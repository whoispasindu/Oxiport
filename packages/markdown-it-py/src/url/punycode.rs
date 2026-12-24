//! The hostname functions of `_punycode.py`, with the codec of Python.

const DIGITS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

fn threshold(j: u64, bias: u64) -> u64 {
    (36 * (j + 1)).saturating_sub(bias).clamp(1, 26)
}

fn adapt(mut delta: u64, first: bool, count: u64) -> u64 {
    delta /= if first { 700 } else { 2 };
    delta += delta / count.max(1);
    let mut divisions = 0;
    while delta > 455 {
        delta /= 35;
        divisions += 36;
    }
    divisions + 36 * delta / (delta + 38)
}

fn push_number(mut number: u64, bias: u64, out: &mut String) {
    let digit = |i: u64| {
        usize::try_from(i)
            .ok()
            .and_then(|i| DIGITS.get(i))
            .copied()
            .map_or('a', char::from)
    };
    let mut j = 0;
    loop {
        let t = threshold(j, bias);
        if number < t {
            out.push(digit(number));
            return;
        }
        out.push(digit(t + (number - t) % (36 - t)));
        number = (number - t) / (36 - t);
        j += 1;
    }
}

fn encode(label: &str) -> Option<String> {
    let chars: Vec<char> = label.chars().collect();
    let mut out: String = chars.iter().filter(|c| c.is_ascii()).collect();
    let base = out.len() as u64;
    let mut extended: Vec<char> = chars.iter().copied().filter(|c| !c.is_ascii()).collect();
    extended.sort_unstable();
    extended.dedup();
    if base > 0 {
        out.push('-');
    }
    let (mut old, mut old_index, mut points, mut bias) = (0x80_u64, -1_i64, 0_u64, 72);
    for c in extended {
        let code = u64::from(u32::from(c));
        let shorter = chars.iter().filter(|&&other| other < c).count() as u64;
        let mut delta = (shorter + 1).checked_mul(code - old)?;
        let mut index = -1_i64;
        for &other in &chars {
            if other < c {
                index += 1;
            } else if other == c {
                index += 1;
                delta = delta.checked_add_signed(index - old_index)?;
                push_number(delta.checked_sub(1)?, bias, &mut out);
                bias = adapt(delta - 1, points == 0, base + points + 1);
                points += 1;
                old_index = index;
                delta = 0;
            }
        }
        old = code;
    }
    Some(out)
}

pub enum Decoded {
    Text(String),
    /// The codec raises, and the host stays as it is.
    Failed,
    /// The result can not be a Rust string.
    Surrogate,
}

fn read_number(extended: &[u8], pos: &mut usize, bias: u64) -> Option<u64> {
    let (mut result, mut weight, mut j) = (0_u64, 1_u64, 0);
    loop {
        let digit = match extended.get(*pos)?.to_ascii_uppercase() {
            letter @ b'A'..=b'Z' => u64::from(letter - b'A'),
            number @ b'0'..=b'9' => u64::from(number - 22),
            _ => return None,
        };
        *pos += 1;
        let t = threshold(j, bias);
        result = result.checked_add(digit.checked_mul(weight)?)?;
        if digit < t {
            return Some(result);
        }
        weight = weight.checked_mul(36 - t)?;
        j += 1;
    }
}

fn decode(label: &str) -> Decoded {
    let (base, extended) = label.rsplit_once('-').unwrap_or(("", label));
    let mut out: Vec<u32> = base.bytes().map(u32::from).collect();
    let extended = extended.as_bytes();
    let (mut code, mut bias, mut pos) = (0x80_u64, 72, 0);
    let mut first = true;
    let mut next = 0_u64;
    while pos < extended.len() {
        let Some(delta) = read_number(extended, &mut pos, bias) else {
            return Decoded::Failed;
        };
        let length = out.len() as u64 + 1;
        let Some(total) = next.checked_add(delta) else {
            return Decoded::Failed;
        };
        code = code.saturating_add(total / length);
        if code > 0x10ffff {
            return Decoded::Failed;
        }
        let at = total % length;
        let (Ok(place), Ok(value)) = (usize::try_from(at), u32::try_from(code)) else {
            return Decoded::Failed;
        };
        out.insert(place.min(out.len()), value);
        bias = adapt(delta, first, out.len() as u64);
        first = false;
        next = at + 1;
        if out.len() > 2000 {
            return Decoded::Surrogate;
        }
    }
    match out.into_iter().map(char::from_u32).collect() {
        Some(text) => Decoded::Text(text),
        None => Decoded::Surrogate,
    }
}

/// Splits an address at `@` and the labels of the domain.
fn split_domain(text: &str) -> (String, Vec<&str>) {
    let mut parts = text.split('@');
    let first = parts.next().unwrap_or("");
    let (head, domain) = match parts.next() {
        Some(second) => (format!("{first}@"), second),
        None => (String::new(), first),
    };
    let labels = domain.split(['.', '\u{3002}', '\u{ff0e}', '\u{ff61}']);
    (head, labels.collect())
}

/// `None` leaves the work to Python.
pub fn to_ascii(host: &str) -> Option<String> {
    let (head, labels) = split_domain(host);
    let mut done = Vec::with_capacity(labels.len());
    for label in labels {
        done.push(if label.chars().all(|c| c <= '~') {
            label.to_owned()
        } else {
            format!("xn--{}", encode(label)?)
        });
    }
    Some(head + &done.join("."))
}

pub fn to_unicode(host: &str) -> Decoded {
    let (head, labels) = split_domain(host);
    let mut done = Vec::with_capacity(labels.len());
    for label in labels {
        let Some(rest) = label.strip_prefix("xn--") else {
            done.push(label.to_owned());
            continue;
        };
        let lower = rest.to_lowercase();
        if !lower.is_ascii() {
            return Decoded::Failed;
        }
        match decode(&lower) {
            Decoded::Text(text) => done.push(text),
            other => return other,
        }
    }
    Decoded::Text(head + &done.join("."))
}
