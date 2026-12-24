//! Admonitions, `!!! note "Title"`.

use super::{Parser, Queue, detab, spaces};
use crate::chars::{is_word, lower};
use crate::text::{Decline, after, cut, line_end, part};
use crate::tree::{Id, Text};

/// The first line with a mark.
struct Found<'t> {
    start: usize,
    end: usize,
    classes: &'t str,
    title: Option<&'t str>,
}

impl Parser<'_> {
    pub(super) fn admonition(
        &mut self,
        parent: Id,
        blocks: &mut Queue<'_>,
    ) -> Result<bool, Decline> {
        let is_new = find(blocks.next()).is_some();
        let open = if is_new {
            None
        } else {
            self.open_admonition(parent, blocks.next())
        };
        if !is_new && open.is_none() {
            return Ok(false);
        }
        let block = blocks.take();
        let (box_id, content, rest) = if let Some(found) = find(&block) {
            if found.start > 0 {
                self.parse_block(parent, part(&block, 0..found.start))?;
            }
            let (content, rest) = detab(after(&block, found.end), self.doc.tab);
            (
                self.new_admonition(parent, &found)?,
                content,
                rest.map(|rest| found.end + rest),
            )
        } else {
            let (sibling, indent) = open.ok_or(Decline)?;
            let (content, rest) = detab(&block, indent);
            self.append_text(sibling);
            (sibling, content, rest)
        };
        self.parse(box_id, &content)?;
        if let Some(rest) = rest.filter(|&rest| rest < block.len()) {
            blocks.push(cut(&block, rest..block.len()));
        }
        Ok(true)
    }

    fn new_admonition(&mut self, parent: Id, found: &Found<'_>) -> Result<Id, Decline> {
        let words: Vec<_> = found
            .classes
            .split(' ')
            .filter(|word| !word.is_empty())
            .collect();
        let classes = lower(&words.join(" "))?;
        let title = match found.title {
            Some(title) => title.to_owned(),
            None => capitalize(classes.split(' ').next().unwrap_or_default())?,
        };
        let added = self.tree.add(parent, "div");
        self.tree[added].set("class", Some(format!("admonition {classes}")));
        if !title.is_empty() {
            let paragraph = self.tree.add(added, "p");
            self.tree[paragraph].text = Text::plain(title);
            self.tree[paragraph].set("class", Some("admonition-title".to_owned()));
        }
        Ok(added)
    }

    /// The element that an indented block belongs to, and how far it is indented.
    fn open_admonition(&self, parent: Id, block: &str) -> Option<(Id, usize)> {
        let tab = self.doc.tab;
        let mut sibling = self.tree.last(parent)?;
        let class = self.tree[sibling].get("class").unwrap_or_default();
        if self.tree.tag(sibling) != "div" || !class.contains("admonition") {
            return None;
        }
        let mut indent = spaces(block);
        let mut taken = 0;
        while let Some(last) = self.tree.last(sibling)
            && indent >= tab * 2
            && matches!(self.tree.tag(last), "ul" | "ol" | "dl")
        {
            sibling = self.tree.last(last)?;
            indent -= tab;
            taken += tab;
        }
        (indent >= tab).then_some((sibling, taken + tab))
    }

    /// Moves the text of a list item into a paragraph behind its other children.
    fn append_text(&mut self, item: Id) {
        if matches!(self.tree.tag(item), "li" | "dd") && !self.tree[item].text().is_empty() {
            let text = self.tree[item].text.replace(Text::empty());
            let paragraph = self.tree.add(item, "p");
            self.tree[paragraph].text = text;
        }
    }
}

/// `str.capitalize` for a word that is lower case already.
fn capitalize(word: &str) -> Result<String, Decline> {
    let mut letters = word.chars();
    let Some(first) = letters.next() else {
        return Ok(String::new());
    };
    let mut upper = first.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(upper), None) if first < '\u{180}' => Ok(format!("{upper}{}", letters.as_str())),
        _ => Err(Decline),
    }
}

fn find(block: &str) -> Option<Found<'_>> {
    if !block.contains("!!!") {
        return None;
    }
    let mut line = 0;
    while line <= block.len() {
        let end = line_end(block, line);
        if let Some((classes, title)) = read(part(block, line..end)) {
            return Some(Found {
                start: line.max(1) - 1,
                end: (end + 1).min(block.len()),
                classes,
                title,
            });
        }
        line = end + 1;
    }
    None
}

/// The classes and the title in a line.
fn read(line: &str) -> Option<(&str, Option<&str>)> {
    let line = line.strip_prefix("!!!")?.trim_end_matches(' ');
    let line = line.strip_prefix(' ').unwrap_or(line);
    let is_name = |letter: char| is_word(letter) || letter == '-';
    if !line.starts_with(is_name) {
        return None;
    }
    let end = line
        .find(|letter| !is_name(letter) && letter != ' ')
        .unwrap_or(line.len());
    let classes = part(line, 0..end);
    if end == line.len() {
        return Some((classes, None));
    }
    let title = after(line, end).strip_prefix('"')?.strip_suffix('"')?;
    classes.ends_with(' ').then_some((classes, Some(title)))
}
