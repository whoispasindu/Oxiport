//! Phase 1 pure-Rust state machine for `MultipartParser`.

use memchr::memmem::Finder;

use crate::event::{
    Event, FLAG_LAST_BOUNDARY, FLAG_PART_BOUNDARY, LookbackKind, MAX_EVENTS, Marks, MultipartState,
    Name,
};
use crate::search::skip_crlf;
use crate::stop::{Found, Stop, Watch};

/// Mutable parser state snapshot read before running Phase 1.
#[derive(Debug, Clone, Copy)]
pub struct MultipartInput {
    pub state: MultipartState,
    pub index: usize,
    pub flags: i64,
    pub header_count: i64,
    pub header_size: i64,
    pub max_header_count: i64,
    pub max_header_size: i64,
    pub marks: Marks,
}

/// Output of Phase 1: updated parser fields and ordered events to replay.
#[derive(Debug)]
pub struct MultipartOutput {
    pub state: MultipartState,
    pub index: usize,
    pub flags: i64,
    pub header_count: i64,
    pub header_size: i64,
    pub events: Vec<Event>,
}

/// Stateful stepper for one chunk of multipart input.
pub(crate) struct Machine<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) boundary: &'a [u8],
    pub(crate) finder: Finder<'a>,
    pub(crate) state: MultipartState,
    pub(crate) index: usize,
    pub(crate) flags: i64,
    pub(crate) entry_flags: i64,
    pub(crate) header_count: i64,
    pub(crate) header_size: i64,
    pub(crate) max_header_count: i64,
    pub(crate) max_header_size: i64,
    pub(crate) marks: Marks,
    pub(crate) events: Vec<Event>,
    pub(crate) pos: usize,
    pub(crate) watch: Watch,
}

/// Runs the multipart state machine over one byte slice.
pub fn run_multipart(
    data: &[u8],
    boundary: &[u8],
    input: MultipartInput,
) -> Found<MultipartOutput> {
    if boundary.len() < 4 {
        return Err(Stop::NotMine);
    }
    let mut machine = Machine {
        data,
        boundary,
        finder: Finder::new(boundary),
        state: input.state,
        index: input.index,
        flags: input.flags,
        entry_flags: input.flags,
        header_count: input.header_count,
        header_size: input.header_size,
        max_header_count: input.max_header_count,
        max_header_size: input.max_header_size,
        marks: input.marks,
        events: Vec::new(),
        pos: 0,
        watch: Watch::default(),
    };
    machine.run()
}

