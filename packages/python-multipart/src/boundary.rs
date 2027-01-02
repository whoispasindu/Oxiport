//! Preamble, boundary-padding, and end-boundary transitions for `Machine`.

use crate::event::{Event, FLAG_PART_BOUNDARY, MultipartState, Name};
use crate::machine::Machine;
use crate::search::{find_preamble_boundary, partial_tail, skip_padding};
use crate::stop::{Found, Stop};

impl Machine<'_> {
    pub(crate) fn step_preamble(&mut self, ch: u8) -> Found<()> {
        let blen = self.boundary.len();
        if self.index == 0 {
            if let Some(found) =
                find_preamble_boundary(&self.finder, self.data, self.pos, blen, &mut self.watch)?
            {
                self.pos = found + blen;
                self.index = blen;
            } else {
                self.index = partial_tail(self.data, self.boundary, self.pos);
                self.pos = self.data.len();
            }
            return Ok(());
        }
        if self.index < blen {
            if self.boundary.get(self.index) == Some(&ch) {
                self.index += 1;
                self.pos += 1;
            } else {
                self.index = 0;
            }
        } else if self.index == blen {
            self.step_preamble_trailer(ch, blen);
        } else if self.index == blen + 1 {
            if ch == b'\n' {
                self.begin_part();
                self.pos += 1;
            } else {
                self.index = 0;
            }
        } else if self.index == blen + 2 {
            if ch == b'-' {
                self.events.push(Event::Notify(Name::End));
                self.state = MultipartState::End;
                self.pos += 1;
            } else {
                self.index = 0;
            }
        } else {
            self.step_preamble_padding();
        }
        Ok(())
    }

    fn step_preamble_trailer(&mut self, ch: u8, blen: usize) {
        match ch {
            b'\r' => {
                self.index = blen + 1;
                self.pos += 1;
            }
            b'-' => {
                self.index = blen + 2;
                self.pos += 1;
            }
            b' ' | b'\t' => {
                self.index = blen + 3;
                self.pos += 1;
            }
            _ => self.index = 0,
        }
    }

    fn step_preamble_padding(&mut self) {
        self.pos = skip_padding(self.data, self.pos);
        let Some(&ch) = self.data.get(self.pos) else {
            return;
        };
        if ch == b'\r' {
            self.index = self.boundary.len() + 1;
            self.pos += 1;
        } else {
            self.index = 0;
        }
    }

    pub(crate) fn step_boundary_padding(&mut self, ch: u8) -> Found<()> {
        if self.index == 0 {
            self.pos = skip_padding(self.data, self.pos);
            let Some(&next) = self.data.get(self.pos) else {
                return Ok(());
            };
            if next == b'\r' {
                self.index = 1;
                self.pos += 1;
                return Ok(());
            }
            return Err(Stop::NotMine);
        }
        if ch != b'\n' {
            return Err(Stop::NotMine);
        }
        if (self.flags & FLAG_PART_BOUNDARY) != 0 {
            self.flags &= !FLAG_PART_BOUNDARY;
            self.events.push(Event::Notify(Name::PartEnd));
        }
        self.begin_part();
        self.pos += 1;
        Ok(())
    }

    pub(crate) fn step_end_boundary(&mut self, ch: u8) -> Found<()> {
        if self.index == self.boundary.len() - 1 {
            if ch != b'-' {
                return Err(Stop::NotMine);
            }
            self.index += 1;
            self.events.push(Event::Notify(Name::End));
            self.state = MultipartState::End;
        }
        self.pos += 1;
        Ok(())
    }
}
