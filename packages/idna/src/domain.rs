//! Whole domains and their labels.

use std::borrow::Cow;

use crate::bidi;
use crate::label;
use crate::punycode;
use crate::remap::remap;
use crate::stop::{Found, Stop, ensure};
use crate::work::Work;

/// The options that `encode` and `decode` share.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub strict: bool,
    pub uts46: bool,
    pub std3: bool,
}

/// The U-label of an ASCII label.
pub fn ulabel_ascii(work: &Work<'_, '_>, text: &str) -> Found<String> {
    ensure(text.len() <= 1024)?;
    let lower = text.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("xn--") else {
        label::check(work, &lower)?;
        return Ok(lower);
    };
    ensure(!rest.is_empty() && !rest.ends_with('-') && rest.rfind('-') != Some(0))?;
    work.idna()?;
    let decoded = punycode::decode(rest).ok_or(Stop::NotMine)?;
    ensure(punycode::encode(&decoded).as_deref() == Some(rest))?;
    let decoded: String = decoded.into_iter().collect();
    label::check(work, &decoded)?;
    Ok(decoded)
}

/// The U-label of a label. `Cow::Borrowed` means that it is the input itself.
pub fn ulabel<'a>(work: &Work<'_, '_>, text: &'a str) -> Found<Cow<'a, str>> {
    if text.is_ascii() {
        return Ok(Cow::Owned(ulabel_ascii(work, text)?));
    }
    label::check(work, text)?;
    Ok(Cow::Borrowed(text))
}

/// Adds the A-label of a label to `output`.
pub fn push_alabel(work: &Work<'_, '_>, text: &str, output: &mut Vec<u8>) -> Found<()> {
    ensure(!text.is_empty())?;
    if text.is_ascii() {
        ulabel_ascii(work, text)?;
        ensure(text.len() <= 63)?;
        output.extend_from_slice(text.as_bytes());
        return Ok(());
    }
    label::check(work, text)?;
    let characters: Vec<char> = text.chars().collect();
    let encoded = punycode::encode(&characters).ok_or(Stop::NotMine)?;
    ensure(encoded.len() <= 63 - 4)?;
    output.extend_from_slice(b"xn--");
    output.extend_from_slice(encoded.as_bytes());
    Ok(())
}

/// A label in U-label form, for one that is already checked.
fn for_bidi(text: &str) -> Found<Vec<char>> {
    match text.split_at_checked(4) {
        Some((prefix, rest)) if prefix.eq_ignore_ascii_case("xn--") => {
            ensure(rest.is_ascii())?;
            punycode::decode(&rest.to_ascii_lowercase()).ok_or(Stop::NotMine)
        }
        _ => Ok(text.chars().collect()),
    }
}

/// The Bidi Rule for all labels of a domain.
fn check_bidi_domain<T: AsRef<str>>(work: &Work<'_, '_>, labels: &[T]) -> Found<()> {
    if labels.iter().all(|label| {
        let label = label.as_ref();
        label.is_ascii()
            && !label
                .get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case("xn--"))
    }) {
        return Ok(());
    }
    let labels = labels
        .iter()
        .map(|label| for_bidi(label.as_ref()))
        .collect::<Found<Vec<_>>>()?;
    let mut is_bidi = false;
    for label in &labels {
        if bidi::is_rtl(work, label)? {
            is_bidi = true;
            break;
        }
    }
    if is_bidi {
        for label in &labels {
            bidi::check(work, label, true)?;
        }
    }
    Ok(())
}

/// The labels of a domain, and whether a dot ended it.
fn split(domain: &str, strict: bool) -> Found<(Vec<&str>, bool)> {
    let is_dot =
        |c: char| c == '.' || (!strict && matches!(c, '\u{3002}' | '\u{ff0e}' | '\u{ff61}'));
    ensure(!domain.is_empty())?;
    let mut labels: Vec<&str> = domain.split(is_dot).collect();
    let is_ended = labels.last() == Some(&"");
    if is_ended {
        labels.pop();
    }
    Ok((labels, is_ended))
}

/// The steps before the labels, which `encode` and `decode` share.
fn prepare<'a>(work: &Work<'_, '_>, domain: &'a str, options: Options) -> Found<Cow<'a, str>> {
    let domain = match options.uts46 {
        true => remap(work, domain, options.std3)?,
        false => Cow::Borrowed(domain),
    };
    ensure(domain.chars().count() <= 254)?;
    Ok(domain)
}

pub fn encode(work: &Work<'_, '_>, domain: &str, options: Options) -> Found<Vec<u8>> {
    let domain = prepare(work, domain, options)?;
    let (labels, is_ended) = split(&domain, options.strict)?;
    ensure(labels.iter().all(|label| !label.is_empty()))?;
    let mut output = Vec::with_capacity(domain.len() + 16);
    for (at, label) in labels.iter().enumerate() {
        if at > 0 {
            output.push(b'.');
        }
        push_alabel(work, label, &mut output)?;
    }
    check_bidi_domain(work, &labels)?;
    if is_ended {
        output.push(b'.');
    }
    ensure(output.len() <= 253 + usize::from(is_ended))?;
    Ok(output)
}

/// The decoded domain. `Cow::Borrowed` means that it is the input itself.
pub fn decode<'a>(
    work: &Work<'_, '_>,
    domain: &'a str,
    options: Options,
    display: bool,
) -> Found<Cow<'a, str>> {
    let prepared = prepare(work, domain, options)?;
    let (labels, is_ended) = split(&prepared, options.strict)?;
    let results = labels
        .iter()
        .map(|label| ulabel(work, label))
        .collect::<Found<Vec<_>>>()?;
    ensure(results.iter().all(|result| !result.is_empty()))?;
    if !display {
        check_bidi_domain(work, &results)?;
    }
    if let ([Cow::Borrowed(only)], false) = (results.as_slice(), is_ended)
        && *only == domain
        && (!options.uts46 || work.is_surely_nfc(domain))
    {
        return Ok(Cow::Borrowed(domain));
    }
    let mut output = results.join(".");
    if is_ended {
        output.push('.');
    }
    Ok(Cow::Owned(output))
}
