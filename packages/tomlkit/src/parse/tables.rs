//! Tables and arrays of tables.

use std::borrow::Cow;

use super::{MOST_DEEP, Parser};
use crate::tree::{Done, Item, NotMine, Table, Trivia};

/// The line at the top of a table.
struct Header<'a> {
    key: Vec<usize>,
    is_aot: bool,
    /// The key as it was written.
    shown: &'a str,
    trivia: Trivia<'a>,
}

impl<'a> Parser<'a> {
    /// The key between the brackets, and whether there are two of them.
    fn header_key(&mut self) -> Done<(Vec<usize>, bool)> {
        self.expect(b'[')?;
        let is_aot = self.peek() == Some(b'[');
        self.at += usize::from(is_aot);
        Ok((self.key()?, is_aot))
    }

    fn header(&mut self) -> Done<Header<'a>> {
        let indent = self.since(self.mark);
        let start = self.at;
        let (key, is_aot) = self.header_key()?;
        let shown = self.since(start + 1 + usize::from(is_aot));
        self.expect(b']')?;
        if is_aot {
            self.expect(b']')?;
        }
        let mut trivia = Trivia::default();
        self.comment(&mut trivia, true)?;
        trivia.indent = indent.into();
        Ok(Header {
            key,
            is_aot,
            shown,
            trivia,
        })
    }

    /// `Parser._peek_table`: the key of the next table.
    fn peek_table(&mut self) -> Done<(Vec<usize>, bool)> {
        let at = self.at;
        let found = self.header_key()?;
        self.at = at;
        Ok(found)
    }

    /// The name of a key with all its parts.
    fn full_name(&self, key: &[usize]) -> Done<Cow<'a, str>> {
        if let [key] = key {
            return Ok(self.tree.key(*key)?.text.clone());
        }
        let mut parts = Vec::with_capacity(key.len());
        for &part in key {
            parts.push(&*self.tree.key(part)?.text);
        }
        Ok(parts.join(".").into())
    }

    /// `Parser._parse_table`.
    pub(super) fn table(&mut self, parent: &[usize]) -> Done<(usize, Item<'a>)> {
        let header = self.header()?;
        let own = header.key.get(parent.len()..).ok_or(NotMine)?;
        let depth = self.depth;
        self.depth += own.len().max(1);
        if self.depth > MOST_DEEP {
            return Err(NotMine);
        }
        let (outer, inner) = self.new_tables(&header, own)?;
        self.body(inner, &header.key)?;
        self.depth = depth;
        let &key = own.first().or(header.key.first()).ok_or(NotMine)?;
        let is_part = match self.aots.last() {
            Some(name) => self.is_same(name, &header.key)?,
            None => false,
        };
        if own.len() > 1 || !header.is_aot || is_part {
            return Ok((key, Item::Table(outer)));
        }
        Ok((key, self.aot(outer, &header.key)?))
    }

    /// Makes a table and those around it that nobody has defined. Gives the outer one and the inner one.
    fn new_tables(&mut self, header: &Header<'a>, own: &[usize]) -> Done<(usize, usize)> {
        let [first, rest @ ..] = own else {
            let table = self.new_table(header, &header.key, true, header.trivia.clone())?;
            return Ok((table, table));
        };
        let mut trivia = header.trivia.clone();
        if !rest.is_empty() {
            trivia.indent = "".into();
            if header.is_aot && self.is_open_aot(*first)? {
                return Err(NotMine);
            }
        }
        let outer = self.new_table(header, &[*first], rest.is_empty(), trivia)?;
        let mut current = outer;
        for (place, &part) in rest.iter().enumerate() {
            let is_last = place + 1 == rest.len();
            let table = self.new_table(header, &[part], is_last, header.trivia.clone())?;
            let item = if is_last && header.is_aot {
                let name = self.tree.table(current)?.name.clone();
                self.tree.add_aot(vec![table], name)
            } else {
                Item::Table(table)
            };
            self.tree.raw_append_to_table(current, &[part], item)?;
            current = table;
        }
        Ok((outer, current))
    }

    /// Whether a key alone is the name of an array of tables that is being read.
    fn is_open_aot(&self, key: usize) -> Done<bool> {
        for name in &self.aots {
            if self.is_same(name, &[key])? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn new_table(
        &mut self,
        header: &Header<'a>,
        name: &[usize],
        is_last: bool,
        trivia: Trivia<'a>,
    ) -> Done<usize> {
        let name = Some(self.full_name(name)?);
        let container = self.tree.add_container();
        Ok(self.tree.add_table(Table {
            container,
            trivia,
            is_aot_element: header.is_aot && is_last,
            is_super: !is_last,
            name,
            display_name: is_last.then_some(header.shown),
        }))
    }

    /// Everything up to the next table that does not belong to this one.
    fn body(&mut self, table: usize, name: &[usize]) -> Done<()> {
        let container = self.tree.table(table)?.container;
        while !self.is_end() {
            let Some((key, item)) = self.item()? else {
                self.children(table, name)?;
                break;
            };
            if !self.merge_space(item, container)? {
                self.tree.raw_append_to_table(table, &key, item)?;
            }
        }
        self.tree.validate_all(container)
    }

    fn children(&mut self, table: usize, name: &[usize]) -> Done<()> {
        while !self.is_end() {
            let (next, _) = self.peek_table()?;
            if next.len() == name.len() || !self.starts_with(&next, name)? {
                break;
            }
            let (key, item) = self.table(name)?;
            self.tree.raw_append_to_table(table, &[key], item)?;
        }
        Ok(())
    }

    /// `Parser._parse_aot`.
    fn aot(&mut self, first: usize, name: &[usize]) -> Done<Item<'a>> {
        let mut tables = vec![first];
        self.aots.push(name.to_vec());
        while !self.is_end() {
            let (next, is_aot) = self.peek_table()?;
            if !is_aot || !self.is_same(&next, name)? {
                break;
            }
            match self.table(name)?.1 {
                Item::Table(table) => tables.push(table),
                _ => return Err(NotMine),
            }
        }
        self.aots.pop();
        Ok(self.tree.add_aot(tables, None))
    }
}
