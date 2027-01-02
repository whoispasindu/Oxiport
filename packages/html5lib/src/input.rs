//! Input stream normalization, chunking, and position tracking.

const UNQUOTED_STOP_MASK: u128 = (1 << 0)
    | (1 << b'\t')
    | (1 << b'\n')
    | (1 << 0x0C)
    | (1 << b'\r')
    | (1 << b' ')
    | (1 << b'"')
    | (1 << b'&')
    | (1 << b'\'')
    | (1 << b'<')
    | (1 << b'=')
    | (1 << b'>')
    | (1 << b'`');

#[derive(Debug, Clone, Copy)]
struct Chunk {
    start: usize,
    end: usize,
    invalid: usize,
}

/// Normalized text of all input chunks and each chunk's boundary metadata.
#[derive(Debug)]
pub struct Input {
    text: String,
    chunks: Vec<Chunk>,
}

impl Input {
    /// Builds an input from the chunks returned by `dataStream.read(10240)` before EOF.
    pub fn new(chunks: &[&str]) -> Self {
        let total: usize = chunks.iter().map(|chunk| chunk.len()).sum();
        let mut text = String::with_capacity(total);
        let mut metas = Vec::with_capacity(chunks.len().saturating_add(1));
        let mut held_cr = false;
        for &raw in chunks {
            if !held_cr && raw.is_empty() {
                break;
            }
            held_cr = append_chunk(&mut text, &mut metas, raw, held_cr);
        }
        if held_cr {
            let start = text.len();
            text.push('\n');
            metas.push(Chunk {
                start,
                end: text.len(),
                invalid: 0,
            });
        }
        Self {
            text,
            chunks: metas,
        }
    }

    /// Returns the full normalized text.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Reads an [`Input`] chunk by chunk, tracking invalid-codepoint errors and positions.
#[derive(Debug)]
pub struct Cursor<'a> {
    input: &'a Input,
    pos: usize,
    chunk_start: usize,
    chunk_end: usize,
    next_chunk: usize,
    pending_errors: usize,
    synced_pos: usize,
    synced_lines: usize,
    synced_cols: usize,
    anchor_pos: usize,
    anchor_cols: usize,
}

impl<'a> Cursor<'a> {
    /// Starts a cursor at the beginning of `input`.
    pub fn new(input: &'a Input) -> Self {
        Self {
            input,
            pos: 0,
            chunk_start: 0,
            chunk_end: 0,
            next_chunk: 0,
            pending_errors: 0,
            synced_pos: 0,
            synced_lines: 0,
            synced_cols: 0,
            anchor_pos: 0,
            anchor_cols: 0,
        }
    }

    pub(crate) fn text(&self) -> &'a str {
        self.input.text()
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) fn slice_from(&self, start: usize) -> &'a str {
        self.input.text.get(start..self.pos).unwrap_or("")
    }

    pub(crate) fn take_errors(&mut self) -> usize {
        std::mem::take(&mut self.pending_errors)
    }

    pub(crate) fn char(&mut self) -> Option<char> {
        if self.pos >= self.chunk_end && !self.read_chunk() {
            return None;
        }
        let ch = self.input.text.get(self.pos..)?.chars().next()?;
        self.pos = self.pos.saturating_add(ch.len_utf8());
        Some(ch)
    }

    pub(crate) fn unget(&mut self, ch: Option<char>) {
        let Some(c) = ch else {
            return;
        };
        let width = c.len_utf8();
        if self.pos == self.chunk_start {
            self.sync_to(self.chunk_start);
            let new_start = self.chunk_start.saturating_sub(width);
            self.chunk_start = new_start;
            self.pos = new_start;
            self.synced_pos = new_start;
            self.anchor_pos = new_start;
            self.anchor_cols = self.synced_cols;
        } else {
            self.pos = self.pos.saturating_sub(width);
        }
    }

    pub(crate) fn position(&mut self) -> (usize, usize) {
        self.sync_to(self.pos);
        (self.synced_lines.saturating_add(1), self.synced_cols)
    }

    pub(crate) fn chars_until_1(&mut self, a: u8) -> &'a str {
        self.chars_until(|s| memchr::memchr(a, s.as_bytes()).unwrap_or(s.len()))
    }

    pub(crate) fn chars_until_2(&mut self, a: u8, b: u8) -> &'a str {
        self.chars_until(|s| memchr::memchr2(a, b, s.as_bytes()).unwrap_or(s.len()))
    }

    pub(crate) fn chars_until_3(&mut self, a: u8, b: u8, c: u8) -> &'a str {
        self.chars_until(|s| memchr::memchr3(a, b, c, s.as_bytes()).unwrap_or(s.len()))
    }

    pub(crate) fn chars_until_not_space(&mut self) -> &'a str {
        self.chars_until(|s| {
            s.bytes()
                .position(|b| !matches!(b, b'\t' | b'\n' | 0x0C | b' ' | b'\r'))
                .unwrap_or(s.len())
        })
    }

    pub(crate) fn chars_until_not_ascii_alpha(&mut self) -> &'a str {
        self.chars_until(|s| {
            s.bytes()
                .position(|b| !b.is_ascii_alphabetic())
                .unwrap_or(s.len())
        })
    }

    pub(crate) fn chars_until_unquoted_stop(&mut self) -> &'a str {
        self.chars_until(|s| {
            s.bytes()
                .position(|b| b < 128 && ((UNQUOTED_STOP_MASK >> b) & 1) != 0)
                .unwrap_or(s.len())
        })
    }

    fn chars_until<F: FnMut(&str) -> usize>(&mut self, mut scan: F) -> &'a str {
        let start = self.pos;
        loop {
            let slice = self.input.text.get(self.pos..self.chunk_end).unwrap_or("");
            if !slice.is_empty() {
                self.pos = self.pos.saturating_add(scan(slice));
                if self.pos < self.chunk_end {
                    break;
                }
            }
            if !self.read_chunk() {
                break;
            }
        }
        self.input.text.get(start..self.pos).unwrap_or("")
    }

    fn read_chunk(&mut self) -> bool {
        if let Some(chunk) = self.input.chunks.get(self.next_chunk) {
            self.chunk_start = chunk.start;
            self.chunk_end = chunk.end;
            self.pending_errors = self.pending_errors.saturating_add(chunk.invalid);
            self.next_chunk = self.next_chunk.saturating_add(1);
            true
        } else {
            self.chunk_start = self.chunk_end;
            false
        }
    }

    fn sync_to(&mut self, target: usize) {
        if target >= self.synced_pos {
            let slice = self.input.text.get(self.synced_pos..target).unwrap_or("");
            advance_lines_and_cols(slice, &mut self.synced_lines, &mut self.synced_cols);
        } else {
            let back = self.input.text.get(target..self.synced_pos).unwrap_or("");
            let back_lines = memchr::memchr_iter(b'\n', back.as_bytes()).count();
            if back_lines == 0 {
                self.synced_cols = self.synced_cols.saturating_sub(char_count(back));
            } else {
                self.synced_lines = self.synced_lines.saturating_sub(back_lines);
                let prefix = self.input.text.get(self.anchor_pos..target).unwrap_or("");
                self.synced_cols = match memchr::memrchr(b'\n', prefix.as_bytes()) {
                    Some(nl) => char_count(prefix.get(nl.saturating_add(1)..).unwrap_or("")),
                    None => self.anchor_cols.saturating_add(char_count(prefix)),
                };
            }
        }
        self.synced_pos = target;
    }
}

