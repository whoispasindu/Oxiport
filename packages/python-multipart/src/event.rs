//! Shared parser states, callback names, marks, and event types.

use pyo3::prelude::*;

/// Flag marking a boundary followed by CR.
pub const FLAG_PART_BOUNDARY: i64 = 1;
/// Flag marking a boundary followed by hyphen.
pub const FLAG_LAST_BOUNDARY: i64 = 2;
/// Minimum chunk length at which pure-Rust parsing releases the GIL.
pub const DETACH_THRESHOLD: usize = 65_536;
/// Number of events one write may collect; longer lists run in the original code.
pub const MAX_EVENTS: usize = 1 << 20;

/// Releases the GIL for large pure-Rust chunks.
pub fn run_detached<T: Send>(py: Python<'_>, len: usize, work: impl FnOnce() -> T + Send) -> T {
    if len >= DETACH_THRESHOLD {
        py.detach(work)
    } else {
        work()
    }
}

/// States of `MultipartParser`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultipartState {
    Start,
    StartBoundary,
    HeaderFieldStart,
    HeaderField,
    HeaderValueStart,
    HeaderValue,
    HeaderValueAlmostDone,
    HeadersAlmostDone,
    PartDataStart,
    PartData,
    PartDataEnd,
    EndBoundary,
    End,
    BoundaryPadding,
    Preamble,
}

/// States of `QuerystringParser`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryState {
    BeforeField,
    FieldName,
    FieldData,
}

/// Callback and mark names emitted by `MultipartParser`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    PartBegin,
    PartData,
    PartEnd,
    HeaderBegin,
    HeaderField,
    HeaderValue,
    HeaderEnd,
    HeadersFinished,
    End,
}

/// Source buffer for a look-behind callback slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookbackKind {
    Boundary,
    PartBoundary,
    LastBoundary,
}

/// Optional byte appended to `boundary` for a partial match in `PART_DATA_START`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trailer {
    None,
    Cr,
    Hyphen,
}

/// Events produced by Phase 1 of `MultipartParser`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Notify(Name),
    Slice {
        name: Name,
        start: usize,
        end: usize,
    },
    Lookback {
        name: Name,
        kind: LookbackKind,
        len: usize,
    },
    Partial {
        trailer: Trailer,
        start: usize,
        end: usize,
    },
    SetMark(Name, i64),
    PopMark(Name),
}

/// Events produced by Phase 1 of `QuerystringParser`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryEvent {
    FieldStart,
    FieldName(usize, usize),
    FieldData(usize, usize),
    FieldEnd,
}

/// Tracked marks for header fields, header values, and part data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marks {
    pub header_field: Option<i64>,
    pub header_value: Option<i64>,
    pub part_data: Option<i64>,
}

impl Marks {
    pub fn get(&self, name: Name) -> Option<i64> {
        match name {
            Name::HeaderField => self.header_field,
            Name::HeaderValue => self.header_value,
            Name::PartData => self.part_data,
            _ => None,
        }
    }

    pub fn set(&mut self, name: Name, value: i64) {
        match name {
            Name::HeaderField => self.header_field = Some(value),
            Name::HeaderValue => self.header_value = Some(value),
            Name::PartData => self.part_data = Some(value),
            _ => {}
        }
    }

    pub fn pop(&mut self, name: Name) -> Option<i64> {
        match name {
            Name::HeaderField => self.header_field.take(),
            Name::HeaderValue => self.header_value.take(),
            Name::PartData => self.part_data.take(),
            _ => None,
        }
    }
}
