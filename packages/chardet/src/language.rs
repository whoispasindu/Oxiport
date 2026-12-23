//! Finds the language of a text whose encoding is known.

use pyo3::PyResult;

use crate::decode::Decoder;
use crate::found::Found;
use crate::host::Host;
use crate::profile::Profile;
use crate::score::{Scores, is_rare};
use crate::tables::Id;

const LOOKED_AT: usize = 2048;

/// Fewer bytes than this say little about rare languages.
const THIN: usize = 128;

const UTF_8: Id = Id::named("utf-8");
const UTF_8_SIG: Id = Id::named("utf-8-sig");
const ASCII: Id = Id::named("ascii");

/// Adds the languages that are missing, and looks again at rare ones in short texts.
pub fn fill(host: &Host, data: &[u8], found: &mut [Found]) -> PyResult<()> {
    let data = &data[..data.len().min(LOOKED_AT)];
    let is_thin = !data.is_empty() && data.len() < THIN;
    let mut profile = None;
    for answer in found {
        let Some(encoding) = answer.encoding else {
            continue;
        };
        let is_checked = is_thin && answer.language.is_some_and(is_rare);
        if answer.language.is_some() && !is_checked {
            continue;
        }
        let mut language = encoding.info().language.filter(|_| !is_checked);
        if language.is_none() && !data.is_empty() && !encoding.models().is_empty() {
            let profile = profile.get_or_insert_with(|| Profile::of_language(data));
            language = Scores::of_languages(profile, encoding).language(encoding, is_thin);
        }
        let is_doubtful = is_thin && language.is_some_and(is_rare);
        if (language.is_none() || is_doubtful) && !data.is_empty() {
            let better = of_text(host, data, encoding, is_thin)?;
            if language.is_none() || better.is_some_and(|it| !is_rare(it)) {
                language = better.or(language);
            }
        }
        if language.is_some_and(|it| !is_checked || !is_rare(it)) {
            answer.language = language;
        }
    }
    Ok(())
}

/// Finds the language by the text in UTF-8.
fn of_text(host: &Host, data: &[u8], encoding: Id, is_thin: bool) -> PyResult<Option<u8>> {
    let text = to_utf8(host, data, encoding)?;
    let data = match (&text, encoding) {
        (_, UTF_8) => data,
        (Some(text), _) => text,
        _ => return Ok(None),
    };
    let profile = Profile::of_language(data);
    Ok(Scores::of_languages(&profile, UTF_8).language(UTF_8, is_thin))
}

/// Returns the text in UTF-8, without bytes that cannot be decoded.
fn to_utf8(host: &Host, data: &[u8], encoding: Id) -> PyResult<Option<Vec<u8>>> {
    Ok(match (encoding, Decoder::of(encoding)) {
        (UTF_8, _) => None,
        (ASCII, _) if data.is_ascii() => Some(data.to_vec()),
        (UTF_8_SIG, _) => {
            let body = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
            match std::str::from_utf8(body) {
                Ok(_) => Some(body.to_vec()),
                Err(_) => host.to_utf8(data, encoding)?,
            }
        }
        (_, Decoder::Wide(wide)) => match wide.to_utf8(data) {
            Some(text) => Some(text),
            None => host.to_utf8(data, encoding)?,
        },
        (_, Decoder::Single(_)) => {
            let characters = data.iter().filter_map(|byte| encoding.character(*byte).0);
            let text: String = characters
                .filter_map(|it| char::from_u32(it.into()))
                .collect();
            Some(text.into_bytes())
        }
        _ => host.to_utf8(data, encoding)?,
    })
}
