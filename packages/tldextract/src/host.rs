//! Finds the host in a URL.

use std::borrow::Cow;
use std::net::Ipv6Addr;

const DOTS: [char; 4] = ['.', '\u{3002}', '\u{ff0e}', '\u{ff61}'];

/// The host in a URL, with its upper case letters and the brackets of an IPv6 address.
pub fn lenient_netloc(url: &str) -> &str {
    let rest = schemeless(url);
    let authority = rest.find(['/', '?', '#']).map_or(rest, |end| &rest[..end]);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    if host.starts_with('[')
        && let Some(end) = host.find(']')
    {
        return &host[..=end];
    }
    let name = host.find(':').map_or(host, |end| &host[..end]);
    name.trim_matches(is_space).trim_end_matches(DOTS)
}

fn schemeless(url: &str) -> &str {
    let Some(at) = url.find("//") else {
        return url;
    };
    let has_scheme = at >= 2
        && url[..at]
            .strip_suffix(':')
            .is_some_and(|scheme| scheme.bytes().all(is_scheme_byte));
    if at == 0 || has_scheme {
        &url[at + 2..]
    } else {
        url
    }
}

fn is_scheme_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"+-.".contains(&byte)
}

/// Python also counts four control characters as spaces.
fn is_space(character: char) -> bool {
    character.is_whitespace() || ('\x1c'..='\x1f').contains(&character)
}

/// Writes all kinds of dots as full stops.
pub fn with_ascii_dots(host: &str) -> Cow<'_, str> {
    if host.is_ascii() {
        Cow::Borrowed(host)
    } else {
        Cow::Owned(host.replace(&DOTS[1..], "."))
    }
}

/// Whether this is an IPv4 address without extra zeros.
pub fn is_ipv4(host: &str) -> bool {
    let is_part = |part: &str| {
        let is_number =
            (1..=3).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
        is_number && (part == "0" || !part.starts_with('0')) && part.parse::<u8>().is_ok()
    };
    host.split('.').count() == 4 && host.split('.').all(is_part)
}

/// Whether this is an IPv6 address in brackets that has only hexadecimal digits and colons.
pub fn is_plain_ipv6(host: &str) -> bool {
    let inside = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'));
    inside.is_some_and(|address| {
        let is_plain = address
            .bytes()
            .all(|byte| byte == b':' || byte.is_ascii_hexdigit());
        is_plain && address.parse::<Ipv6Addr>().is_ok()
    })
}
