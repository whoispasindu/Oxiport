//! The steps of `format`.

mod aligned;
mod cases;
mod comments;
mod keywords;
mod lines;
mod operators;
mod output;
mod preprocess;
mod reindent;
mod serialize;
mod spaces;

pub use aligned::Aligned;
pub use output::{Language, Output};
pub use preprocess::{Case, Preprocess};
pub use reindent::{Layout, Reindent};
pub use serialize::serialize;

pub use comments::strip_comments;
pub use operators::space_operators;
pub use spaces::strip_spaces;
