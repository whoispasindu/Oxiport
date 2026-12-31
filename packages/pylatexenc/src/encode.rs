//! Encodes normalized text with one lookup per distinct character.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::letters::Letters;
use crate::rules::{Encoder, Protection, Rules};
use crate::stop::{Found, Stop, Watch};
use crate::values;

pub fn run<'py>(
    config: &Encoder,
    encoder: &Bound<'py, PyAny>,
    input: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyString>> {
    let py = input.py();
    let text = values::text(input)?;
    let rules = config.rules(encoder)?;
    let normalized = if text.is_ascii() {
        None
    } else {
        Some(
            config
                .normalize
                .bind(py)
                .call1((pyo3::intern!(py, "NFC"), input))?,
        )
    };
    let text = match &normalized {
        Some(s) => values::text(s)?,
        None => text,
    };
    let work = || render(&text, &rules);
    let output = if text.len() >= 4096 {
        py.detach(work)
    } else {
        work()
    }?;
    Ok(PyString::new(py, &output))
}

#[derive(Debug, Default)]
struct Replacements {
    letters: Letters,
    watch: Watch,
}

fn render(text: &str, rules: &Rules) -> Found<String> {
    let mut ascii: [Option<String>; 128] = std::array::from_fn(|_| None);
    let mut others = HashMap::new();
    let mut replacements = Replacements::default();
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        replacements.watch.step()?;
        if rules.skip && ch < '\x7f' {
            out.push(ch);
            continue;
        }
        let existing = if let Some(slot) = ascii.get_mut(ch as usize) {
            slot
        } else {
            others.entry(ch).or_insert(None)
        };
        if existing.is_none() {
            *existing = Some(replacements.replacement(ch, rules)?);
        }
        if let Some(replacement) = existing {
            out.push_str(replacement);
        }
    }
    Ok(out)
}

impl Replacements {
    fn replacement(&mut self, ch: char, rules: &Rules) -> Found<String> {
        let found = Python::attach(|py| -> Found<Option<String>> {
            for dict in &rules.dicts {
                self.watch.step()?;
                if let Some(value) = dict.bind(py).get_item(u32::from(ch))? {
                    return Ok(Some(values::text(&value)?.into_owned()));
                }
            }
            Ok(None)
        })?;
        if let Some(value) = found {
            return self.protect(value, rules.protection);
        }
        if matches!(ch, ' '..='\x7f' | '\t' | '\r' | '\n') {
            return Ok(ch.to_string());
        }
        Err(Stop::NotMine)
    }

    fn protect(&mut self, value: String, protection: Protection) -> Found<String> {
        let braces = match protection {
            Protection::None => false,
            Protection::AlmostAll => value.starts_with('\\'),
            Protection::All => true,
            Protection::Braces | Protection::AfterMacro => self.dangling(&value)?,
        };
        if !braces {
            return Ok(value);
        }
        if protection == Protection::AfterMacro {
            Ok(value + "{}")
        } else {
            Ok(format!("{{{value}}}"))
        }
    }

    fn dangling(&mut self, value: &str) -> Found<bool> {
        let mut letters = false;
        for ch in value.chars().rev() {
            self.watch.step()?;
            if ch == '\\' {
                return Ok(letters);
            }
            if !self.letters.get(ch)?.alpha {
                return Ok(false);
            }
            letters = true;
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protection_schemes() -> Found<()> {
        let mut replacements = Replacements::default();
        assert_eq!(
            replacements.protect(r"\foo".into(), Protection::Braces)?,
            r"{\foo}"
        );
        assert_eq!(
            replacements.protect(r"!\foo".into(), Protection::AfterMacro)?,
            r"!\foo{}"
        );
        assert_eq!(
            replacements.protect(r"\!".into(), Protection::Braces)?,
            r"\!"
        );
        assert_eq!(
            replacements.protect(r"\!".into(), Protection::AlmostAll)?,
            r"{\!}"
        );
        assert_eq!(replacements.protect("".into(), Protection::All)?, "{}");
        Ok(())
    }
}
