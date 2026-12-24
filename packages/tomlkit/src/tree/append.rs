//! `Container.append` and its relatives, for documents that are being parsed.

use std::borrow::Cow;

use super::{Done, Entry, Item, NotMine, Table, Tree, Trivia};

/// The spaces of `r"(?s)^[^ ]*([ ]+).*$"`.
fn first_spaces(text: &str) -> &str {
    let start = text.find(' ').unwrap_or(text.len());
    let rest = text.get(start..).unwrap_or_default();
    let end = rest.find(|letter| letter != ' ').unwrap_or(rest.len());
    rest.get(..end).unwrap_or_default()
}

/// Puts the spaces of a parent before the first space of an indentation.
fn indent_more(parent: &str, indent: &mut Cow<'_, str>) {
    let spaces = first_spaces(parent);
    if !spaces.is_empty() {
        let at = indent.find(' ').unwrap_or(indent.len());
        indent.to_mut().insert_str(at, spaces);
    }
}

impl<'a> Tree<'a> {
    /// `Table.raw_append`, also for a key with dots.
    pub fn raw_append_to_table(&mut self, table: usize, key: &[usize], item: Item<'a>) -> Done<()> {
        let container = self.table(table)?.container;
        self.append_any(container, key, item, false)?;
        match key.first() {
            Some(&first) => self.look_up(container, first).map(|_| ()),
            None => Ok(()),
        }
    }

    /// `Container.append` for no key, a key, or a key with dots.
    pub fn append_any(
        &mut self,
        container: usize,
        key: &[usize],
        item: Item<'a>,
        validate: bool,
    ) -> Done<()> {
        match key {
            [] => self.append(container, None, item, validate),
            [key] => self.append(container, Some(*key), item, validate),
            _ => self.append_dotted(container, key, item),
        }
    }

    /// `Container._handle_dotted_key`.
    fn append_dotted(&mut self, container: usize, key: &[usize], item: Item<'a>) -> Done<()> {
        let ([name, middle @ ..], &last) = (match key {
            [front @ .., last] => (front, last),
            [] => return Err(NotMine),
        }) else {
            return Err(NotMine);
        };
        self.key_mut(*name)?.is_dotted = true;
        let table = self.add_dotted_table();
        let mut current = table;
        for &part in middle {
            self.key_mut(part)?.is_dotted = true;
            let inner = self.add_dotted_table();
            self.append_to_table(current, part, Item::Table(inner))?;
            current = inner;
        }
        self.append_to_table(current, last, item)?;
        self.append(container, Some(*name), Item::Table(table), true)
    }

    fn add_dotted_table(&mut self) -> usize {
        let container = self.add_container();
        self.add_table(Table {
            container,
            trivia: Trivia::default(),
            is_aot_element: false,
            is_super: true,
            name: None,
            display_name: None,
        })
    }

    /// `Table.append`.
    fn append_to_table(&mut self, table: usize, key: usize, item: Item<'a>) -> Done<()> {
        let container = self.table(table)?.container;
        self.append(container, Some(key), item, true)?;
        let found = self.look_up(container, key)?;
        let parent = self.table(table)?.trivia.indent.clone();
        match found {
            Some(Item::Table(child)) => {
                let child = self.tables.get_mut(child).ok_or(NotMine)?;
                indent_more(&parent, &mut child.trivia.indent);
            }
            Some(Item::Aot(child)) => {
                let child = self.aots.get_mut(child).ok_or(NotMine)?;
                indent_more(&parent, &mut child.indent);
            }
            Some(_) if !first_spaces(&parent).is_empty() => return Err(NotMine),
            _ => {}
        }
        Ok(())
    }

