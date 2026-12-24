//! Lists and what is indented under their items.

use super::{Parser, Queue, State, loose_detab, spaces};
use crate::chars::is_digit;
use crate::text::{Decline, after, line_end, lstrip, part};
use crate::tree::{Id, Text};

/// Where a line starts a list item.
#[derive(Clone, Copy)]
struct Mark<'t> {
    /// The digits in front of the dot, or nothing for other lists.
    number: Option<&'t str>,
    content: &'t str,
}

/// What kinds of marks count for a list.
#[derive(Clone, Copy)]
struct Marks {
    has_numbers: bool,
    has_bullets: bool,
}

impl Marks {
    /// Reads the mark behind the indentation of a line.
    fn read(self, line: &str) -> Option<Mark<'_>> {
        let end = line.find(|letter| !is_digit(letter)).unwrap_or(line.len());
        let mark_end = match line.as_bytes().get(end)? {
            b'.' if end > 0 && self.has_numbers => end + 1,
            b'*' | b'+' | b'-' if end == 0 && self.has_bullets => 1,
            _ => return None,
        };
        let rest = after(line, mark_end);
        let content = rest.trim_start_matches(' ');
        let number = (end > 0).then(|| part(line, 0..end));
        (content.len() < rest.len()).then_some(Mark { number, content })
    }
}

impl Parser<'_> {
    pub(super) fn list(
        &mut self,
        parent: Id,
        blocks: &mut Queue<'_>,
        is_ordered: bool,
        is_sane: bool,
    ) -> Result<bool, Decline> {
        let block = blocks.next();
        let own = Marks {
            has_numbers: is_ordered,
            has_bullets: !is_ordered,
        };
        let indent = spaces(block);
        if indent >= self.doc.tab || own.read(part(block, indent..line_end(block, 0))).is_none() {
            return Ok(false);
        }
        let block = blocks.take();
        let marks = if is_sane {
            own
        } else {
            Marks {
                has_numbers: true,
                has_bullets: true,
            }
        };
        let mut items = self.items(&block, marks, is_ordered)?.into_iter();
        let tag = if is_ordered { "ol" } else { "ul" };
        let siblings: &[&str] = if is_sane { &[tag] } else { &["ol", "ul"] };
        let list = if let Some(last) = self
            .tree
            .last(parent)
            .filter(|&last| siblings.contains(&self.tree.tag(last)))
        {
            let first = items.next().ok_or(Decline)?;
            self.loose_item(last, &first)?;
            last
        } else if matches!(self.tree.tag(parent), "ol" | "ul") {
            parent
        } else {
            let list = self.tree.add(parent, tag);
            if is_sane && is_ordered && self.start != "1" {
                self.tree[list].set("start", Some(self.start.clone()));
            }
            list
        };
        self.within(State::List, |parser| {
            items.try_for_each(|item| parser.item(list, &item))
        })?;
        Ok(true)
    }

    /// `get_items`.
    fn items(
        &mut self,
        block: &str,
        marks: Marks,
        is_ordered: bool,
    ) -> Result<Vec<String>, Decline> {
        let tab = self.doc.tab;
        let nested = Marks {
            has_numbers: true,
            has_bullets: true,
        };
        let mut items: Vec<(bool, String)> = Vec::new();
        for line in block.split('\n') {
            let indent = spaces(line);
            let rest = after(line, indent);
            if let Some(mark) = marks.read(rest).filter(|_| indent < tab) {
                if items.is_empty() && is_ordered {
                    self.start = mark.number.ok_or(Decline)?.to_owned();
                }
                items.push((false, mark.content.to_owned()));
                continue;
            }
            let is_nested = (tab..tab * 2).contains(&indent) && nested.read(rest).is_some();
            let (was_nested, item) = items.last_mut().ok_or(Decline)?;
            if is_nested && !*was_nested {
                items.push((true, line.to_owned()));
            } else {
                item.push('\n');
                *item += line;
            }
        }
        Ok(items.into_iter().map(|(_, item)| item).collect())
    }

    fn item(&mut self, list: Id, item: &str) -> Result<(), Decline> {
        let parent = if spaces(item) >= self.doc.tab {
            self.tree.last(list).ok_or(Decline)?
        } else {
            self.tree.add(list, "li")
        };
        self.parse_block(parent, item)
    }

    /// Adds the first item of a block to a list that was there before.
    fn loose_item(&mut self, list: Id, item: &str) -> Result<(), Decline> {
        let last = self.tree.last(list).ok_or(Decline)?;
        self.wrap_text(last);
        if let Some(child) = self.tree.last(last)
            && !self.tree[child].tail().is_empty()
        {
            let paragraph = self.tree.add(last, "p");
            self.tree[paragraph].text = Text::plain(lstrip(self.tree[child].tail()));
            self.tree[child].tail = Text::plain("");
        }
        let added = self.tree.add(list, "li");
        self.within(State::LooseList, |parser| parser.parse_block(added, item))
    }

    /// Moves the text of an item into a paragraph in front of its other children.
    fn wrap_text(&mut self, item: Id) {
        if self.tree[item].text().is_empty() {
            return;
        }
        let paragraph = self.tree.make("p");
        self.tree[paragraph].text = self.tree[item].text.replace(Text::empty());
        self.tree[item].children.insert(0, paragraph);
    }

    /// `ListIndentProcessor` and, for definitions, `DefListIndentProcessor`.
    pub(super) fn indent(
        &mut self,
        parent: Id,
        blocks: &mut Queue<'_>,
        is_definition: bool,
    ) -> Result<bool, Decline> {
        let (items, lists): (&[&str], &[&str]) = if is_definition {
            (&["dd", "li"], &["dl", "ol", "ul"])
        } else {
            (&["li"], &["ul", "ol"])
        };
        let is_item = items.contains(&self.tree.tag(parent));
        let is_right = is_item || self.is_last_of(parent, lists);
        if spaces(blocks.next()) < self.doc.tab || self.is_state(State::Detabbed) || !is_right {
            return Ok(false);
        }
        let block = blocks.take();
        let (level, sibling) = self.level(parent, spaces(&block) / self.doc.tab, items, lists);
        let block = loose_detab(&block, self.doc.tab * level);
        self.within(State::Detabbed, |parser| {
            if is_item {
                let last = parser
                    .tree
                    .last(parent)
                    .filter(|&last| lists.contains(&parser.tree.tag(last)));
                parser.parse_block(last.unwrap_or(parent), &block)
            } else if items.contains(&parser.tree.tag(sibling)) {
                parser.parse_block(sibling, &block)
            } else if let Some(last) = parser
                .tree
                .last(sibling)
                .filter(|&last| items.contains(&parser.tree.tag(last)))
            {
                parser.wrap_text(last);
                parser.parse(last, &block)
            } else {
                let item = parser
                    .tree
                    .add(sibling, if is_definition { "dd" } else { "li" });
                parser.parse_block(item, &block)
            }
        })?;
        Ok(true)
    }

    /// `get_level`: how much of the indentation belongs to lists, and the innermost of them.
    fn level(&self, parent: Id, indent: usize, items: &[&str], lists: &[&str]) -> (usize, Id) {
        let mut level = usize::from(self.is_state(State::List));
        let mut parent = parent;
        while indent > level {
            let Some(child) = self.tree.last(parent) else {
                break;
            };
            let tag = self.tree.tag(child);
            if lists.contains(&tag) {
                level += 1;
            } else if !items.contains(&tag) {
                break;
            }
            parent = child;
        }
        (level, parent)
    }
}
