//! Streaming state machine for the XML prefix before `<sheetData>` or `<sst>`.

use std::collections::HashMap;

use super::prolog::{
    RootParse, find_bytes, find_start_tag_end, has_local_name, has_unsupported_bom,
    is_xml_decl_start, matches_prefixed, parse_root_start, scan_tag_name_loose, skip_ws,
    start_tag_has_xmlns, validate_xml_decl,
};
use super::skip::{ElemFinder, FindRes};
use super::xml::is_xml_ws;

/// How many bytes may wait for the end of a tag, comment or text that is searched from its start.
pub const MAX_PENDING: usize = 1 << 20;

/// Outcome of scanning the XML prefix before rows or shared strings.
#[derive(Debug)]
pub enum PrefixRes {
    NeedMore,
    NotForRust,
    Passthrough,
    Ready {
        end: usize,
        main_prefix: String,
        namespaces: HashMap<String, String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Bom,
    XmlDecl,
    Prolog,
    RootTag,
    FindChild,
}

/// Incremental scanner for everything up to `<sheetData ...>` or `<sst ...>`.
#[derive(Debug)]
pub struct PrefixScanner {
    root_local: &'static [u8],
    target_child: Option<&'static [u8]>,
    phase: Phase,
    pos: usize,
    main_prefix: String,
    namespaces: HashMap<String, String>,
    child_start: usize,
    child_finder: Option<ElemFinder>,
}

impl PrefixScanner {
    /// Creates a scanner for `root_local` and optional direct child `target_child`.
    pub fn new(root_local: &'static [u8], target_child: Option<&'static [u8]>) -> Self {
        Self {
            root_local,
            target_child,
            phase: Phase::Bom,
            pos: 0,
            main_prefix: String::new(),
            namespaces: HashMap::new(),
            child_start: 0,
            child_finder: None,
        }
    }

    /// Advances the prefix scan on the currently buffered bytes.
    pub fn advance(&mut self, bytes: &[u8], eof: bool) -> PrefixRes {
        loop {
            let res = match self.phase {
                Phase::Bom => self.step_bom(bytes, eof),
                Phase::XmlDecl => self.step_xml_decl(bytes, eof),
                Phase::Prolog => self.step_prolog(bytes, eof),
                Phase::RootTag => self.step_root_tag(bytes, eof),
                Phase::FindChild => self.step_find_child(bytes, eof),
            };
            if let Some(done) = res {
                return self.limited(done, bytes);
            }
        }
    }

    /// Gives up if one tag or comment is so long that looking at it again and again takes too much time.
    fn limited(&self, res: PrefixRes, bytes: &[u8]) -> PrefixRes {
        let is_long =
            self.child_finder.is_none() && bytes.len().saturating_sub(self.pos) > MAX_PENDING;
        match res {
            PrefixRes::NeedMore if is_long => PrefixRes::NotForRust,
            other => other,
        }
    }

    fn step_bom(&mut self, bytes: &[u8], eof: bool) -> Option<PrefixRes> {
        if bytes.len() < 4 && !eof {
            return Some(PrefixRes::NeedMore);
        }
        if bytes.is_empty() || has_unsupported_bom(bytes) {
            return Some(PrefixRes::NotForRust);
        }
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            self.pos = 3;
        }
        self.phase = Phase::XmlDecl;
        None
    }

    fn step_xml_decl(&mut self, bytes: &[u8], eof: bool) -> Option<PrefixRes> {
        let rest = bytes.get(self.pos..).unwrap_or(&[]);
        if rest.len() < 6 && !eof {
            return Some(PrefixRes::NeedMore);
        }
        if is_xml_decl_start(rest) {
            if !rest.starts_with(b"<?xml") || !rest.get(5).is_some_and(|&b| is_xml_ws(b)) {
                return Some(PrefixRes::NotForRust);
            }
            let Some(rel_end) = find_bytes(rest.get(5..).unwrap_or(&[]), b"?>") else {
                return Some(need_or(eof, PrefixRes::NotForRust));
            };
            if !validate_xml_decl(rest.get(5..5 + rel_end).unwrap_or(&[])) {
                return Some(PrefixRes::NotForRust);
            }
            self.pos += 5 + rel_end + 2;
        }
        self.phase = Phase::Prolog;
        None
    }

    fn step_prolog(&mut self, bytes: &[u8], eof: bool) -> Option<PrefixRes> {
        self.pos = skip_ws(bytes, self.pos);
        let rest = bytes.get(self.pos..).unwrap_or(&[]);
        if rest.is_empty() {
            return Some(need_or(eof, PrefixRes::NotForRust));
        }
        if rest.first() != Some(&b'<') {
            return Some(PrefixRes::NotForRust);
        }
        if rest.len() < 4 {
            return Some(need_or(eof, PrefixRes::NotForRust));
        }
        if rest.starts_with(b"<!--") {
            return self.skip_prolog_comment(rest, eof);
        }
        if rest.starts_with(b"<!") || rest.starts_with(b"</") {
            return Some(PrefixRes::NotForRust);
        }
        if rest.starts_with(b"<?") {
            return self.skip_prolog_pi(rest, eof);
        }
        self.phase = Phase::RootTag;
        None
    }

    fn skip_prolog_comment(&mut self, rest: &[u8], eof: bool) -> Option<PrefixRes> {
        let mut i = 4;
        while let Some(&b) = rest.get(i) {
            if b == b'-' && rest.get(i + 1) == Some(&b'-') {
                return match rest.get(i + 2) {
                    Some(b'>') => {
                        self.pos += i + 3;
                        None
                    }
                    Some(_) => Some(PrefixRes::NotForRust),
                    None => Some(need_or(eof, PrefixRes::NotForRust)),
                };
            }
            i += 1;
        }
        Some(need_or(eof, PrefixRes::NotForRust))
    }

