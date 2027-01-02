//! Stage body reads, including partial chunk delimiters and trailers.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::connection::Connection;
use crate::objects::{attr, boolean, bytes, number, require};
use crate::state::Event;
use crate::stop::{Found, Stop};
use crate::{events, grammar, receive};

/// Bytes searched for a chunk header; a longer one runs in the original code.
const CHUNK_HEAD: usize = 512;

#[derive(Debug)]
struct Chunk {
    remaining: usize,
    discard: Vec<u8>,
    trailer: bool,
}

#[derive(Debug, Default)]
struct Read {
    offset: usize,
    size: usize,
    start: bool,
    end: bool,
    finish: bool,
    line: usize,
}

impl Chunk {
    fn load(reader: &Bound<'_, PyAny>) -> Found<Self> {
        Ok(Self {
            remaining: number(&attr!(reader, "_bytes_in_chunk"))?,
            discard: bytes(&attr!(reader, "_bytes_to_discard"))?
                .as_bytes()
                .to_vec(),
            trailer: boolean(&attr!(reader, "_reading_trailer"))?,
        })
    }

    fn apply(&self, reader: &Bound<'_, PyAny>) -> Found<()> {
        let py = reader.py();
        reader.setattr(pyo3::intern!(py, "_bytes_in_chunk"), self.remaining)?;
        reader.setattr(
            pyo3::intern!(py, "_bytes_to_discard"),
            PyBytes::new(py, &self.discard),
        )?;
        reader.setattr(pyo3::intern!(py, "_reading_trailer"), self.trailer)?;
        Ok(())
    }

    fn parse(&mut self, input: &[u8], total: usize, line: usize) -> Option<Read> {
        let mut read = Read::default();
        let skip = input.len().min(self.discard.len());
        let (suffix, rest) = input.split_at_checked(skip)?;
        self.discard = self.discard.strip_prefix(suffix)?.to_vec();
        read.offset = skip;
        if !self.discard.is_empty() {
            return Some(read);
        }
        let mut tail = rest;
        if self.remaining == 0 && !self.trailer {
            let search = if skip == 0 { line.saturating_sub(1) } else { 0 };
            let found = rest
                .windows(2)
                .enumerate()
                .skip(search)
                .find(|(_, w)| *w == b"\r\n");
            let Some((i, _)) = found else {
                if input.len() < total {
                    return None;
                }
                read.line = rest.len();
                return Some(read);
            };
            let (header, after) = rest.split_at_checked(i.checked_add(2)?)?;
            self.remaining = grammar::chunk(header)?;
            self.trailer = self.remaining == 0;
            read.offset = skip.checked_add(header.len())?;
            read.start = true;
            tail = after;
        }
        if self.trailer {
            if tail.starts_with(b"\r\n") {
                read.offset = read.offset.checked_add(2)?;
                read.finish = true;
            } else if !(tail.is_empty() || tail == b"\r") || input.len() < total {
                return None;
            }
        } else {
            read.size = self.remaining.min(total.checked_sub(read.offset)?);
            self.remaining = self.remaining.checked_sub(read.size)?;
            if self.remaining == 0 {
                read.end = true;
                self.discard = b"\r\n".to_vec();
            }
        }
        Some(read)
    }
}

pub fn read<'py>(c: &Connection<'_, 'py>) -> Found<Bound<'py, PyAny>> {
    let class = c.reader.get_type();
    let total = c.data.len();
    let mut chunk = None;
    let mut remaining = None;
    let mut read = Read::default();
    if class.is(&c.n.chunked_reader) {
        let mut parser = Chunk::load(&c.reader)?;
        let prefix = (parser.remaining == 0 && total != 0)
            .then(|| receive::prefix(c, CHUNK_HEAD))
            .transpose()?;
        let input = prefix.as_ref().map_or(b"".as_slice(), |v| v.as_bytes());
        read = parser.parse(input, total, c.line).ok_or(Stop::NotMine)?;
        chunk = Some(parser);
    } else if class.is(&c.n.content_length_reader) {
        let left = number(&attr!(c.reader, "_remaining"))?;
        read.finish = left == 0;
        read.size = left.min(total);
        if read.size != 0 {
            remaining = left.checked_sub(read.size);
        }
    } else {
        read.size = total.min(999_999_999);
    }
    let result = event(c, &read)?;
    if let Some(parser) = chunk {
        parser.apply(&c.reader)?;
    }
    if let Some(count) = remaining {
        c.reader
            .setattr(pyo3::intern!(c.obj.py(), "_remaining"), count)?;
    }
    Ok(result)
}

fn event<'py>(c: &Connection<'_, 'py>, read: &Read) -> Found<Bound<'py, PyAny>> {
    let py = c.obj.py();
    let used = read.offset.checked_add(read.size).ok_or(Stop::NotMine)?;
    let (kind, event) = if read.finish {
        (Event::End, events::end(py, c.n)?)
    } else if read.size != 0 {
        let data = c.data.get_item(c.slice(read.offset, used)?)?;
        (Event::Data, events::data(c.n, &data, read.start, read.end)?)
    } else {
        require(c.data.len().saturating_sub(used) <= c.limit)?;
        if c.reader.get_type().is(&c.n.chunked_reader) {
            c.consume(used, read.line, if used == 0 { c.multi } else { 0 })?;
        }
        return Ok(c.n.need_data.bind(py).clone());
    };
    let changes = c.plan(c.ours.peer(), kind, None)?;
    if used != 0 {
        c.consume(used, 0, 0)?;
    }
    c.apply(changes)?;
    Ok(event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_chunk() -> Result<(), &'static str> {
        let mut chunk = Chunk {
            remaining: 0,
            discard: vec![],
            trailer: false,
        };
        let part = chunk.parse(b"3\r", 2, 0).ok_or("declined")?;
        assert_eq!(part.line, 2);
        let first = chunk.parse(b"3\r\nab", 5, 2).ok_or("declined")?;
        assert!(first.start && !first.end);
        let last = chunk.parse(b"c", 1, 0).ok_or("declined")?;
        assert!(!last.start && last.end);
        assert_eq!(chunk.parse(b"\r", 1, 0).ok_or("declined")?.offset, 1);
        assert!(chunk.parse(b"\n0\r\n\r\n", 6, 0).ok_or("declined")?.finish);
        Ok(())
    }
}
