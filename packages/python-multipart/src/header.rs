//! Header state transitions for the multipart state machine.

use crate::event::{Event, MultipartState, Name};
use crate::machine::Machine;
use crate::search::is_token_slice;
use crate::stop::{Found, Stop};

impl Machine<'_> {
    pub(crate) fn step_header_field_start(&mut self, ch: u8) -> Found<()> {
        if self
            .data
            .get(self.pos..)
            .is_some_and(|s| s.starts_with(b"\r\n"))
        {
            self.events.push(Event::Notify(Name::HeadersFinished));
            self.index = 2;
            self.flags = 0;
            self.state = MultipartState::PartDataStart;
            self.pos += 2;
            return Ok(());
        }
        self.index = 0;
        if ch != b'\r' {
            self.header_count = self.header_count.checked_add(1).ok_or(Stop::NotMine)?;
            if self.header_count > self.max_header_count {
                return Err(Stop::NotMine);
            }
            self.header_size = 0;
        }
        let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
        self.set_mark(Name::HeaderField, pos_i64);
        if ch != b'\r' {
            self.events.push(Event::Notify(Name::HeaderBegin));
        }
        self.state = MultipartState::HeaderField;
        Ok(())
    }

    pub(crate) fn step_header_field(&mut self, ch: u8) -> Found<()> {
        if ch == b'\r' && self.index == 0 {
            self.pop_mark(Name::HeaderField);
            self.state = MultipartState::HeadersAlmostDone;
            self.pos += 1;
            return Ok(());
        }
        let rest = self.data.get(self.pos..).ok_or(Stop::NotMine)?;
        let colon = memchr::memchr(b':', rest).map(|rel| self.pos + rel);
        let end = colon.unwrap_or(self.data.len());
        let span = end - self.pos;
        let amount = if colon.is_some() { span + 1 } else { span };
        self.advance_header_size(amount)?;
        let field = self.data.get(self.pos..end).ok_or(Stop::NotMine)?;
        if !is_token_slice(field) {
            return Err(Stop::NotMine);
        }
        self.index = self.index.checked_add(span).ok_or(Stop::NotMine)?;
        if let Some(colon_pos) = colon {
            if self.index == 0 {
                return Err(Stop::NotMine);
            }
            self.pos = colon_pos;
            let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
            self.data_callback(Name::HeaderField, pos_i64, false)?;
            self.state = MultipartState::HeaderValueStart;
            self.pos += 1;
        } else {
            self.pos = self.data.len();
        }
        Ok(())
    }

    pub(crate) fn step_header_value_start(&mut self, ch: u8) -> Found<()> {
        if ch == b' ' {
            let start = self.pos;
            while self.data.get(self.pos) == Some(&b' ') {
                self.pos += 1;
            }
            self.advance_header_size(self.pos - start)?;
            return Ok(());
        }
        let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
        self.set_mark(Name::HeaderValue, pos_i64);
        self.state = MultipartState::HeaderValue;
        Ok(())
    }

    pub(crate) fn step_header_value(&mut self) -> Found<()> {
        let rest = self.data.get(self.pos..).ok_or(Stop::NotMine)?;
        let cr = memchr::memchr(b'\r', rest).map(|rel| self.pos + rel);
        let end = cr.unwrap_or(self.data.len());
        self.advance_header_size(end - self.pos)?;
        let span = self.data.get(self.pos..end).ok_or(Stop::NotMine)?;
        if memchr::memchr(b'\n', span).is_some() {
            return Err(Stop::NotMine);
        }
        if let Some(cr_pos) = cr {
            self.pos = cr_pos;
            let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
            self.data_callback(Name::HeaderValue, pos_i64, false)?;
            self.events.push(Event::Notify(Name::HeaderEnd));
            self.header_size = 0;
            if self
                .data
                .get(cr_pos..)
                .is_some_and(|s| s.starts_with(b"\r\n"))
            {
                self.pos += 2;
                self.state = MultipartState::HeaderFieldStart;
            } else {
                self.pos += 1;
                self.state = MultipartState::HeaderValueAlmostDone;
            }
        } else {
            self.pos = self.data.len();
        }
        Ok(())
    }

    pub(crate) fn step_header_value_almost_done(&mut self, ch: u8) -> Found<()> {
        if ch != b'\n' {
            return Err(Stop::NotMine);
        }
        self.state = MultipartState::HeaderFieldStart;
        self.pos += 1;
        Ok(())
    }

    pub(crate) fn step_headers_almost_done(&mut self, ch: u8) -> Found<()> {
        if ch != b'\n' {
            return Err(Stop::NotMine);
        }
        self.events.push(Event::Notify(Name::HeadersFinished));
        self.index = 2;
        self.flags = 0;
        self.state = MultipartState::PartDataStart;
        self.pos += 1;
        Ok(())
    }
}
