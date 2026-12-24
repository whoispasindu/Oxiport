//! `normalizeLink`, `normalizeLinkText` and `validateLink`, with the parts of `mdurl` they use.

mod encode;
mod parse;
mod punycode;

use crate::chars::is_python_space;
use crate::config::{Outcome, Stop};
use parse::Url;

const DEFAULT_ENCODE: &str = ";/?:@&=+$,-_.!~*'()#";
const DEFAULT_DECODE: &str = ";/?:@&=+$,#%";

fn recodes(url: &Url) -> bool {
    url.hostname.as_deref().is_some_and(|host| !host.is_empty())
        && url
            .protocol
            .as_deref()
            .is_none_or(|protocol| matches!(protocol, "" | "http:" | "https:" | "mailto:"))
}

pub fn normalize(url: &str) -> Outcome<String> {
    let mut parsed = parse::parse(url);
    if recodes(&parsed)
        && let Some(host) = parsed.hostname.as_deref()
    {
        parsed.hostname = Some(punycode::to_ascii(host).ok_or(Stop::Decline)?);
    }
    let encode = |text: &str| encode::encode(text, DEFAULT_ENCODE);
    if !parsed.hostname.as_deref().is_some_and(|h| h.contains(':')) {
        return Ok(encode(&parsed.format()));
    }
    let each = |part: &Option<String>| part.as_deref().map(encode);
    Ok(Url {
        protocol: each(&parsed.protocol),
        slashes: parsed.slashes,
        auth: each(&parsed.auth),
        port: parsed.port.clone(),
        hostname: each(&parsed.hostname),
        hash: each(&parsed.hash),
        search: each(&parsed.search),
        pathname: each(&parsed.pathname),
    }
    .format())
}

pub fn normalize_text(url: &str) -> Outcome<String> {
    let mut parsed = parse::parse(url);
    if recodes(&parsed)
        && let Some(host) = parsed.hostname.as_deref()
    {
        match punycode::to_unicode(host) {
            punycode::Decoded::Text(text) => parsed.hostname = Some(text),
            punycode::Decoded::Failed => {}
            punycode::Decoded::Surrogate => return Err(Stop::Decline),
        }
    }
    Ok(encode::decode(&parsed.format(), DEFAULT_DECODE))
}

pub fn is_valid(url: &str) -> bool {
    let url = url.trim_matches(is_python_space).to_lowercase();
    let bad = ["vbscript:", "javascript:", "file:", "data:"]
        .iter()
        .any(|start| url.starts_with(start));
    !bad || ["gif;", "png;", "jpeg;", "webp;"].iter().any(|kind| {
        url.strip_prefix("data:image/")
            .is_some_and(|rest| rest.starts_with(kind))
    })
}
