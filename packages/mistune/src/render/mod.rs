//! Makes HTML of tokens.

mod attributes;
mod builtin;
mod calls;

pub use calls::{Calls, Found, Piece, options, pieces};

use pyo3::prelude::*;

use crate::blocks::Stop;
use crate::plan::Maker;
use crate::token::{Body, Token};
use crate::url::Protocols;

/// The options of a renderer that can change at any time.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub escapes: bool,
    pub protocols: Protocols,
}

/// Something that is no usual string, which a Python function has made.
pub type Odd = Option<Py<PyAny>>;

/// Renders tokens to one string.
pub struct Renderer<'c, 'py> {
    pub options: Options,
    /// The Python side, if some kinds of tokens need it.
    pub calls: Option<&'c mut Calls<'py>>,
    pub made: String,
}

impl Renderer<'_, '_> {
    /// `HTMLRenderer.render_tokens`. Gives the result if it is no usual string, and adds it to the output otherwise.
    pub fn all(&mut self, tokens: &[Token]) -> Result<Odd, Stop> {
        let start = self.made.len();
        let mut odd = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            if let Some(found) = self.token(token)? {
                odd.push((index, self.made.split_off(start), found));
            }
        }
        if odd.is_empty() {
            return Ok(None);
        }
        let rest = self.made.split_off(start);
        calls::join(tokens.len(), odd, &rest).map(Some)
    }

    /// `HTMLRenderer.render_token`.
    pub fn token(&mut self, token: &Token) -> Result<Odd, Stop> {
        let maker = self.calls.as_ref().map(|calls| calls.maker(token.kind));
        match maker {
            None | Some(Maker::Rust) => self.builtin(token),
            Some(_) => self.call(token),
        }
    }

    /// Renders what is inside a token.
    fn body(&mut self, token: &Token) -> Result<Odd, Stop> {
        match &token.body {
            Body::Children(children) => self.all(children),
            _ => Ok(None),
        }
    }
}
