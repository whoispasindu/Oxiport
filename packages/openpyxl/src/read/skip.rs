//! Incremental raw XML element, comment, CDATA, and PI boundary finder.

use super::xml::is_xml_ws;

/// Maximum allowed element nesting depth inside a skipped fragment.
const MAX_DEPTH: usize = 1024;
/// Maximum byte length of a single tag name or closing tag before treating it as broken.
const MAX_TAG_LEN: usize = 4096;

/// Result of advancing an [`ElemFinder`] over buffered bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindRes {
    Found(usize),
    NeedMore,
    Broken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkipState {
    Text,
    StartTag,
    AttrDouble,
    AttrSingle,
    Comment,
    Cdata,
    Pi,
}

/// Linear-time incremental scanner for finding the end of an XML construct.
#[derive(Debug)]
pub struct ElemFinder {
    pos: usize,
    state: SkipState,
    stack: Vec<Vec<u8>>,
    /// Whether this construct was already declined and must be emitted raw.
    pub declined: bool,
}

impl ElemFinder {
    /// Starts scanning a full XML element beginning at byte 0 (`<...`).
    pub fn new_element(declined: bool) -> Self {
        Self {
            pos: 0,
            state: SkipState::Text,
            stack: Vec::new(),
            declined,
        }
    }

    /// Starts scanning a comment after its opening `<!--`.
    pub fn new_comment() -> Self {
        Self::with_state(4, SkipState::Comment)
    }

    /// Starts scanning a processing instruction after its opening `<?`.
    pub fn new_pi() -> Self {
        Self::with_state(2, SkipState::Pi)
    }

    /// Starts scanning a CDATA section after its opening `<![CDATA[`.
    pub fn new_cdata() -> Self {
        Self::with_state(9, SkipState::Cdata)
    }

    fn with_state(pos: usize, state: SkipState) -> Self {
        Self {
            pos,
            state,
            stack: Vec::new(),
            declined: true,
        }
    }

    /// Advances over `bytes` from the saved cursor until the end is found or more data is needed.
    pub fn advance(&mut self, bytes: &[u8]) -> FindRes {
        loop {
            let res = match self.state {
                SkipState::Text => self.step_text(bytes),
                SkipState::StartTag => self.step_start_tag(bytes),
                SkipState::AttrDouble => self.step_attr(bytes, b'"'),
                SkipState::AttrSingle => self.step_attr(bytes, b'\''),
                SkipState::Comment => self.step_comment(bytes),
                SkipState::Cdata => self.step_cdata(bytes),
                SkipState::Pi => self.step_pi(bytes),
            };
            if let Some(done) = res {
                return done;
            }
        }
    }

    fn finish_section(&mut self, advance_by: usize) -> Option<FindRes> {
        self.pos += advance_by;
        if self.stack.is_empty() {
            return Some(FindRes::Found(self.pos));
        }
        self.state = SkipState::Text;
        None
    }

    fn step_text(&mut self, bytes: &[u8]) -> Option<FindRes> {
        let rest = bytes.get(self.pos..).unwrap_or(&[]);
        let Some(rel) = rest.iter().position(|&b| b == b'<') else {
            self.pos = bytes.len();
            return Some(FindRes::NeedMore);
        };
        let i = self.pos + rel;
        self.pos = i;
        let Some(&next) = bytes.get(i + 1) else {
            return Some(FindRes::NeedMore);
        };
        match next {
            b'!' => self.step_bang(bytes, i),
            b'?' => {
                self.pos = i + 2;
                self.state = SkipState::Pi;
                None
            }
            b'/' => self.step_end_tag(bytes, i),
            _ => self.step_open_name(bytes, i),
        }
    }

    fn step_bang(&mut self, bytes: &[u8], i: usize) -> Option<FindRes> {
        let rest = bytes.get(i..).unwrap_or(&[]);
        if rest.starts_with(b"<!--") {
            self.pos = i + 4;
            self.state = SkipState::Comment;
            return None;
        }
        if b"<!--".starts_with(rest) {
            return Some(FindRes::NeedMore);
        }
        if rest.starts_with(b"<![CDATA[") {
            self.pos = i + 9;
            self.state = SkipState::Cdata;
            return None;
        }
        if b"<![CDATA[".starts_with(rest) {
            return Some(FindRes::NeedMore);
        }
        Some(FindRes::Broken)
    }

