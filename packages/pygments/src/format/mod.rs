//! Writes tokens as HTML or with the colors of a terminal.

mod html;
mod source;
mod styles;
mod terminal;

pub use html::HtmlLines;
pub use terminal::{Breaks, write_terminal};
