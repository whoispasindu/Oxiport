//! Character properties from the running Python's Unicode tables.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::stop::Found;

#[derive(Clone, Copy, Debug)]
pub struct Letter {
    pub space: bool,
    pub alpha: bool,
    pub word: bool,
}

#[derive(Debug, Default)]
pub struct Letters(HashMap<char, Letter>);

impl Letters {
    pub fn get(&mut self, ch: char) -> Found<Letter> {
        if ch.is_ascii() {
            return Ok(Letter {
                space: matches!(ch, '\t'..='\r' | '\x1c'..='\x1f' | ' '),
                alpha: ch.is_ascii_alphabetic(),
                word: ch.is_ascii_alphanumeric() || ch == '_',
            });
        }
        if let Some(letter) = self.0.get(&ch) {
            return Ok(*letter);
        }
        let letter = Python::attach(|py| -> PyResult<Letter> {
            let mut buf = [0; 4];
            let value = PyString::new(py, ch.encode_utf8(&mut buf));
            let alpha = value
                .call_method0(pyo3::intern!(py, "isalpha"))?
                .is_truthy()?;
            Ok(Letter {
                space: value
                    .call_method0(pyo3::intern!(py, "isspace"))?
                    .is_truthy()?,
                alpha,
                word: alpha
                    || value
                        .call_method0(pyo3::intern!(py, "isalnum"))?
                        .is_truthy()?,
            })
        })?;
        self.0.insert(ch, letter);
        Ok(letter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_ascii_space() -> Found<()> {
        let mut letters = Letters::default();
        assert!(letters.get('\x1c')?.space);
        assert!(letters.get('\x0b')?.space);
        assert!(!letters.get('\x1b')?.space);
        assert!(letters.get('_')?.word);
        Ok(())
    }
}
