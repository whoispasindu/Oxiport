//! Definition lists.

use super::{Parser, Queue, State, detab, spaces};
use crate::text::{Decline, after, cut, is_filled, line_end, part, strip};
use crate::tree::{Id, Text};

/// The first line that starts with a colon.
struct Found {
    start: usize,
    content: (usize, usize),
    end: usize,
}

impl Parser<'_> {
    pub(super) fn definition(
        &mut self,
        parent: Id,
        blocks: &mut Queue<'_>,
    ) -> Result<bool, Decline> {
        let Some(found) = find_definition(blocks.next()) else {
            return Ok(false);
        };
        let lines = part(blocks.next(), 0..found.start).split('\n');
        let mut terms: Vec<String> = lines
            .filter(|line| is_filled(line))
            .map(|line| strip(line).to_owned())
            .collect();
        let mut sibling = self.tree.last(parent);
        if terms.is_empty() && sibling.is_none() {
            return Ok(false);
        }
        let block = blocks.take();
        let (content, rest) = content_of(&block, &found, self.doc.tab);
        let mut state = State::List;
        if let Some(paragraph) =
            sibling.filter(|&last| terms.is_empty() && self.tree.tag(last) == "p")
        {
            state = State::LooseList;
            let text = self.tree[paragraph].text.as_ref().ok_or(Decline)?;
            terms = text.value.split('\n').map(str::to_owned).collect();
            self.tree[parent].children.pop();
            sibling = self.tree.last(parent);
        }
        let list = match sibling.filter(|&last| self.tree.tag(last) == "dl") {
            Some(list) => list,
            None => self.tree.add(parent, "dl"),
        };
        if terms.is_empty() && self.is_loose_definition(list) {
            state = State::LooseList;
        }
        for term in terms {
            let added = self.tree.add(list, "dt");
            self.tree[added].text = Text::plain(term);
        }
        let added = self.tree.add(list, "dd");
        self.within(state, |parser| parser.parse_block(added, &content))?;
        if let Some(rest) = rest.filter(|&rest| rest < block.len()) {
            blocks.push(cut(&block, rest..block.len()));
        }
        Ok(true)
    }

    fn is_loose_definition(&self, list: Id) -> bool {
        let last = self
            .tree
            .last(list)
            .filter(|&last| self.tree.tag(last) == "dd");
        last.is_some_and(|last| !self.tree[last].children.is_empty())
    }
}

/// The text of the definition, and where the part starts that is not a part of it.
fn content_of(block: &str, found: &Found, tab: usize) -> (String, Option<usize>) {
    let first = part(block, found.content.0..found.content.1);
    let rest = after(block, found.end);
    let indent = spaces(rest);
    let is_flat = indent <= 3
        && rest
            .as_bytes()
            .get(indent)
            .is_some_and(|&byte| byte != b':');
    let (more, end) = if is_flat {
        (rest.to_owned(), None)
    } else {
        detab(rest, tab)
    };
    let content = if more.is_empty() {
        first.to_owned()
    } else {
        format!("{first}\n{more}")
    };
    (content, end.map(|end| found.end + end))
}

fn find_definition(block: &str) -> Option<Found> {
    if !block.contains(':') {
        return None;
    }
    let mut line = 0;
    while line <= block.len() {
        let end = line_end(block, line);
        let text = part(block, line..end);
        let mark = spaces(text);
        let gap = spaces(after(text, mark + 1));
        if mark <= 3 && text.as_bytes().get(mark) == Some(&b':') && gap > 0 {
            let content = line + mark + 1 + gap.min(3);
            return Some(Found {
                start: line.max(1) - 1,
                content: (content, end),
                end: (end + 1).min(block.len()),
            });
        }
        line = end + 1;
    }
    None
}