pub(crate) fn is_invalid_codepoint(code: u32) -> bool {
    matches!(code, 0x0001..=0x0008 | 0x000B | 0x000E..=0x001F | 0x007F..=0x009F | 0xFDD0..=0xFDEF)
        || (code & 0xFFFE) == 0xFFFE
}

fn append_chunk(text: &mut String, metas: &mut Vec<Chunk>, raw: &str, held_cr: bool) -> bool {
    let start = text.len();
    let hold_next = (held_cr && !raw.is_empty() && raw.ends_with('\r'))
        || (!held_cr && raw.len() > 1 && raw.ends_with('\r'));
    let body = if hold_next {
        raw.strip_suffix('\r').unwrap_or(raw)
    } else {
        raw
    };
    let invalid = if body.is_ascii() {
        body.bytes()
            .filter(|&b| matches!(b, 0x01..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F))
            .count()
    } else {
        body.chars()
            .filter(|&c| is_invalid_codepoint(c as u32))
            .count()
    };
    if held_cr {
        text.push('\n');
        push_normalized(text, body.strip_prefix('\n').unwrap_or(body));
    } else {
        push_normalized(text, body);
    }
    metas.push(Chunk {
        start,
        end: text.len(),
        invalid,
    });
    hold_next
}

fn push_normalized(out: &mut String, mut rest: &str) {
    while let Some(pos) = memchr::memchr(b'\r', rest.as_bytes()) {
        if let Some(head) = rest.get(..pos) {
            out.push_str(head);
        }
        out.push('\n');
        let skip = if rest.as_bytes().get(pos.saturating_add(1)) == Some(&b'\n') {
            2
        } else {
            1
        };
        rest = rest.get(pos.saturating_add(skip)..).unwrap_or("");
    }
    out.push_str(rest);
}

fn char_count(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.chars().count()
    }
}

fn advance_lines_and_cols(slice: &str, lines: &mut usize, cols: &mut usize) {
    let mut last_after = None;
    for pos in memchr::memchr_iter(b'\n', slice.as_bytes()) {
        *lines = lines.saturating_add(1);
        last_after = Some(pos.saturating_add(1));
    }
    match last_after {
        Some(start) => *cols = char_count(slice.get(start..).unwrap_or("")),
        None => *cols = cols.saturating_add(char_count(slice)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Cursor, Input};

    #[test]
    fn normalizes_cr_and_chunk_boundaries() {
        let input = Input::new(&["a\r", "\nb\r", "c\r"]);
        assert_eq!(input.text(), "a\nb\nc\n");
        let single_cr = Input::new(&["\r", "\n"]);
        assert_eq!(single_cr.text(), "\n\n");
    }

    #[test]
    fn reports_chunk_errors_lazily_and_tracks_unget_at_zero() {
        let input = Input::new(&["ab", "\x01cd"]);
        let mut cursor = Cursor::new(&input);
        assert_eq!(cursor.char(), Some('a'));
        assert_eq!(cursor.take_errors(), 0);
        assert_eq!(cursor.char(), Some('b'));
        assert_eq!(cursor.position(), (1, 2));
        assert_eq!(cursor.char(), Some('\x01'));
        assert_eq!(cursor.take_errors(), 1);
        cursor.unget(Some('\x01'));
        cursor.unget(Some('b'));
        assert_eq!(cursor.position(), (1, 2));
        assert_eq!(cursor.char(), Some('b'));
        assert_eq!(cursor.position(), (1, 3));
        assert_eq!(cursor.chars_until_1(b'd'), "\x01c");
        assert_eq!(cursor.position(), (1, 5));
    }
}
