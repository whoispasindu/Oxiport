//! `mdurl.parse` with `slashes_denote_host=True`, and `mdurl.format`.

use crate::chars::{cut, is_letter_ignoring_case, is_python_space};

const NON_HOST: [char; 17] = [
    '%', '/', '?', ';', '#', '\'', '{', '}', '|', '\\', '^', '`', '<', '>', '"', ' ', '\r',
];

#[derive(Default)]
pub struct Url {
    pub protocol: Option<String>,
    pub slashes: bool,
    pub auth: Option<String>,
    pub port: Option<String>,
    pub hostname: Option<String>,
    pub hash: Option<String>,
    pub search: Option<String>,
    pub pathname: Option<String>,
}

impl Url {
    pub fn format(&self) -> String {
        let part = |value: &Option<String>| value.clone().unwrap_or_default();
        let mut out = part(&self.protocol);
        if self.slashes {
            out.push_str("//");
        }
        if let Some(auth) = self.auth.as_deref().filter(|a| !a.is_empty()) {
            out.push_str(auth);
            out.push('@');
        }
        match self.hostname.as_deref() {
            Some(host) if host.contains(':') => {
                out.push('[');
                out.push_str(host);
                out.push(']');
            }
            _ => out.push_str(&part(&self.hostname)),
        }
        if let Some(port) = self.port.as_deref().filter(|p| !p.is_empty()) {
            out.push(':');
            out.push_str(port);
        }
        out.push_str(&part(&self.pathname));
        out.push_str(&part(&self.search));
        out.push_str(&part(&self.hash));
        out
    }
}

fn protocol(text: &str) -> Option<&str> {
    let end = text
        .find(|c: char| {
            !(is_letter_ignoring_case(c) || c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))
        })
        .unwrap_or(text.len());
    (end > 0 && text.get(end..).is_some_and(|rest| rest.starts_with(':')))
        .then(|| cut(text, 0, end + 1))
}

/// Takes `user@` and the host from the front of `rest`.
fn read_host<'t>(url: &mut Url, mut rest: &'t str) -> &'t str {
    let at = match rest.find(['/', '?', '#']) {
        None => rest.rfind('@'),
        Some(end) => cut(rest, 0, end + 1).rfind('@'),
    };
    if let Some(at) = at {
        url.auth = Some(cut(rest, 0, at).to_owned());
        rest = cut(rest, at + 1, rest.len());
    }
    let mut end = rest
        .find(|c| NON_HOST.contains(&c) || c == '\n' || c == '\t')
        .unwrap_or(rest.len());
    if cut(rest, 0, end).ends_with(':') {
        end -= 1;
    }
    let mut host = cut(rest, 0, end);
    let digits = host.len() - host.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if let Some(head) = cut(host, 0, host.len() - digits).strip_suffix(':') {
        if digits > 0 {
            url.port = Some(cut(host, head.len() + 1, host.len()).to_owned());
        }
        host = head;
    }
    url.hostname = Some(host.to_owned());
    cut(rest, end, rest.len())
}

fn is_part_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '-')
}

fn is_long_or_odd(part: &str) -> bool {
    let fits = |c: char| is_part_char(c) || !c.is_ascii();
    part.chars().count() > 63 || !part.chars().all(fits)
}

/// Cuts the host where a label has characters that can not be in it.
fn check_host(host: String, rest: &str) -> (String, String) {
    let parts: Vec<&str> = host.split('.').collect();
    let Some(at) = parts.iter().position(|part| is_long_or_odd(part)) else {
        return (host, rest.to_owned());
    };
    let part = parts.get(at).copied().unwrap_or("");
    let split = part
        .char_indices()
        .enumerate()
        .find(|(count, (_, c))| *count >= 63 || !is_part_char(*c))
        .map_or(part.len(), |(_, (i, _))| i);
    let mut valid: Vec<&str> = parts.get(..at).unwrap_or(&[]).to_vec();
    valid.push(cut(part, 0, split));
    let mut others = vec![cut(part, split, part.len())];
    others.extend(parts.get(at + 1..).unwrap_or(&[]));
    (valid.join("."), others.join(".") + rest)
}

pub fn parse(text: &str) -> Url {
    let mut url = Url::default();
    let mut rest = text.trim_matches(is_python_space);
    let proto = protocol(rest).unwrap_or("");
    if !proto.is_empty() {
        url.protocol = Some(proto.to_owned());
        rest = cut(rest, proto.len(), rest.len());
    }
    let hostless = matches!(proto, "javascript:");
    let slashes = rest.starts_with("//");
    if slashes && !hostless {
        rest = cut(rest, 2, rest.len());
        url.slashes = true;
    }
    let lower = proto.to_lowercase();
    let slashed = |name: &str| matches!(name, "http:" | "https:" | "ftp:" | "gopher:" | "file:");
    let owned;
    if !hostless && (slashes || (!proto.is_empty() && !slashed(proto))) {
        rest = read_host(&mut url, rest);
        let mut host = url.hostname.take().unwrap_or_default();
        let ipv6 = host.starts_with('[') && host.ends_with(']');
        if !ipv6 {
            (host, owned) = check_host(host, rest);
            rest = &owned;
        }
        if host.chars().count() > 255 {
            host.clear();
        }
        if ipv6 {
            host = cut(&host, 1, host.len().saturating_sub(1)).to_owned();
        }
        url.hostname = Some(host);
    }
    if let Some(at) = rest.find('#') {
        url.hash = Some(cut(rest, at, rest.len()).to_owned());
        rest = cut(rest, 0, at);
    }
    if let Some(at) = rest.find('?') {
        url.search = Some(cut(rest, at, rest.len()).to_owned());
        rest = cut(rest, 0, at);
    }
    if !rest.is_empty() {
        url.pathname = Some(rest.to_owned());
    }
    let has_host = url.hostname.as_deref().is_some_and(|h| !h.is_empty());
    if slashed(&lower) && has_host && url.pathname.is_none() {
        url.pathname = Some(String::new());
    }
    url
}
