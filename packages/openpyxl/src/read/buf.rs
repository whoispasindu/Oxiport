//! Streaming byte buffer with lazy compaction on feed and container end-tag matching.

/// Byte buffer that advances an offset on reads and compacts only when new data arrives.
#[derive(Debug, Default)]
pub struct StreamBuf {
    data: Vec<u8>,
    offset: usize,
    eof: bool,
}

impl StreamBuf {
    /// Creates an empty streaming buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a chunk, or marks end-of-file when `chunk` is empty.
    pub fn feed(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            self.eof = true;
            return;
        }
        if self.offset >= self.data.len() {
            self.data.clear();
            self.offset = 0;
        } else if self.offset > 0 {
            self.data.drain(..self.offset);
            self.offset = 0;
        }
        self.data.extend_from_slice(chunk);
    }

    /// Returns the unconsumed bytes.
    pub fn rest(&self) -> &[u8] {
        self.data.get(self.offset..).unwrap_or(&[])
    }

    /// Marks `count` leading bytes as consumed.
    pub fn consume(&mut self, count: usize) {
        self.offset = self.offset.saturating_add(count).min(self.data.len());
    }

    /// Returns whether end-of-file has been signaled.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Returns whether no unconsumed bytes remain.
    pub fn is_empty(&self) -> bool {
        self.offset >= self.data.len()
    }

    /// Drops all buffered bytes without changing the end-of-file flag.
    pub fn clear(&mut self) {
        self.data.clear();
        self.offset = 0;
    }
}

/// Counts leading XML whitespace bytes (` `, `\t`, `\n`, `\r`).
pub fn skip_xml_ws_prefix(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|&&b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
        .count()
}

/// Outcome of testing whether `bytes` starts with `</{prefix}{local}>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseMatch {
    Matched,
    NeedMore,
    Mismatch,
}

/// Checks whether `bytes` (starting with `</`) is the closing tag for `prefix` + `local`.
pub fn match_container_close(bytes: &[u8], prefix: &str, local: &[u8]) -> CloseMatch {
    let mut pos = 2;
    if !prefix.is_empty() {
        match match_seq(bytes, pos, prefix.as_bytes()) {
            CloseMatch::Matched => pos += prefix.len(),
            other => return other,
        }
        match match_seq(bytes, pos, b":") {
            CloseMatch::Matched => pos += 1,
            other => return other,
        }
    }
    match match_seq(bytes, pos, local) {
        CloseMatch::Matched => pos += local.len(),
        other => return other,
    }
    while let Some(&b) = bytes.get(pos) {
        if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
            pos += 1;
        } else {
            return if b == b'>' {
                CloseMatch::Matched
            } else {
                CloseMatch::Mismatch
            };
        }
    }
    CloseMatch::NeedMore
}

fn match_seq(bytes: &[u8], pos: usize, want: &[u8]) -> CloseMatch {
    for (i, &w) in want.iter().enumerate() {
        let Some(&b) = bytes.get(pos + i) else {
            return CloseMatch::NeedMore;
        };
        if b != w {
            return CloseMatch::Mismatch;
        }
    }
    CloseMatch::Matched
}

/// Classifies whether `bytes` starting at `<` is an opening tag `{prefix}{local}` followed by a delimiter.
pub fn match_item_start(bytes: &[u8], prefix: &str, local: &[u8]) -> CloseMatch {
    let mut pos = 1;
    if !prefix.is_empty() {
        match match_seq(bytes, pos, prefix.as_bytes()) {
            CloseMatch::Matched => pos += prefix.len(),
            other => return other,
        }
        match match_seq(bytes, pos, b":") {
            CloseMatch::Matched => pos += 1,
            other => return other,
        }
    }
    match match_seq(bytes, pos, local) {
        CloseMatch::Matched => pos += local.len(),
        other => return other,
    }
    match bytes.get(pos) {
        None => CloseMatch::NeedMore,
        Some(b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>') => CloseMatch::Matched,
        Some(_) => CloseMatch::Mismatch,
    }
}
