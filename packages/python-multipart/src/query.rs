//! Phase 1 pure-Rust state machine for `QuerystringParser`.

use crate::event::{MAX_EVENTS, QueryEvent, QueryState};
use crate::stop::{Found, Stop, Watch};

/// Output of Phase 1 for a querystring chunk.
#[derive(Debug)]
pub struct QueryOutput {
    pub state: QueryState,
    pub found_sep: bool,
    pub events: Vec<QueryEvent>,
}

struct QueryMachine<'a> {
    data: &'a [u8],
    state: QueryState,
    found_sep: bool,
    strict: bool,
    pos: usize,
    sep_pos: Option<usize>,
    sep_done: bool,
    events: Vec<QueryEvent>,
    watch: Watch,
}

/// Runs the querystring state machine over one byte slice.
pub fn run_querystring(
    data: &[u8],
    state: QueryState,
    found_sep: bool,
    strict: bool,
) -> Found<QueryOutput> {
    let mut machine = QueryMachine {
        data,
        state,
        found_sep,
        strict,
        pos: 0,
        sep_pos: None,
        sep_done: false,
        events: Vec::new(),
        watch: Watch::default(),
    };
    machine.run()
}

impl QueryMachine<'_> {
    fn run(&mut self) -> Found<QueryOutput> {
        while let Some(&ch) = self.data.get(self.pos) {
            self.watch.step()?;
            if self.events.len() > MAX_EVENTS {
                return Err(Stop::NotMine);
            }
            match self.state {
                QueryState::BeforeField => self.step_before_field(ch)?,
                QueryState::FieldName => self.step_field_name()?,
                QueryState::FieldData => self.step_field_data(),
            }
        }
        Ok(QueryOutput {
            state: self.state,
            found_sep: self.found_sep,
            events: std::mem::take(&mut self.events),
        })
    }

    fn step_before_field(&mut self, ch: u8) -> Found<()> {
        if ch == b'&' {
            if self.found_sep && self.strict {
                return Err(Stop::NotMine);
            }
            self.found_sep = true;
            self.pos += 1;
            if !self.strict {
                while self.data.get(self.pos) == Some(&b'&') {
                    self.pos += 1;
                }
            }
        } else {
            self.events.push(QueryEvent::FieldStart);
            self.state = QueryState::FieldName;
            self.found_sep = false;
        }
        Ok(())
    }

    fn step_field_name(&mut self) -> Found<()> {
        let rest = self.data.get(self.pos..).ok_or(Stop::NotMine)?;
        self.sep_pos = memchr::memchr(b'&', rest).map(|rel| self.pos + rel);
        self.sep_done = self.sep_pos.is_none();
        let end = self.sep_pos.unwrap_or(self.data.len());
        let name_slice = self.data.get(self.pos..end).ok_or(Stop::NotMine)?;
        if let Some(rel) = memchr::memchr(b'=', name_slice) {
            let eq_pos = self.pos + rel;
            if self.pos != eq_pos {
                self.events.push(QueryEvent::FieldName(self.pos, eq_pos));
            }
            self.pos = eq_pos + 1;
            self.state = QueryState::FieldData;
            return Ok(());
        }
        if let Some(sp) = self.sep_pos {
            if self.strict {
                return Err(Stop::NotMine);
            }
            if self.pos != sp {
                self.events.push(QueryEvent::FieldName(self.pos, sp));
            }
            self.events.push(QueryEvent::FieldEnd);
            self.pos = sp;
            self.state = QueryState::BeforeField;
        } else {
            if self.pos != self.data.len() {
                self.events
                    .push(QueryEvent::FieldName(self.pos, self.data.len()));
            }
            self.pos = self.data.len();
        }
        Ok(())
    }

    fn step_field_data(&mut self) {
        if !self.sep_done && self.sep_pos.is_none_or(|p| p < self.pos) {
            self.sep_pos = self
                .data
                .get(self.pos..)
                .and_then(|rest| memchr::memchr(b'&', rest).map(|rel| self.pos + rel));
            self.sep_done = self.sep_pos.is_none();
        }
        if let Some(sp) = self.sep_pos {
            if self.pos != sp {
                self.events.push(QueryEvent::FieldData(self.pos, sp));
            }
            self.events.push(QueryEvent::FieldEnd);
            if sp + 1 < self.data.len() && self.data.get(sp + 1) != Some(&b'&') {
                self.events.push(QueryEvent::FieldStart);
                self.pos = sp + 1;
                self.state = QueryState::FieldName;
            } else {
                self.pos = sp;
                self.state = QueryState::BeforeField;
            }
        } else {
            if self.pos != self.data.len() {
                self.events
                    .push(QueryEvent::FieldData(self.pos, self.data.len()));
            }
            self.pos = self.data.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_query(chunks: &[&[u8]], strict: bool) -> Option<Vec<(u8, Vec<u8>)>> {
        let mut state = QueryState::BeforeField;
        let mut found_sep = false;
        let mut out: Vec<(u8, Vec<u8>)> = Vec::new();
        for &chunk in chunks {
            let res = run_querystring(chunk, state, found_sep, strict).ok()?;
            for ev in res.events {
                match ev {
                    QueryEvent::FieldStart => out.push((0, Vec::new())),
                    QueryEvent::FieldName(s, e) => {
                        push_merged(&mut out, 1, chunk.get(s..e).unwrap_or_default());
                    }
                    QueryEvent::FieldData(s, e) => {
                        push_merged(&mut out, 2, chunk.get(s..e).unwrap_or_default());
                    }
                    QueryEvent::FieldEnd => out.push((3, Vec::new())),
                }
            }
            state = res.state;
            found_sep = res.found_sep;
        }
        Some(out)
    }

    fn push_merged(out: &mut Vec<(u8, Vec<u8>)>, tag: u8, bytes: &[u8]) {
        if let Some((last_tag, last_bytes)) = out.last_mut()
            && *last_tag == tag
        {
            last_bytes.extend_from_slice(bytes);
            return;
        }
        out.push((tag, bytes.to_vec()));
    }

    #[test]
    fn split_at_every_byte_matches_uncut() {
        let data = b"&&a=1&b=&&c&=2&d=x=y&";
        let expected = collect_query(&[data], false);
        assert!(expected.is_some());
        for cut in 1..data.len() {
            if let Some((a, b)) = data.split_at_checked(cut) {
                assert_eq!(collect_query(&[a, b], false), expected);
            }
        }
        let singles: Vec<&[u8]> = data.chunks(1).collect();
        assert_eq!(collect_query(&singles, false), expected);

        let strict_data = b"foo=bar&baz=qux";
        let strict_expected = collect_query(&[strict_data], true);
        for cut in 1..strict_data.len() {
            if let Some((a, b)) = strict_data.split_at_checked(cut) {
                assert_eq!(collect_query(&[a, b], true), strict_expected);
            }
        }
        assert!(collect_query(&[b"a=1&&b=2"], true).is_none());
        assert!(collect_query(&[b"a=1&blank&b=2"], true).is_none());
    }
}