    fn skip_prolog_pi(&mut self, rest: &[u8], eof: bool) -> Option<PrefixRes> {
        if is_xml_decl_start(rest) {
            return Some(PrefixRes::NotForRust);
        }
        let Some(rel_end) = find_bytes(rest.get(2..).unwrap_or(&[]), b"?>") else {
            return Some(need_or(eof, PrefixRes::NotForRust));
        };
        self.pos += 2 + rel_end + 2;
        None
    }

    fn step_root_tag(&mut self, bytes: &[u8], eof: bool) -> Option<PrefixRes> {
        let Some(found) = find_start_tag_end(bytes, self.pos) else {
            return Some(PrefixRes::NotForRust);
        };
        let Some((tag_end, self_closing)) = found else {
            return Some(need_or(eof, PrefixRes::NotForRust));
        };
        let slice = bytes.get(self.pos..tag_end).unwrap_or(&[]);
        if std::str::from_utf8(slice).is_err() {
            return Some(PrefixRes::NotForRust);
        }
        if self_closing {
            return Some(PrefixRes::Passthrough);
        }
        let (main_prefix, namespaces) = match parse_root_start(slice, self.root_local) {
            RootParse::Ok(pfx, ns) => (pfx, ns),
            RootParse::Passthrough => return Some(PrefixRes::Passthrough),
            RootParse::NotForRust => return Some(PrefixRes::NotForRust),
        };
        self.pos = tag_end;
        if self.target_child.is_none() {
            return Some(PrefixRes::Ready {
                end: self.pos,
                main_prefix,
                namespaces,
            });
        }
        self.main_prefix = main_prefix;
        self.namespaces = namespaces;
        self.phase = Phase::FindChild;
        None
    }

    fn step_find_child(&mut self, bytes: &[u8], eof: bool) -> Option<PrefixRes> {
        if let Some(ref mut finder) = self.child_finder {
            let tail = bytes.get(self.child_start..).unwrap_or(&[]);
            return match finder.advance(tail) {
                FindRes::NeedMore => Some(need_or(eof, PrefixRes::Passthrough)),
                FindRes::Broken => Some(PrefixRes::Passthrough),
                FindRes::Found(len) => {
                    self.pos = self.child_start + len;
                    self.child_finder = None;
                    None
                }
            };
        }
        self.pos = skip_ws(bytes, self.pos);
        let rest = bytes.get(self.pos..).unwrap_or(&[]);
        if rest.is_empty() {
            return Some(need_or(eof, PrefixRes::Passthrough));
        }
        if rest.first() != Some(&b'<') {
            return match rest.iter().position(|&b| b == b'<') {
                Some(rel) => {
                    self.pos += rel;
                    None
                }
                None => Some(need_or(eof, PrefixRes::Passthrough)),
            };
        }
        if rest.len() < 4 {
            return Some(need_or(eof, PrefixRes::Passthrough));
        }
        self.dispatch_child_markup(bytes, rest, eof)
    }

    fn dispatch_child_markup(&mut self, bytes: &[u8], rest: &[u8], eof: bool) -> Option<PrefixRes> {
        let finder = if rest.starts_with(b"<!--") {
            Some(ElemFinder::new_comment())
        } else if rest.starts_with(b"<![CDATA[") {
            Some(ElemFinder::new_cdata())
        } else if b"<![CDATA[".starts_with(rest) {
            return Some(need_or(eof, PrefixRes::Passthrough));
        } else if rest.starts_with(b"<?") {
            Some(ElemFinder::new_pi())
        } else {
            None
        };
        if let Some(f) = finder {
            self.child_start = self.pos;
            self.child_finder = Some(f);
            return None;
        }
        if rest.starts_with(b"</") || rest.starts_with(b"<!") {
            return Some(PrefixRes::Passthrough);
        }
        self.check_child_tag(bytes, eof)
    }

    fn check_child_tag(&mut self, bytes: &[u8], eof: bool) -> Option<PrefixRes> {
        let Some((name, _)) = scan_tag_name_loose(bytes, self.pos + 1) else {
            return Some(need_or(eof, PrefixRes::Passthrough));
        };
        let target = self.target_child.unwrap_or(b"");
        if matches_prefixed(name, &self.main_prefix, target) {
            let Some(found) = find_start_tag_end(bytes, self.pos) else {
                return Some(PrefixRes::Passthrough);
            };
            let Some((tag_end, self_closing)) = found else {
                return Some(need_or(eof, PrefixRes::Passthrough));
            };
            let slice = bytes.get(self.pos..tag_end).unwrap_or(&[]);
            if self_closing || start_tag_has_xmlns(slice) != Some(false) {
                return Some(PrefixRes::Passthrough);
            }
            return Some(PrefixRes::Ready {
                end: tag_end,
                main_prefix: std::mem::take(&mut self.main_prefix),
                namespaces: std::mem::take(&mut self.namespaces),
            });
        }
        if has_local_name(name, target) {
            return Some(PrefixRes::Passthrough);
        }
        self.child_start = self.pos;
        self.child_finder = Some(ElemFinder::new_element(true));
        None
    }
}

fn need_or(eof: bool, on_eof: PrefixRes) -> PrefixRes {
    if eof { on_eof } else { PrefixRes::NeedMore }
}
