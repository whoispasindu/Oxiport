//! Part-data state transitions for the multipart state machine.

use crate::event::{Event, FLAG_LAST_BOUNDARY, FLAG_PART_BOUNDARY, MultipartState, Name, Trailer};
use crate::machine::Machine;
use crate::search::{find_boundary, is_boundary_follow, partial_tail};
use crate::stop::{Found, Stop};

impl Machine<'_> {
    pub(crate) fn step_part_data_start(&mut self, ch: u8) -> Found<()> {
        if self.index < 2 {
            return Err(Stop::NotMine);
        }
        let blen = self.boundary.len();
        if self.index == 2 && ch != b'-' {
            let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
            self.set_mark(Name::PartData, pos_i64);
            self.index = 0;
            self.state = MultipartState::PartData;
            return Ok(());
        }
        if self.index < blen {
            if self.boundary.get(self.index) == Some(&ch) {
                self.index += 1;
                self.pos += 1;
            } else {
                self.flush_partial_start(Trailer::None)?;
            }
        } else if self.index == blen {
            self.step_part_data_start_trailer(ch)?;
        } else {
            self.step_part_data_start_end(ch)?;
        }
        Ok(())
    }

    fn step_part_data_start_trailer(&mut self, ch: u8) -> Found<()> {
        match ch {
            b'\r' => {
                self.flags = FLAG_PART_BOUNDARY;
                self.index += 1;
                self.pos += 1;
            }
            b'-' => {
                self.flags = FLAG_LAST_BOUNDARY;
                self.index += 1;
                self.pos += 1;
            }
            b' ' | b'\t' => {
                self.flags = FLAG_PART_BOUNDARY;
                self.index = 0;
                self.state = MultipartState::BoundaryPadding;
                self.pos += 1;
            }
            _ => self.flush_partial_start(Trailer::None)?,
        }
        Ok(())
    }

    fn step_part_data_start_end(&mut self, ch: u8) -> Found<()> {
        if (self.flags & FLAG_PART_BOUNDARY) != 0 && ch == b'\n' {
            self.flags = 0;
            self.events.push(Event::Notify(Name::PartEnd));
            self.begin_part();
            self.pos += 1;
        } else if (self.flags & FLAG_LAST_BOUNDARY) != 0 && ch == b'-' {
            self.flags = 0;
            self.events.push(Event::Notify(Name::PartEnd));
            self.events.push(Event::Notify(Name::End));
            self.state = MultipartState::End;
            self.pos += 1;
        } else {
            let trailer = if (self.flags & FLAG_PART_BOUNDARY) != 0 {
                Trailer::Cr
            } else {
                Trailer::Hyphen
            };
            self.flags = 0;
            self.flush_partial_start(trailer)?;
        }
        Ok(())
    }

    fn flush_partial_start(&mut self, trailer: Trailer) -> Found<()> {
        self.events.push(Event::Partial {
            trailer,
            start: 2,
            end: self.index,
        });
        let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
        self.set_mark(Name::PartData, pos_i64);
        self.index = 0;
        self.state = MultipartState::PartData;
        Ok(())
    }

    pub(crate) fn step_part_data(&mut self, ch: u8) -> Found<()> {
        if self.index == 0 {
            return self.part_data_fast_search();
        }
        let prev_index = self.index;
        let blen = self.boundary.len();
        if self.index < blen {
            if self.boundary.get(self.index) == Some(&ch) {
                self.index += 1;
            } else {
                self.index = 0;
            }
        } else if self.index == blen {
            self.part_data_at_boundary(ch, blen)?;
        } else if self.index == blen + 1 && self.part_data_after_boundary(ch)? {
            return Ok(());
        }
        if self.index == 0 && prev_index > 0 {
            return Ok(());
        }
        self.pos += 1;
        Ok(())
    }

    fn part_data_fast_search(&mut self) -> Found<()> {
        let rest = self.data.get(self.pos..).ok_or(Stop::NotMine)?;
        let blen = self.boundary.len();
        if let Some(rel) = self.finder.find(rest) {
            let i0 = self.pos + rel;
            let after = i0 + blen;
            if self
                .data
                .get(after..)
                .is_some_and(|s| s.starts_with(b"\r\n"))
            {
                let i0_i64 = i64::try_from(i0).map_err(|_| Stop::NotMine)?;
                self.data_callback(Name::PartData, i0_i64, false)?;
                self.events.push(Event::Notify(Name::PartEnd));
                self.begin_part();
                self.pos = after + 2;
                return Ok(());
            }
            let found = if is_boundary_follow(self.data, after) {
                Some(i0)
            } else {
                find_boundary(&self.finder, self.data, after, blen, &mut self.watch)?
            };
            if let Some(pos) = found {
                self.index = blen;
                self.pos = pos + blen;
                return Ok(());
            }
        }
        self.index = partial_tail(self.data, self.boundary, self.pos);
        self.pos = self.data.len();
        Ok(())
    }

    fn part_data_at_boundary(&mut self, ch: u8, blen: usize) -> Found<()> {
        self.index += 1;
        match ch {
            b'\r' => self.flags |= FLAG_PART_BOUNDARY,
            b'-' => self.flags |= FLAG_LAST_BOUNDARY,
            b' ' | b'\t' => {
                let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
                let blen_i64 = i64::try_from(blen).map_err(|_| Stop::NotMine)?;
                let end_i = pos_i64.checked_sub(blen_i64).ok_or(Stop::NotMine)?;
                self.data_callback(Name::PartData, end_i, false)?;
                self.pop_mark(Name::PartData);
                self.flags |= FLAG_PART_BOUNDARY;
                self.index = 0;
                self.state = MultipartState::BoundaryPadding;
            }
            _ => self.index = 0,
        }
        Ok(())
    }

    fn part_data_after_boundary(&mut self, ch: u8) -> Found<bool> {
        let pos_i64 = i64::try_from(self.pos).map_err(|_| Stop::NotMine)?;
        let idx_i64 = i64::try_from(self.index).map_err(|_| Stop::NotMine)?;
        let end_i = pos_i64.checked_sub(idx_i64).ok_or(Stop::NotMine)?;
        if (self.flags & FLAG_PART_BOUNDARY) != 0 {
            if ch == b'\n' {
                self.flags &= !FLAG_PART_BOUNDARY;
                self.data_callback(Name::PartData, end_i, false)?;
                self.events.push(Event::Notify(Name::PartEnd));
                self.begin_part();
                self.pos += 1;
                return Ok(true);
            }
            self.index = 0;
            self.flags &= !FLAG_PART_BOUNDARY;
        } else if (self.flags & FLAG_LAST_BOUNDARY) != 0 {
            if ch == b'-' {
                self.data_callback(Name::PartData, end_i, false)?;
                self.events.push(Event::Notify(Name::PartEnd));
                self.events.push(Event::Notify(Name::End));
                self.state = MultipartState::End;
            } else {
                self.index = 0;
                self.flags &= !FLAG_LAST_BOUNDARY;
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use crate::event::{Event, LookbackKind, Marks, MultipartState, Name, Trailer};
    use crate::machine::{MultipartInput, run_multipart};

    fn collect_chunks(boundary: &[u8], chunks: &[&[u8]]) -> Vec<(Name, Vec<u8>)> {
        let mut input = MultipartInput {
            state: MultipartState::Start,
            index: 0,
            flags: 0,
            header_count: 0,
            header_size: 0,
            max_header_count: 8,
            max_header_size: 4224,
            marks: Marks::default(),
        };
        let mut out = Vec::new();
        for &chunk in chunks {
            let Some(res) = run_multipart(chunk, boundary, input).ok() else {
                return Vec::new();
            };
            res.events
                .into_iter()
                .for_each(|ev| apply_event(boundary, chunk, ev, &mut input.marks, &mut out));
            (input.state, input.index, input.flags) = (res.state, res.index, res.flags);
            (input.header_count, input.header_size) = (res.header_count, res.header_size);
        }
        assert_eq!(input.state, MultipartState::End);
        out
    }

    fn apply_event(
        boundary: &[u8],
        chunk: &[u8],
        ev: Event,
        marks: &mut Marks,
        out: &mut Vec<(Name, Vec<u8>)>,
    ) {
        match ev {
            Event::Notify(name) => out.push((name, Vec::new())),
            Event::Slice { name, start, end } if start < end => {
                push_merged(out, name, chunk.get(start..end).unwrap_or_default());
            }
            Event::Lookback { name, kind, len } if len > 0 => {
                let suffix: &[u8] = match kind {
                    LookbackKind::Boundary => b"",
                    LookbackKind::PartBoundary => b"\r\n",
                    LookbackKind::LastBoundary => b"--\r\n",
                };
                let buf = [boundary, suffix].concat();
                push_merged(out, name, buf.get(..len).unwrap_or_default());
            }
            Event::Partial {
                trailer,
                start,
                end,
            } if start < end => {
                let suffix: &[u8] = match trailer {
                    Trailer::None => b"",
                    Trailer::Cr => b"\r",
                    Trailer::Hyphen => b"-",
                };
                let buf = [boundary, suffix].concat();
                push_merged(out, Name::PartData, buf.get(start..end).unwrap_or_default());
            }
            Event::SetMark(name, v) => marks.set(name, v),
            Event::PopMark(name) => _ = marks.pop(name),
            _ => {}
        }
    }

    fn push_merged(out: &mut Vec<(Name, Vec<u8>)>, name: Name, bytes: &[u8]) {
        if let Some((last_name, last_bytes)) = out.last_mut()
            && *last_name == name
            && !last_bytes.is_empty()
        {
            last_bytes.extend_from_slice(bytes);
            return;
        }
        out.push((name, bytes.to_vec()));
    }

    #[test]
    fn split_at_every_byte_matches_uncut() {
        let cases: &[(&[u8], &[u8])] = &[
            (
                b"\r\n--b",
                b"info\r\n--b \tX\r\n--b \t\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\nx\r\n--bX\r\n--b\rX\r\n--b-X\r\n--b\r\r\n--b \t \r\nContent-Disposition: form-data; name=\"c\"\r\n\r\n--bfoo\r\n--b--\r\nepilogue",
            ),
            (
                b"\r\n--XX",
                b"--XX\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n--XX\r\nContent-Disposition: form-data; name=\"b\"\r\n\r\n--XX\rfoo\r\n--XX--\r\n",
            ),
        ];
        for &(boundary, body) in cases {
            let expected = collect_chunks(boundary, &[body]);
            assert!(!expected.is_empty());
            for cut in 1..body.len() {
                if let Some((a, b)) = body.split_at_checked(cut) {
                    assert_eq!(collect_chunks(boundary, &[a, b]), expected);
                }
            }
            let singles: Vec<&[u8]> = body.chunks(1).collect();
            assert_eq!(collect_chunks(boundary, &singles), expected);
        }
    }
}
