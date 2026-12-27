//! Python numeric literals, including partial matches before an error.

use crate::stop::{Found, Watch};

fn digits(text: &str, radix: u32, mut separator: bool, watch: &mut Watch) -> Found<usize> {
    let mut end = 0;
    for (i, b) in text.bytes().enumerate() {
        if b == b'_' && separator {
            separator = false;
        } else if (radix == 0 && b == b'0') || (radix != 0 && char::from(b).is_digit(radix)) {
            separator = true;
            end = i.saturating_add(1);
        } else {
            break;
        }
        watch.step()?;
    }
    Ok(end)
}

fn exponent(text: &str, watch: &mut Watch) -> Found<usize> {
    let Some(rest) = text.strip_prefix(['e', 'E']) else {
        return Ok(0);
    };
    let rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
    let n = digits(rest, 10, false, watch)?;
    Ok(if n == 0 {
        0
    } else {
        text.len().saturating_sub(rest.len()).saturating_add(n)
    })
}

pub(super) fn scan(text: &str, watch: &mut Watch) -> Found<usize> {
    let int = digits(text, 10, false, watch)?;
    let mut n = int;
    if text.as_bytes().get(n) == Some(&b'.') {
        n = n.saturating_add(1);
        let frac = digits(text.get(n..).unwrap_or_default(), 10, false, watch)?;
        if int == 0 && frac == 0 {
            return Ok(0);
        }
        n = n.saturating_add(frac);
    }
    n = n.saturating_add(exponent(text.get(n..).unwrap_or_default(), watch)?);
    if matches!(text.as_bytes().get(n), Some(b'j' | b'J')) {
        return Ok(n.saturating_add(1));
    }
    if n != int || !text.starts_with('0') {
        return Ok(n);
    }
    let radix = match text.as_bytes().get(1) {
        Some(b'b' | b'B') => 2,
        Some(b'o' | b'O') => 8,
        Some(b'x' | b'X') => 16,
        _ => return digits(text, 0, false, watch),
    };
    let size = digits(text.get(2..).unwrap_or_default(), radix, true, watch)?;
    Ok(if size == 0 { 1 } else { size.saturating_add(2) })
}