    /// `Container.item`, or nothing for a table that is out of order.
    fn look_up(&mut self, container: usize, key: usize) -> Done<Option<Item<'a>>> {
        let entry = self.entry(container, &self.key(key)?.text)?;
        let entry = entry.ok_or(NotMine)?;
        if !entry.is_out_of_order() {
            let place = entry.first;
            return Ok(Some(self.at(container, place)?.1));
        }
        let places: Vec<usize> = entry.places().collect();
        self.check_proxy(container, &places)?;
        Ok(None)
    }

    /// `Container.append`.
    pub fn append(
        &mut self,
        container: usize,
        key: Option<usize>,
        item: Item<'a>,
        validate: bool,
    ) -> Done<()> {
        self.step()?;
        let Some(key) = key else {
            self.container_mut(container)?.body.push((None, item));
            return Ok(());
        };
        self.give_name(key, item)?;
        if self.contains(container, key)? && self.join(container, key, item, validate)? {
            return Ok(());
        }
        self.raw_append(container, key, item)?;
        if validate {
            self.validate_key(container, key)?;
        }
        Ok(())
    }

    fn give_name(&mut self, key: usize, item: Item<'a>) -> Done<()> {
        let name = match item {
            Item::Table(table) => &mut self.tables.get_mut(table).ok_or(NotMine)?.name,
            Item::Aot(aot) => &mut self.aots.get_mut(aot).ok_or(NotMine)?.name,
            _ => return Ok(()),
        };
        if name.is_none() {
            *name = Some(self.keys.get(key).ok_or(NotMine)?.text.clone());
        }
        Ok(())
    }

    /// Adds an item whose key is there already. Says whether that was all.
    fn join(&mut self, container: usize, key: usize, item: Item<'a>, validate: bool) -> Done<bool> {
        let entry = self.entry(container, &self.key(key)?.text)?;
        let place = entry.ok_or(NotMine)?.last();
        let (current_key, current) = self.at(container, place)?;
        match (item, current) {
            (Item::Aot(new), Item::Aot(old)) => {
                self.extend_aot(old, new)?;
                Ok(true)
            }
            (Item::Table(new), Item::Table(old)) => {
                let current_key = current_key.ok_or(NotMine)?;
                self.join_tables(container, (key, new), (current_key, old), validate)
            }
            _ => Err(NotMine),
        }
    }

    fn extend_aot(&mut self, old: usize, new: usize) -> Done<()> {
        let tables = self.aot(new)?.tables.clone();
        let parent = self.aot(old)?.indent.clone();
        for &table in &tables {
            let table = self.tables.get_mut(table).ok_or(NotMine)?;
            indent_more(&parent, &mut table.trivia.indent);
        }
        let old = self.aots.get_mut(old).ok_or(NotMine)?;
        old.tables.extend(tables);
        Ok(())
    }

    fn join_tables(
        &mut self,
        container: usize,
        (key, new): (usize, usize),
        (current_key, old): (usize, usize),
        validate: bool,
    ) -> Done<bool> {
        let (table, current) = (self.table(new)?, self.table(old)?);
        let is_dotted = self.key(current_key)?.is_dotted;
        match (current.is_super, table.is_super) {
            _ if table.is_aot_element => return Err(NotMine),
            (true, true) => {}
            (true, false) if is_dotted => return Err(NotMine),
            (false, false) => return Err(NotMine),
            _ => return self.check_candidate(old, new).map(|()| false),
        }
        let last_table = self.container(container)?.table_keys.last();
        let is_last = match last_table {
            Some(&last) => self.key(last)?.text == self.key(current_key)?.text,
            None => return Err(NotMine),
        };
        if is_dotted || !is_last || self.key(key)?.is_dotted {
            self.raw_append(container, key, Item::Table(new))?;
            if validate {
                self.validate_key(container, key)?;
            }
            return Ok(true);
        }
        let inner = self.table(new)?.container;
        let body = self.container(inner)?.body.clone();
        for (key, item) in body {
            self.append_to_table(old, key.ok_or(NotMine)?, item)?;
        }
        Ok(true)
    }

    /// `Container._raw_append`.
    pub(super) fn raw_append(&mut self, container: usize, key: usize, item: Item<'a>) -> Done<()> {
        self.step()?;
        let text = self.key(key)?.text.clone();
        let shown = match item {
            Item::Aot(aot) => self.aot(aot)?.tables.len(),
            _ => 0,
        };
        let known = self.entry(container, &text)?.map(Entry::last);
        if let Some(last) = known
            && !matches!(self.at(container, last)?.1, Item::Table(_))
        {
            return Err(NotMine);
        }
        let found = self.container_mut(container)?;
        let place = found.body.len();
        found.body.push((Some(key), item));
        if matches!(item, Item::Table(_) | Item::Aot(_)) {
            found.table_keys.push(key);
        }
        if let Some(&at) = found.places.get(&text) {
            let entry = found.entries.get_mut(at).ok_or(NotMine)?;
            if entry.others.is_empty() {
                found.out_of_order.push(key);
            }
            entry.others.push(place);
            entry.shown = shown;
        } else {
            found.places.insert(text, found.entries.len());
            found.entries.push(Entry {
                key,
                first: place,
                others: Vec::new(),
                shown,
            });
        }
        Ok(())
    }
}
