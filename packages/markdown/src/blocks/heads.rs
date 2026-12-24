//! Headers.

use super::{Parser, Queue, State, loose_detab};
use crate::text::{Decline, after, char_at, cut, line_end, part, run_of, strip};
use crate::tree::{Id, Name, Text};

impl Parser<'_> {
    fn header(&mut self, parent: Id, level: usize, text: &str) {
        let header = self.tree.add(parent, header_tag(level));
        self.tree[header].text = Text::plain(strip(text));
    }

    pub(super) fn hash_header(
        &mut self,
        parent: Id,
        blocks: &mut Queue<'_>,
    ) -> Result<bool, Decline> {
        let Some(found) = find_header(blocks.next()) else {
            return Ok(false);
        };
        let block = blocks.take();
        if found.start > 0 {
            self.parse_block(parent, part(&block, 0..found.start))?;
        }
        let text =
            found.start + usize::from(found.start > 0 || block.starts_with('\n')) + found.level;
        self.header(parent, found.level, part(&block, text..found.text_end));
        if found.end < block.len() {
            let rest = cut(&block, found.end..block.len());
            let is_loose = self.is_state(State::LooseList);
            blocks.push(if is_loose {
                loose_detab(&rest, self.doc.tab).into()
            } else {
                rest
            });
        }
        Ok(true)
    }

    pub(super) fn setext_header(&mut self, parent: Id, blocks: &mut Queue<'_>) -> bool {
        let block = blocks.next();
        let first = line_end(block, 0);
        let second = line_end(block, first + 1);
        let line = part(block, first + 1..second);
        let Some(mark @ (b'=' | b'-')) = line.bytes().next() else {
            return false;
        };
        if run_of(line, 0, mark) != line.trim_end_matches(' ').len() {
            return false;
        }
        let block = blocks.take();
        self.header(
            parent,
            if mark == b'=' { 1 } else { 2 },
            part(&block, 0..first),
        );
        if second < block.len() {
            blocks.push(cut(&block, second + 1..block.len()));
        }
        true
    }
}

/// The tag of a header.
pub fn header_tag(level: usize) -> Name {
    ["h1", "h2", "h3", "h4", "h5", "h6"]
        .get(level.max(1) - 1)
        .copied()
        .unwrap_or("h6")
        .into()
}

struct Header {
    start: usize,
    level: usize,
    text_end: usize,
    end: usize,
}

/// `HashHeaderProcessor.RE.search`.
fn find_header(block: &str) -> Option<Header> {
    if block.starts_with('#')
        && let Some(found) = read_header(block, 0, 0)
    {
        return Some(found);
    }
    block
        .match_indices("\n#")
        .find_map(|(start, _)| read_header(block, start, start + 1))
}

fn read_header(block: &str, start: usize, hashes: usize) -> Option<Header> {
    let level = run_of(block, hashes, b'#').min(6);
    let mut at = hashes + level;
    loop {
        let end = at + run_of(block, at, b'#');
        match block.as_bytes().get(end) {
            None | Some(b'\n') => {
                return Some(Header {
                    start,
                    level,
                    text_end: at,
                    end: (end + 1).min(block.len()),
                });
            }
            _ if end > at => at = end,
            Some(b'\\') => {
                at += 1 + char_at(block, at + 1)
                    .filter(|&letter| letter != '\n')?
                    .len_utf8()
            }
            _ => at += after(block, at).chars().next()?.len_utf8(),
        }
    }
}
