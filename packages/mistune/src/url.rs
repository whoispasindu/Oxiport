//! Addresses: how they are written, and which of them are safe.

use std::borrow::Cow;

use crate::chars::is_space;
use crate::text::{change_case, unescape};

/// Which addresses a renderer allows, `HTMLRenderer._allow_harmful_protocols` and its class attributes.
#[derive(Clone, Debug, Default)]
pub struct Protocols {
    pub allows_all: bool,
    pub allowed: Vec<String>,
    pub safe: Vec<String>,
    pub good_data: Vec<String>,
}

/// `util.escape_url`.
pub fn escape_url(link: &str) -> String {
    let link = unescape(link);
    let mut made = String::with_capacity(link.len());
    for byte in link.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.-~:/?#@!$&()*+,;=%".contains(&byte) {
            made.push(byte as char);
        } else {
            made.push('%');
            for half in [byte >> 4, byte & 15] {
                let digit = char::from_digit(half.into(), 16).unwrap_or('0');
                made.push(digit.to_ascii_uppercase());
            }
        }
    }
    made
}

/// `urllib.parse.unquote`.
fn unquote(url: &str) -> Cow<'_, str> {
    if !url.contains('%') {
        return Cow::Borrowed(url);
    }
    let mut made = Vec::with_capacity(url.len());
    let mut rest = url.as_bytes();
    while let Some((&byte, next)) = rest.split_first() {
        rest = next;
        let digit = |index: usize| (*next.get(index)? as char).to_digit(16);
        match (byte, digit(0), digit(1)) {
            (b'%', Some(high), Some(low)) => {
                made.push((high * 16 + low) as u8);
                rest = next.get(2..).unwrap_or_default();
            }
            _ => made.push(byte),
        }
    }
    Cow::Owned(String::from_utf8_lossy(&made).into_owned())
}

/// `HTMLRenderer.sanitize_url`.
pub fn sanitize<'u>(url: &'u str, protocols: &Protocols) -> &'u str {
    if protocols.allows_all {
        return url;
    }
    let mut decoded = Cow::Borrowed(url);
    for _ in 0..3 {
        let next = unquote(&decoded).into_owned();
        if next == *decoded {
            break;
        }
        decoded = Cow::Owned(next);
    }
    let decoded = change_case(decoded.into_owned(), false);
    let decoded = decoded.trim_start_matches(is_space);
    let starts = |known: &[String]| known.iter().any(|each| decoded.starts_with(each.as_str()));
    let is_safe = starts(&protocols.allowed)
        || starts(&protocols.safe)
        || starts(&protocols.good_data)
        || decoded.starts_with(['/', '#', '?'])
        || !decoded.split('/').next().unwrap_or_default().contains(':');
    if is_safe { url } else { "#harmful-link" }
}
