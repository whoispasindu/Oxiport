//! Shared streaming driver for container XML files (`<sheetData>` and `<sst>`).

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use super::buf::{
    CloseMatch, StreamBuf, match_container_close, match_item_start, skip_xml_ws_prefix,
};
use super::prefix::{MAX_PENDING, PrefixRes, PrefixScanner};
use super::skip::{ElemFinder, FindRes};

#[derive(Debug)]
enum DriverState {
    Prefix(PrefixScanner),
    InBody,
    Tail,
    Passthrough,
    Done,
    Broken,
}

/// Next action requested by [`StreamDriver::step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamEvent {
    NeedMore,
    Broken,
    Done,
    EmitRest,
    PrefixReady(usize),
    EnterTail,
    EmitDeclined(usize),
    TryItem,
    TryCompleteItem(usize),
}

/// Shared prefix/body/tail state machine for `SheetReader` and `StringReader`.
#[derive(Debug)]
pub struct StreamDriver {
    pub buf: StreamBuf,
    pub main_prefix: String,
    pub namespaces: HashMap<String, String>,
    state: DriverState,
    container_local: &'static [u8],
    item_local: &'static [u8],
    pending: Option<ElemFinder>,
}

impl StreamDriver {
    /// Creates a new driver for `root_local`, optional `target_child`, `container_local`, and `item_local`.
    pub fn new(
        root_local: &'static [u8],
        target_child: Option<&'static [u8]>,
        container_local: &'static [u8],
        item_local: &'static [u8],
    ) -> Self {
        Self {
            buf: StreamBuf::new(),
            main_prefix: String::new(),
            namespaces: HashMap::new(),
            state: DriverState::Prefix(PrefixScanner::new(root_local, target_child)),
            container_local,
            item_local,
            pending: None,
        }
    }

    /// Feeds input bytes unless the stream has already finished or broken.
    pub fn feed(&mut self, chunk: &[u8]) {
        if matches!(self.state, DriverState::Broken | DriverState::Done) {
            return;
        }
        self.buf.feed(chunk);
    }

    /// Advances the stream until an action for the caller is ready.
    pub fn step(&mut self, decline_all: bool) -> StreamEvent {
        loop {
            match self.state {
                DriverState::Broken => return StreamEvent::Broken,
                DriverState::Done => return StreamEvent::Done,
                DriverState::Tail | DriverState::Passthrough => return self.step_passthrough(),
                DriverState::Prefix(_) => {
                    if let Some(ev) = self.step_prefix() {
                        return ev;
                    }
                }
                DriverState::InBody => {
                    if let Some(ev) = self.step_body(decline_all) {
                        return ev;
                    }
                }
            }
        }
    }

    /// Transitions into incremental finding after fast-path parsing hit `NeedMore`.
    pub fn mark_item_need_more(&mut self) {
        if self.buf.is_eof() {
            self.state = DriverState::Broken;
        } else {
            self.pending = Some(ElemFinder::new_element(false));
        }
    }

    /// Transitions into incremental skipping after fast-path parsing declined an item.
    pub fn mark_item_declined(&mut self) {
        self.pending = Some(ElemFinder::new_element(true));
    }

