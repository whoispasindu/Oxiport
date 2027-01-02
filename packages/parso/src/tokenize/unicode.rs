//! Ask the running Python about its Unicode identifier rules.

use super::{Kind, Token};
use crate::stop::{Found, Watch};
use pyo3::prelude::*;
use pyo3::types::PyString;

fn valid(py: Python<'_>, text: &str) -> PyResult<bool> {
    PyString::new(py, text)
        .call_method0(pyo3::intern!(py, "isidentifier"))?
        .is_truthy()
}

pub(super) fn split(mut token: Token, out: &mut Vec<Token>, watch: &mut Watch) -> Found<()> {
    Python::attach(|py| {
        if valid(py, &token.value)? {
            out.push(token);
            return Ok(());
        }
        let text = std::mem::take(&mut token.value);
        for ch in text.chars() {
            watch.step()?;
            let legal = if token.kind == Kind::Name && !token.value.is_empty() {
                valid(py, &format!("a{ch}"))?
            } else {
                valid(py, ch.encode_utf8(&mut [0; 4]))?
            };
            let kind = if legal { Kind::Name } else { Kind::Error };
            if token.kind != kind && !token.value.is_empty() {
                let mut pos = token.pos;
                pos.1 = pos.1.saturating_add(token.value.chars().count());
                out.push(token);
                token = Token::empty(kind, pos);
            }
            token.kind = kind;
            token.value.push(ch);
        }
        out.push(token);
        Ok(())
    })
}
