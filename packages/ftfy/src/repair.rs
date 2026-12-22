//! Finds out how text was decoded wrongly, and decodes it again.

use pyo3::prelude::*;

use crate::bytes::{is_altered, replace_lossy_sequences, restore_byte_a0};
use crate::chars::{CHARACTERS, Summary, is_sloppy, traits};
use crate::config::Config;
use crate::encodings::{encode, is_latin_1, is_possible, latin_1_as_windows_1252};
use crate::fixes::fix_c1_controls;
use crate::garbled::looks_garbled;
use crate::pause::Pauses;
use crate::stop::Outcome;
use crate::tables::ENCODINGS;
use crate::variants;

/// One step of an explanation: what to do, and with which encoding or function.
pub type Step = (&'static str, &'static str);

/// Repairs a text until nothing changes any more, and adds the steps that did it.
pub fn fix_encoding(
    py: Python<'_>,
    text: &str,
    config: &Config,
    steps: &mut Vec<Step>,
) -> Outcome<Option<String>> {
    let mut fixed = None;
    let mut pauses = Pauses::default();
    loop {
        let current = fixed.as_deref().unwrap_or(text);
        let Some(next) = fix_once(py, current, config, steps)? else {
            return Ok(fixed);
        };
        if next == current {
            return Ok(fixed);
        }
        pauses.after(py, next.len())?;
        fixed = Some(next);
    }
}

fn fix_once(
    py: Python<'_>,
    text: &str,
    config: &Config,
    steps: &mut Vec<Step>,
) -> Outcome<Option<String>> {
    let summary = Summary::of(text);
    if !summary.has(traits::NOT_ASCII) || !looks_garbled(py, text)? {
        return Ok(None);
    }
    for (number, (encoding, _)) in ENCODINGS.iter().enumerate() {
        if is_possible(summary.encodings, number)
            && let Some(fixed) = decode_as_utf8(encode(text, number), encoding, config, steps)
        {
            return Ok(Some(fixed));
        }
    }
    if config.decode_inconsistent_utf8 {
        let fixed = decode_inconsistent_utf8(py, text)?;
        if fixed != text {
            steps.push(("apply", "decode_inconsistent_utf8"));
            return Ok(Some(fixed));
        }
    }
    if is_latin_1(summary.encodings)
        && let Some(fixed) = latin_1_as_windows_1252(text).filter(|fixed| fixed != text)
    {
        steps.extend([("encode", "latin-1"), ("decode", "windows-1252")]);
        return Ok(Some(fixed));
    }
    if config.fix_c1_controls && summary.has(traits::C1) {
        steps.push(("transcode", "fix_c1_controls"));
        return Ok(Some(fix_c1_controls(text)));
    }
    Ok(None)
}

/// Decodes the bytes of a wrong encoding as UTF-8, if they are close enough to it.
fn decode_as_utf8(
    mut bytes: Vec<u8>,
    encoding: &'static str,
    config: &Config,
    steps: &mut Vec<Step>,
) -> Option<String> {
    let mut plan = vec![("encode", encoding)];
    if config.restore_byte_a0 && encoding != "macroman" && is_altered(&bytes) {
        bytes = restore_byte_a0(&bytes);
        plan.push(("transcode", "restore_byte_a0"));
    }
    if config.replace_lossy_sequences && is_sloppy(encoding) {
        let replaced = replace_lossy_sequences(&bytes);
        if replaced != bytes {
            plan.push(("transcode", "replace_lossy_sequences"));
            bytes = replaced;
        }
    }
    let (decoding, fixed) = if bytes.contains(&0xed) || bytes.contains(&0xc0) {
        ("utf-8-variants", variants::decode(&bytes)?)
    } else {
        ("utf-8", String::from_utf8(bytes).ok()?)
    };
    plan.push(("decode", decoding));
    steps.extend(plan);
    Some(fixed)
}

/// Repairs the parts of a text that look like UTF-8, each on its own.
pub fn decode_inconsistent_utf8(py: Python<'_>, text: &str) -> Outcome<String> {
    let mut fixed = String::with_capacity(text.len());
    let mut position = 0;
    let mut pauses = Pauses::default();
    while let Some((start, end)) = find_sequences(text, position) {
        let part = &text[start..end];
        fixed.push_str(&text[position..start]);
        let repaired = if part.len() < text.len() && looks_garbled(py, part)? {
            fix_encoding(py, part, &Config::DEFAULT, &mut Vec::new())?
        } else {
            None
        };
        fixed.push_str(repaired.as_deref().unwrap_or(part));
        pauses.after(py, end - position)?;
        position = end;
    }
    fixed.push_str(&text[position..]);
    Ok(fixed)
}

/// Finds the next run of characters that look like UTF-8 sequences, and do not follow another such character.
fn find_sequences(text: &str, from: usize) -> Option<(usize, usize)> {
    let characters = &*CHARACTERS;
    let mut previous = text[..from].chars().next_back();
    for (offset, character) in text[from..].char_indices() {
        let is_inside = previous.is_some_and(|previous| {
            characters.info(previous).traits & traits::CONTINUATION_STRICT != 0
        });
        previous = Some(character);
        if is_inside {
            continue;
        }
        let start = from + offset;
        let mut end = start;
        while let Some(length) = sequence_length(&text[end..]) {
            end += length;
        }
        if end > start {
            return Some((start, end));
        }
    }
    None
}

/// Returns the length of what looks like one UTF-8 sequence at the start of a text.
fn sequence_length(text: &str) -> Option<usize> {
    let characters = &*CHARACTERS;
    let mut rest = text.chars();
    let first = characters.info(rest.next()?).traits;
    let kinds = [traits::FIRST_OF_2, traits::FIRST_OF_3, traits::FIRST_OF_4];
    if kinds.iter().all(|kind| first & kind == 0) {
        return None;
    }
    let is_continuation =
        |character: &char| characters.info(*character).traits & traits::CONTINUATION != 0;
    let continuations = rest.take_while(is_continuation).take(kinds.len()).count();
    let needed = (1..=continuations).find(|count| first & kinds[count - 1] != 0)?;
    Some(text.chars().take(needed + 1).map(char::len_utf8).sum())
}