    /// Emits `end` bytes from the front of the buffer as `PyBytes` and consumes them.
    pub fn take_piece<'py>(&mut self, py: Python<'py>, end: usize) -> Bound<'py, PyAny> {
        let piece = PyBytes::new(py, self.buf.rest().get(..end).unwrap_or(&[])).into_any();
        self.buf.consume(end);
        piece
    }

    /// Emits all buffered bytes as `PyBytes`, or `b""` when at EOF.
    pub fn take_rest<'py>(&mut self, py: Python<'py>) -> Option<Bound<'py, PyAny>> {
        if !self.buf.is_empty() {
            let out = PyBytes::new(py, self.buf.rest()).into_any();
            self.buf.clear();
            return Some(out);
        }
        if self.buf.is_eof() {
            self.state = DriverState::Done;
            return Some(PyBytes::new(py, &[]).into_any());
        }
        None
    }

    fn step_passthrough(&mut self) -> StreamEvent {
        if !self.buf.is_empty() {
            return StreamEvent::EmitRest;
        }
        if self.buf.is_eof() {
            self.state = DriverState::Done;
            return StreamEvent::Done;
        }
        StreamEvent::NeedMore
    }

    fn step_prefix(&mut self) -> Option<StreamEvent> {
        let res = match self.state {
            DriverState::Prefix(ref mut s) => s.advance(self.buf.rest(), self.buf.is_eof()),
            _ => return None,
        };
        match res {
            PrefixRes::NeedMore => Some(StreamEvent::NeedMore),
            PrefixRes::NotForRust => {
                self.state = DriverState::Broken;
                self.buf.clear();
                Some(StreamEvent::Broken)
            }
            PrefixRes::Passthrough => {
                self.state = DriverState::Passthrough;
                None
            }
            PrefixRes::Ready {
                end,
                main_prefix,
                namespaces,
            } => {
                self.main_prefix = main_prefix;
                self.namespaces = namespaces;
                self.state = DriverState::InBody;
                Some(StreamEvent::PrefixReady(end))
            }
        }
    }

    fn step_body(&mut self, decline_all: bool) -> Option<StreamEvent> {
        if let Some(ref mut finder) = self.pending {
            let found = finder.advance(self.buf.rest());
            return self.step_pending_inner(found, decline_all);
        }
        let ws = skip_xml_ws_prefix(self.buf.rest());
        if ws > 0 {
            self.buf.consume(ws);
        }
        let rest = self.buf.rest();
        if rest.is_empty() {
            return Some(self.need_or_broken());
        }
        if rest.first() != Some(&b'<') {
            return match rest.iter().position(|&b| b == b'<') {
                Some(i) => Some(StreamEvent::EmitDeclined(i)),
                None => Some(self.need_or_broken()),
            };
        }
        let Some(&second) = rest.get(1) else {
            return Some(self.need_or_broken());
        };
        match second {
            b'/' => Some(self.step_close()),
            b'!' => self.step_bang(),
            b'?' => {
                self.pending = Some(ElemFinder::new_pi());
                None
            }
            _ => self.step_open(decline_all),
        }
    }

    fn step_pending_inner(&mut self, res: FindRes, decline_all: bool) -> Option<StreamEvent> {
        match res {
            FindRes::NeedMore => {
                if self.buf.is_eof() {
                    self.state = DriverState::Broken;
                    self.pending = None;
                    return Some(StreamEvent::Broken);
                }
                Some(StreamEvent::NeedMore)
            }
            FindRes::Broken => {
                self.state = DriverState::Broken;
                self.pending = None;
                Some(StreamEvent::Broken)
            }
            FindRes::Found(end) => {
                let declined = self.pending.take().is_none_or(|f| f.declined);
                if declined || decline_all {
                    Some(StreamEvent::EmitDeclined(end))
                } else {
                    Some(StreamEvent::TryCompleteItem(end))
                }
            }
        }
    }

    fn step_close(&mut self) -> StreamEvent {
        match match_container_close(self.buf.rest(), &self.main_prefix, self.container_local) {
            CloseMatch::NeedMore => self.need_or_broken(),
            CloseMatch::Mismatch => {
                self.state = DriverState::Broken;
                StreamEvent::Broken
            }
            CloseMatch::Matched => {
                self.state = DriverState::Tail;
                StreamEvent::EnterTail
            }
        }
    }

    fn step_bang(&mut self) -> Option<StreamEvent> {
        let rest = self.buf.rest();
        if rest.starts_with(b"<!--") {
            self.pending = Some(ElemFinder::new_comment());
            return None;
        }
        if rest.starts_with(b"<![CDATA[") {
            self.pending = Some(ElemFinder::new_cdata());
            return None;
        }
        if b"<!--".starts_with(rest) || b"<![CDATA[".starts_with(rest) {
            return Some(self.need_or_broken());
        }
        self.state = DriverState::Broken;
        Some(StreamEvent::Broken)
    }

    fn step_open(&mut self, decline_all: bool) -> Option<StreamEvent> {
        match match_item_start(self.buf.rest(), &self.main_prefix, self.item_local) {
            CloseMatch::NeedMore => Some(self.need_or_broken()),
            CloseMatch::Mismatch => {
                self.pending = Some(ElemFinder::new_element(true));
                None
            }
            CloseMatch::Matched => {
                if decline_all {
                    self.pending = Some(ElemFinder::new_element(true));
                    None
                } else {
                    Some(StreamEvent::TryItem)
                }
            }
        }
    }

    fn need_or_broken(&mut self) -> StreamEvent {
        if self.buf.is_eof() || self.buf.rest().len() > MAX_PENDING {
            self.state = DriverState::Broken;
            StreamEvent::Broken
        } else {
            StreamEvent::NeedMore
        }
    }
}
