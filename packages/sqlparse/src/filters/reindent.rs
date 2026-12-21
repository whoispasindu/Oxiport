//! `reindent`

use super::cases::branches;
use super::keywords::next_keyword;
use super::lines::{line_len, signed};
use crate::kind::Kind;
use crate::stop::{Done, Stop};
use crate::tree::{Class, Id, Tree};
use crate::word::Word;

/// The options of `reindent`.
pub struct Layout {
    pub unit: &'static str,
    pub width: i64,
    pub wrap_after: i64,
    pub comma_first: bool,
    pub indent_after_first: bool,
    pub indent_columns: bool,
    pub compact: bool,
}

/// Puts line breaks and indentation into statements.
pub struct Reindent<'a> {
    layout: &'a Layout,
    indent: i64,
    offset: i64,
    last_function: Option<i64>,
}

impl<'a> Reindent<'a> {
    /// Start with the first statement.
    pub fn new(layout: &'a Layout) -> Self {
        Self {
            layout,
            indent: i64::from(layout.indent_after_first),
            offset: 0,
            last_function: None,
        }
    }

    /// Indent a group and everything inside it.
    pub fn process(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        match tree.node(list).class {
            Class::Where => self.wheres(tree, list),
            Class::Parenthesis => self.parenthesis(tree, list),
            Class::Function => {
                let name = tree.child(list, 0).ok_or(Stop::Decline)?;
                self.last_function = Some(signed(tree.len(name)));
                self.default(tree, list, true)
            }
            Class::IdentifierList => self.identifiers(tree, list),
            Class::Case => self.case(tree, list),
            Class::Values => self.values(tree, list),
            _ => self.default(tree, list, true),
        }
    }

    fn default(&mut self, tree: &mut Tree<'_>, list: Id, statements: bool) -> Done {
        if statements {
            self.split_statements(tree, list)?;
        }
        self.split_keywords(tree, list)?;
        for id in tree.groups(list) {
            self.process(tree, id)?;
        }
        Ok(())
    }

    fn shifted(&mut self, offset: i64, run: impl FnOnce(&mut Self) -> Done) -> Done {
        self.offset += offset;
        run(self)?;
        self.offset -= offset;
        Ok(())
    }

    fn indented(&mut self, indent: i64, run: impl FnOnce(&mut Self) -> Done) -> Done {
        self.indent += indent;
        run(self)?;
        self.indent -= indent;
        Ok(())
    }

    fn leading(&self) -> i64 {
        self.offset + self.indent * self.layout.width
    }

    fn line(&self, tree: &mut Tree<'_>, offset: i64) -> Result<Id, Stop> {
        let spaces = usize::try_from(self.leading() + offset).unwrap_or(0);
        tree.make_repeated(Kind::Whitespace, "\n", self.layout.unit, spaces)
    }

    fn offset_of(&self, tree: &Tree<'_>, token: Id) -> Result<i64, Stop> {
        Ok(line_len(tree, token)? - self.leading().max(0))
    }

    fn split_statements(&self, tree: &mut Tree<'_>, list: Id) -> Done {
        let mut from = 0;
        while let Some(mut index) = tree.find(list, from, starts_statement) {
            let had_previous = index > 0;
            index -= remove_space_before(tree, list, index);
            if had_previous {
                let line = self.line(tree, 0)?;
                tree.insert(list, index, line);
                index += 1;
            }
            from = index + 1;
        }
        Ok(())
    }

    fn split_keywords(&self, tree: &mut Tree<'_>, list: Id) -> Done {
        let mut next = next_keyword(tree, list, 0, is_split_keyword)?;
        while let Some(mut index) = next {
            let previous = index
                .checked_sub(1)
                .and_then(|index| tree.child(list, index));
            let last = previous.and_then(|id| tree.last_byte(id));
            index -= remove_space_before(tree, list, index);
            if !matches!(last, Some(b'\n' | b'\r')) {
                let line = self.line(tree, 0)?;
                tree.insert(list, index, line);
                index += 1;
            }
            next = next_keyword(tree, list, index + 1, is_split_keyword)?;
        }
        Ok(())
    }

    fn wheres(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let Some(index) = tree.find(list, 0, |tree, id| tree.is_keyword(id, Word::Where)) else {
            return Ok(());
        };
        let line = self.line(tree, 0)?;
        tree.insert(list, index, line);
        self.indented(1, |this| this.default(tree, list, true))
    }

