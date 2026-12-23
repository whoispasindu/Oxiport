//! What a stage of the detection found.

use crate::tables::Id;

/// The confidence of the stages that look at declarations and fixed patterns.
pub const CERTAIN: f64 = 0.95;

/// One possible answer.
#[derive(Clone, Copy)]
pub struct Found {
    pub encoding: Option<Id>,
    pub confidence: f64,
    pub language: Option<u8>,
    pub mime: Option<&'static str>,
}

impl Found {
    pub fn new(encoding: Id, confidence: f64) -> Self {
        Self {
            encoding: Some(encoding),
            confidence,
            language: None,
            mime: None,
        }
    }

    /// Something that is not text.
    pub fn file(mime: &'static str, confidence: f64) -> Self {
        Self {
            encoding: None,
            confidence,
            language: None,
            mime: Some(mime),
        }
    }
}
