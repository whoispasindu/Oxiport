//! Pure Rust PDF token scanners and `io.BytesIO` stream adapter.

pub mod comment;
pub mod hex_string;
pub mod stream;
pub mod string;
pub mod whitespace;

/// Outcome of scanning a prefix window of a stream.
#[derive(Debug, PartialEq, Eq)]
pub enum Scan<T> {
    /// Finished scanning, returning the value and total bytes consumed.
    Done(T, usize),
    /// Hit the end of the current window before the token ended.
    NeedMore,
    /// Input would warn, raise, exceed a limit or needs the Python code.
    NotMine,
}