    fn step_open_name(&mut self, bytes: &[u8], i: usize) -> Option<FindRes> {
        let start = i + 1;
        let mut p = start;
        loop {
            let Some(&b) = bytes.get(p) else {
                return Some(if p - start >= MAX_TAG_LEN {
                    FindRes::Broken
                } else {
                    FindRes::NeedMore
                });
            };
            if is_xml_ws(b) || b == b'/' || b == b'>' {
                break;
            }
            if matches!(b, b'<' | b'"' | b'\'' | b'=') || p - start >= MAX_TAG_LEN {
                return Some(FindRes::Broken);
            }
            p += 1;
        }
        if p == start || self.stack.len() >= MAX_DEPTH {
            return Some(FindRes::Broken);
        }
        let Some(name) = bytes.get(start..p) else {
            return Some(FindRes::Broken);
        };
        self.stack.push(name.to_vec());
        self.pos = p;
        self.state = SkipState::StartTag;
        None
    }

    fn step_end_tag(&mut self, bytes: &[u8], i: usize) -> Option<FindRes> {
        let start = i + 2;
        let tail = bytes.get(start..).unwrap_or(&[]);
        let Some(rel_gt) = tail.iter().position(|&b| b == b'>') else {
            return Some(if tail.len() >= MAX_TAG_LEN {
                FindRes::Broken
            } else {
                FindRes::NeedMore
            });
        };
        let raw = tail.get(..rel_gt).unwrap_or(&[]);
        let mut end = raw.len();
        while end > 0 && raw.get(end - 1).is_some_and(|&b| is_xml_ws(b)) {
            end -= 1;
        }
        let trimmed = raw.get(..end).unwrap_or(&[]);
        if self.stack.pop().as_deref() != Some(trimmed) {
            return Some(FindRes::Broken);
        }
        self.pos = start + rel_gt + 1;
        self.stack.is_empty().then_some(FindRes::Found(self.pos))
    }

    fn step_start_tag(&mut self, bytes: &[u8]) -> Option<FindRes> {
        while let Some(&b) = bytes.get(self.pos) {
            match b {
                b'"' => {
                    self.pos += 1;
                    self.state = SkipState::AttrDouble;
                    return None;
                }
                b'\'' => {
                    self.pos += 1;
                    self.state = SkipState::AttrSingle;
                    return None;
                }
                b'<' => return Some(FindRes::Broken),
                b'>' => {
                    self.pos += 1;
                    self.state = SkipState::Text;
                    return None;
                }
                b'/' => match bytes.get(self.pos + 1) {
                    None => return Some(FindRes::NeedMore),
                    Some(b'>') => {
                        self.stack.pop();
                        return self.finish_section(2);
                    }
                    Some(_) => return Some(FindRes::Broken),
                },
                _ => self.pos += 1,
            }
        }
        Some(FindRes::NeedMore)
    }

    fn step_attr(&mut self, bytes: &[u8], quote: u8) -> Option<FindRes> {
        while let Some(&b) = bytes.get(self.pos) {
            if b == quote {
                self.pos += 1;
                self.state = SkipState::StartTag;
                return None;
            }
            if b == b'<' {
                return Some(FindRes::Broken);
            }
            self.pos += 1;
        }
        Some(FindRes::NeedMore)
    }

    fn step_comment(&mut self, bytes: &[u8]) -> Option<FindRes> {
        while let Some(&b) = bytes.get(self.pos) {
            if b == b'-' {
                match bytes.get(self.pos + 1) {
                    None => return Some(FindRes::NeedMore),
                    Some(b'-') => match bytes.get(self.pos + 2) {
                        None => return Some(FindRes::NeedMore),
                        Some(b'>') => return self.finish_section(3),
                        Some(_) => return Some(FindRes::Broken),
                    },
                    Some(_) => {}
                }
            }
            self.pos += 1;
        }
        Some(FindRes::NeedMore)
    }

    fn step_cdata(&mut self, bytes: &[u8]) -> Option<FindRes> {
        while let Some(&b) = bytes.get(self.pos) {
            if b == b']' {
                match bytes.get(self.pos + 1) {
                    None => return Some(FindRes::NeedMore),
                    Some(b']') => match bytes.get(self.pos + 2) {
                        None => return Some(FindRes::NeedMore),
                        Some(b'>') => return self.finish_section(3),
                        Some(_) => {}
                    },
                    Some(_) => {}
                }
            }
            self.pos += 1;
        }
        Some(FindRes::NeedMore)
    }

    fn step_pi(&mut self, bytes: &[u8]) -> Option<FindRes> {
        while let Some(&b) = bytes.get(self.pos) {
            if b == b'?' {
                match bytes.get(self.pos + 1) {
                    None => return Some(FindRes::NeedMore),
                    Some(b'>') => return self.finish_section(2),
                    Some(_) => {}
                }
            }
            self.pos += 1;
        }
        Some(FindRes::NeedMore)
    }
}
