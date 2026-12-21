//! `reindent_aligned`

use super::cases::branches;
use super::keywords::next_keyword;
use super::lines::signed;
use crate::chars::is_space;
use crate::kind::Kind;
use crate::stop::{Done, Stop};
use crate::tree::{Class, Id, ROOT, Tree};
use crate::word::Word;

/// The length of `SELECT`.
const KEYWORD: i64 = 6;
/// The length of `CASE WHEN `.
const CASE_WHEN: i64 = 10;

/// Aligns the keywords of statements to the right.
pub struct Aligned {
    unit: &'static str,
    indent: i64,
    offset: i64,
}

impl Aligned {
    /// Start with the first statement.
    pub fn new(unit: &'static str) -> Self {
        Self {
            unit,
            indent: 0,
            offset: 0,
        }
    }

    /// Align a statement.
    pub fn process(&mut self, tree: &mut Tree<'_>) -> Done {
        if tree.child(ROOT, 0).is_some_and(|id| tree.is_space(id)) {
            tree.remove(ROOT, 0);
        }
        self.default(tree, ROOT)
    }

    fn group(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        match tree.node(list).class {
            Class::Parenthesis => self.parenthesis(tree, list),
            Class::IdentifierList => self.identifiers(tree, list),
            Class::Case => self.case(tree, list),
            _ => self.default(tree, list),
        }
    }

    fn line(&self, tree: &mut Tree<'_>, offset: i64) -> Result<Id, Stop> {
        let length = KEYWORD + offset + self.indent * (2 + KEYWORD) + self.offset;
        let length = usize::try_from(length).unwrap_or(0);
        tree.make_repeated(Kind::Whitespace, "\n", self.unit, length)
    }

    fn default(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        self.split_keywords(tree, list)?;
        for id in tree.groups(list) {
            let index = tree.index(list, id)?;
            let previous = tree.previous(list, index);
            let previous = previous.and_then(|index| tree.child(list, index));
            let offset = if previous.is_some_and(|id| is_group_by(tree, id)) {
                3
            } else {
                0
            };
            self.offset += offset;
            self.group(tree, id)?;
            self.offset -= offset;
        }
        Ok(())
    }

    fn split_keywords(&self, tree: &mut Tree<'_>, list: Id) -> Done {
        let mut next = next_keyword(tree, list, 0, is_split_keyword)?;
        while let Some(index) = next {
            let id = tree.child(list, index).ok_or(Stop::Decline)?;
            let length = if is_join(tree, id) || is_group_by(tree, id) {
                tree.first_word_len(id)
            } else {
                tree.len(id)
            };
            let line = self.line(tree, -signed(length))?;
            tree.insert(list, index, line);
            next = next_keyword(tree, list, index + 2, is_split_keyword)?;
        }
        Ok(())
    }

    fn parenthesis(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let is_select = |tree: &Tree<'_>, id: Id| {
            let node = tree.node(id);
            node.kind == Kind::Dml && node.word == Word::Select
        };
        if tree.find(list, 0, is_select).is_none() {
            return Ok(());
        }
        self.indent += 1;
        let line = self.line(tree, -KEYWORD)?;
        tree.insert_after(list, 0, line);
        self.default(tree, list)?;
        self.indent -= 1;
        let line = self.line(tree, 1)?;
        let last = tree.children(list).len().saturating_sub(1);
        tree.insert(list, last, line);
        Ok(())
    }

    fn identifiers(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let is_name = |id: &Id| !tree.is_space(*id) && !tree.is_mark(*id, ",");
        let children = tree.children(list).iter().copied();
        let names: Vec<Id> = children.filter(is_name).collect();
        let (_, names) = names.split_first().ok_or(Stop::Decline)?;
        for &name in names {
            let line = self.line(tree, 1)?;
            let index = tree.index(list, name)?;
            tree.insert(list, index, line);
        }
        self.default(tree, list)
    }

    fn case(&self, tree: &mut Tree<'_>, list: Id) -> Done {
        let mut branches = branches(tree, list, true);
        let end = tree.find(list, 0, |tree, id| tree.is_keyword(id, Word::End));
        if let Some(end) = end.and_then(|index| tree.child(list, index)) {
            branches.push((None, vec![end]));
        }
        let width = |ids: &[Id]| {
            let length: usize = ids.iter().map(|&id| tree.text_len(id)).sum();
            signed(length + ids.len().saturating_sub(1))
        };
        let widths: Vec<i64> = branches
            .iter()
            .map(|(condition, _)| condition.as_deref().map_or(0, width))
            .collect();
        let widest = widths.iter().copied().max().unwrap_or(0);
        for (number, ((condition, value), width)) in branches.iter().zip(widths).enumerate() {
            let condition = condition.as_deref().unwrap_or_default();
            let start = *condition.first().or(value.first()).ok_or(Stop::Decline)?;
            if number > 0 {
                let line = self.line(tree, CASE_WHEN - signed(tree.text_len(start)))?;
                let index = tree.index(list, start)?;
                tree.insert(list, index, line);
            }
            if let Some(&last) = condition.last() {
                let missing = usize::try_from(widest - width).unwrap_or(0);
                let space = tree.make_repeated(Kind::Whitespace, "", self.unit, missing)?;
                let index = tree.index(list, last)?;
                tree.insert_after(list, index, space);
            }
        }
        Ok(())
    }
}

/// Like the original, this also finds words that only contain one of these, such as `CONSTRAINT`.
fn is_split_keyword(tree: &Tree<'_>, id: Id) -> bool {
    const PARTS: [&str; 12] = [
        "FROM", "ON", "WHERE", "AND", "OR", "HAVING", "LIMIT", "UNION", "VALUES", "SET", "BETWEEN",
        "EXCEPT",
    ];
    if tree.node(id).kind != Kind::Keyword {
        return false;
    }
    let value = tree.value(id).to_ascii_uppercase();
    PARTS.iter().any(|part| value.contains(part)) || is_join(tree, id) || is_group_by(tree, id)
}

fn is_word_byte(byte: Option<&u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

/// Whether `JOIN\b` is found.
fn is_join(tree: &Tree<'_>, id: Id) -> bool {
    if tree.node(id).kind != Kind::Keyword {
        return false;
    }
    let value = tree.value(id).to_ascii_uppercase();
    let mut places = value.match_indices("JOIN");
    places.any(|(start, _)| !is_word_byte(value.as_bytes().get(start + 4)))
}

/// Whether `(GROUP|ORDER)\s+BY\b` is found.
fn is_group_by(tree: &Tree<'_>, id: Id) -> bool {
    if tree.node(id).kind != Kind::Keyword {
        return false;
    }
    let value = tree.value(id).to_ascii_uppercase();
    ["GROUP", "ORDER"].iter().any(|word| {
        value.match_indices(word).any(|(start, word)| {
            let rest = value.get(start + word.len()..).unwrap_or_default();
            let by = rest.trim_start_matches(is_space);
            by.len() < rest.len() && by.starts_with("BY") && !is_word_byte(by.as_bytes().get(2))
        })
    })
}