    fn parenthesis(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let is_query = tree.find(list, 0, starts_statement).is_some();
        let open = tree.find(list, 0, |tree, id| tree.is_mark(id, "("));
        let Some(open) = open.and_then(|index| tree.child(list, index)) else {
            return Ok(());
        };
        self.indented(i64::from(is_query), |this| {
            if is_query {
                let line = this.line(tree, 0)?;
                tree.insert_loose(list, 0, line);
            }
            let offset = this.offset_of(tree, open)? + 1;
            this.shifted(offset, |this| this.default(tree, list, !is_query))
        })
    }

    fn identifiers(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let children = tree.children(list).iter().copied();
        let mut names: Vec<Id> = children
            .filter(|&id| !tree.is_space(id) && !tree.is_mark(id, ","))
            .collect();
        let first = names.first().and_then(|&id| tree.first_leaf(id));
        let first = first.ok_or(Stop::Decline)?;
        if !self.layout.indent_columns {
            names.remove(0);
        }
        let offset = match (self.layout.unit, self.layout.indent_columns) {
            ("\t", _) => 1,
            (_, true) => self.layout.width,
            (_, false) => self.offset_of(tree, first)?,
        };
        if is_within(tree, list, &[Class::Function, Class::Values]) {
            self.arguments(tree, list, &names)?;
        } else {
            self.shifted(offset, |this| this.columns(tree, list, &names))?;
        }
        self.default(tree, list, true)
    }

    fn columns(&self, tree: &mut Tree<'_>, list: Id, names: &[Id]) -> Done {
        let mut position = 0;
        for &name in names {
            position += signed(tree.len(name)) + 1;
            if position <= self.layout.wrap_after - self.offset {
                continue;
            }
            let index = tree.index(list, name)?;
            if self.layout.comma_first {
                let Some(comma) = tree.previous(list, index) else {
                    continue;
                };
                let line = self.line(tree, -2)?;
                tree.insert(list, comma, line);
                let after = tree.child(list, comma + 2);
                if after.is_some_and(|id| tree.node(id).kind != Kind::Whitespace) {
                    let space = tree.make(Kind::Whitespace, " ")?;
                    tree.insert_after(list, comma + 1, space);
                }
            } else {
                let line = self.line(tree, 0)?;
                tree.insert(list, index, line);
            }
            position = 0;
        }
        Ok(())
    }

    fn arguments(&mut self, tree: &mut Tree<'_>, list: Id, names: &[Id]) -> Done {
        space_after_commas(tree, list)?;
        let wrap_after = self.layout.wrap_after;
        let length: i64 = names.iter().map(|&id| signed(tree.len(id)) + 1).sum();
        let room = wrap_after - self.offset;
        let offset = match self.last_function {
            Some(name) if wrap_after > 0 && self.offset + length > room => -name - 1,
            _ => 0,
        };
        self.shifted(offset, |this| {
            this.indented(1, |this| this.wrap_arguments(tree, list, names, offset < 0))
        })
    }

    fn wrap_arguments(
        &self,
        tree: &mut Tree<'_>,
        list: Id,
        names: &[Id],
        break_first: bool,
    ) -> Done {
        if break_first {
            let first = *names.first().ok_or(Stop::Decline)?;
            self.break_before(tree, list, first)?;
        }
        let mut position = 0;
        for &name in names {
            position += signed(tree.len(name)) + 1;
            if self.layout.wrap_after > 0 && position > self.layout.wrap_after - self.offset {
                self.break_before(tree, list, name)?;
                position = 0;
            }
        }
        Ok(())
    }

    fn break_before(&self, tree: &mut Tree<'_>, list: Id, token: Id) -> Done {
        let line = self.line(tree, 0)?;
        let index = tree.index(list, token)?;
        tree.insert(list, index, line);
        Ok(())
    }