impl Machine<'_> {
    fn run(&mut self) -> Found<MultipartOutput> {
        while let Some(&ch) = self.data.get(self.pos) {
            self.watch.step()?;
            if self.events.len() > MAX_EVENTS {
                return Err(Stop::NotMine);
            }
            match self.state {
                MultipartState::Start => self.step_start(ch),
                MultipartState::StartBoundary => self.step_start_boundary(ch)?,
                MultipartState::Preamble => self.step_preamble(ch)?,
                MultipartState::HeaderFieldStart => self.step_header_field_start(ch)?,
                MultipartState::HeaderField => self.step_header_field(ch)?,
                MultipartState::HeaderValueStart => self.step_header_value_start(ch)?,
                MultipartState::HeaderValue => self.step_header_value()?,
                MultipartState::HeaderValueAlmostDone => self.step_header_value_almost_done(ch)?,
                MultipartState::HeadersAlmostDone => self.step_headers_almost_done(ch)?,
                MultipartState::PartDataStart => self.step_part_data_start(ch)?,
                MultipartState::PartData => self.step_part_data(ch)?,
                MultipartState::BoundaryPadding => self.step_boundary_padding(ch)?,
                MultipartState::EndBoundary => self.step_end_boundary(ch)?,
                MultipartState::End => {
                    self.pos = self.data.len();
                    break;
                }
                MultipartState::PartDataEnd => return Err(Stop::NotMine),
            }
        }
        let len_i64 = i64::try_from(self.data.len()).map_err(|_| Stop::NotMine)?;
        let idx_i64 = i64::try_from(self.index).map_err(|_| Stop::NotMine)?;
        let part_end = len_i64.checked_sub(idx_i64).ok_or(Stop::NotMine)?;
        self.data_callback(Name::HeaderField, len_i64, true)?;
        self.data_callback(Name::HeaderValue, len_i64, true)?;
        self.data_callback(Name::PartData, part_end, true)?;
        Ok(MultipartOutput {
            state: self.state,
            index: self.index,
            flags: self.flags,
            header_count: self.header_count,
            header_size: self.header_size,
            events: std::mem::take(&mut self.events),
        })
    }

    pub(crate) fn set_mark(&mut self, name: Name, value: i64) {
        self.marks.set(name, value);
        self.events.push(Event::SetMark(name, value));
    }

    pub(crate) fn pop_mark(&mut self, name: Name) {
        if self.marks.pop(name).is_some() {
            self.events.push(Event::PopMark(name));
        }
    }

    pub(crate) fn begin_part(&mut self) {
        self.events.push(Event::Notify(Name::PartBegin));
        self.header_count = 0;
        self.header_size = 0;
        self.index = 0;
        self.state = MultipartState::HeaderFieldStart;
    }

    pub(crate) fn advance_header_size(&mut self, amount: usize) -> Found<()> {
        let delta = i64::try_from(amount).map_err(|_| Stop::NotMine)?;
        self.header_size = self.header_size.checked_add(delta).ok_or(Stop::NotMine)?;
        if self.header_size > self.max_header_size {
            return Err(Stop::NotMine);
        }
        Ok(())
    }

    pub(crate) fn data_callback(&mut self, name: Name, end_i: i64, remaining: bool) -> Found<()> {
        let Some(marked) = self.marks.get(name) else {
            return Ok(());
        };
        if end_i > marked {
            if marked >= 0 {
                let start = usize::try_from(marked).map_err(|_| Stop::NotMine)?;
                let end = usize::try_from(end_i).map_err(|_| Stop::NotMine)?;
                self.events.push(Event::Slice { name, start, end });
            } else {
                self.emit_lookback(name, marked, end_i)?;
            }
        }
        if remaining {
            let len_i64 = i64::try_from(self.data.len()).map_err(|_| Stop::NotMine)?;
            let next = end_i.checked_sub(len_i64).ok_or(Stop::NotMine)?;
            self.set_mark(name, next);
        } else {
            self.pop_mark(name);
        }
        Ok(())
    }

    fn emit_lookback(&mut self, name: Name, marked: i64, end_i: i64) -> Found<()> {
        let lookbehind = marked.checked_neg().ok_or(Stop::NotMine)?;
        let len = usize::try_from(lookbehind).map_err(|_| Stop::NotMine)?;
        let kind = if len <= self.boundary.len() {
            LookbackKind::Boundary
        } else if (self.entry_flags & FLAG_PART_BOUNDARY) != 0 {
            LookbackKind::PartBoundary
        } else if (self.entry_flags & FLAG_LAST_BOUNDARY) != 0 {
            LookbackKind::LastBoundary
        } else {
            return Err(Stop::NotMine);
        };
        self.events.push(Event::Lookback { name, kind, len });
        if end_i > 0 {
            let end = usize::try_from(end_i).map_err(|_| Stop::NotMine)?;
            self.events.push(Event::Slice {
                name,
                start: 0,
                end,
            });
        }
        Ok(())
    }

    fn step_start(&mut self, mut ch: u8) {
        if ch == b'\r' || ch == b'\n' {
            self.pos = skip_crlf(self.data, self.pos);
            let Some(&next) = self.data.get(self.pos) else {
                return;
            };
            ch = next;
        }
        self.index = 0;
        self.state = if ch == b'-' {
            MultipartState::StartBoundary
        } else {
            MultipartState::Preamble
        };
    }

    fn step_start_boundary(&mut self, ch: u8) -> Found<()> {
        let blen = self.boundary.len();
        let tail = self.boundary.get(2..).ok_or(Stop::NotMine)?;
        if self.index == 0
            && self
                .data
                .get(self.pos..)
                .is_some_and(|s| s.starts_with(tail))
        {
            self.index = blen - 2;
            self.pos += self.index;
            return Ok(());
        }
        if self.index == blen - 2 {
            match ch {
                b'-' => {
                    self.state = MultipartState::EndBoundary;
                    self.index += 1;
                }
                b' ' | b'\t' => {
                    self.index = 0;
                    self.state = MultipartState::BoundaryPadding;
                }
                b'\r' => self.index += 1,
                _ => return Err(Stop::NotMine),
            }
        } else if self.index == blen - 1 {
            if ch != b'\n' {
                return Err(Stop::NotMine);
            }
            self.begin_part();
        } else {
            let expected = self
                .index
                .checked_add(2)
                .and_then(|idx| self.boundary.get(idx))
                .ok_or(Stop::NotMine)?;
            if ch != *expected {
                return Err(Stop::NotMine);
            }
            self.index += 1;
        }
        self.pos += 1;
        Ok(())
    }
}