    fn case(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let branches = branches(tree, list, false);
        let start = tree.child(list, 0).ok_or(Stop::Decline)?;
        let (condition, _) = branches.first().ok_or(Stop::Decline)?;
        let first = condition.as_ref().and_then(|tokens| tokens.first());
        let first = first.and_then(|&id| tree.first_leaf(id));
        let first = first.ok_or(Stop::Decline)?;
        let offset = self.offset_of(tree, start)?;
        self.shifted(offset, |this| {
            let offset = this.offset_of(tree, first)?;
            this.shifted(offset, |this| {
                for (condition, value) in branches.iter().skip(1) {
                    this.branch(tree, list, condition.as_deref(), value)?;
                }
                this.shifted(5, |this| this.default(tree, list, true))
            })?;
            let end = tree.find(list, 0, |tree, id| tree.is_keyword(id, Word::End));
            if let Some(end) = end.filter(|_| !this.layout.compact) {
                let line = this.line(tree, 0)?;
                tree.insert(list, end, line);
            }
            Ok(())
        })
    }

    fn branch(
        &self,
        tree: &mut Tree<'_>,
        list: Id,
        condition: Option<&[Id]>,
        value: &[Id],
    ) -> Done {
        let length = |ids: &[Id]| ids.iter().map(|&id| tree.text_len(id)).sum::<usize>();
        let length = signed(length(condition.unwrap_or_default()) + length(value));
        if self.layout.compact || self.offset + 1 + length <= self.layout.wrap_after {
            return Ok(());
        }
        let first = *condition.unwrap_or(value).first().ok_or(Stop::Decline)?;
        self.break_before(tree, list, first)
    }

    fn values(&mut self, tree: &mut Tree<'_>, list: Id) -> Done {
        let is_tuple = |tree: &Tree<'_>, id: Id| tree.node(id).class == Class::Parenthesis;
        let line = self.line(tree, 0)?;
        tree.insert(list, 0, line);
        let mut next = tree.find(list, 0, is_tuple);
        let first = next.and_then(|index| tree.child(list, index));
        while let Some((index, first)) = next.zip(first) {
            if let Some(comma) = tree.find(list, index + 1, |tree, id| tree.is_mark(id, ",")) {
                if self.layout.comma_first {
                    let offset = self.offset_of(tree, first)? - 2;
                    let line = self.line(tree, offset)?;
                    tree.insert(list, comma, line);
                } else {
                    let tuple = tree.child(list, index).ok_or(Stop::Decline)?;
                    let offset = self.offset_of(tree, tuple)?;
                    let line = self.line(tree, offset)?;
                    tree.insert_after(list, comma, line);
                }
            }
            next = tree.find(list, index + 1, is_tuple);
        }
        Ok(())
    }
}

fn starts_statement(tree: &Tree<'_>, id: Id) -> bool {
    matches!(tree.node(id).kind, Kind::Dml | Kind::Ddl)
}

/// Remove whitespace right before a token. Returns how many tokens are gone.
fn remove_space_before(tree: &mut Tree<'_>, list: Id, index: usize) -> usize {
    let previous = index
        .checked_sub(1)
        .filter(|&index| tree.child(list, index).is_some_and(|id| tree.is_space(id)));
    if let Some(previous) = previous {
        tree.remove(list, previous);
    }
    usize::from(previous.is_some())
}

/// Like the original, this also finds words that only contain one of these, such as `FORMAT`.
fn is_split_keyword(tree: &Tree<'_>, id: Id) -> bool {
    const PARTS: [&str; 12] = [
        "FROM", "AND", "OR", "GROUP BY", "UNION", "VALUES", "SET", "BETWEEN", "EXCEPT", "HAVING",
        "LIMIT", "ORDER BY",
    ];
    if tree.node(id).kind != Kind::Keyword {
        return false;
    }
    let value = tree.value(id).to_ascii_uppercase();
    value.ends_with("JOIN") || PARTS.iter().any(|part| value.contains(part))
}

fn is_within(tree: &Tree<'_>, list: Id, classes: &[Class]) -> bool {
    let mut parent = tree.node(list).parent;
    while let Some(id) = parent {
        let node = tree.node(id);
        if classes.contains(&node.class) {
            return true;
        }
        parent = node.parent;
    }
    false
}

fn space_after_commas(tree: &mut Tree<'_>, list: Id) -> Done {
    let mut index = 0;
    while let Some(id) = tree.child(list, index) {
        if tree.value(id) == "," {
            let next = tree.child(list, index + 1).ok_or(Stop::Decline)?;
            if !tree.is_space(next) {
                let space = tree.make(Kind::Whitespace, " ")?;
                tree.insert_after(list, index, space);
            }
        }
        index += 1;
    }
    Ok(())
}
