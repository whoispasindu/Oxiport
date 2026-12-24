//! The checks of tables that are out of order. The original does them with real containers full of copies, and so does
//! this: only the structure matters, so values are not copied.

use super::{Container, Done, Item, NotMine, Tree, add};

/// How much there was of everything, to forget what a check needed.
struct Mark {
    tables: usize,
    aots: usize,
    containers: usize,
}

impl<'a> Tree<'a> {
    fn mark(&self) -> Mark {
        Mark {
            tables: self.tables.len(),
            aots: self.aots.len(),
            containers: self.containers.len(),
        }
    }

    fn release(&mut self, mark: &Mark) {
        self.tables.truncate(mark.tables);
        self.aots.truncate(mark.aots);
        self.containers.truncate(mark.containers);
    }

    /// `Container.__contains__`, which checks a table that is out of order.
    pub(super) fn contains(&mut self, container: usize, key: usize) -> Done<bool> {
        let text = &self.key(key)?.text;
        let Some(entry) = self.entry(container, text)? else {
            return Ok(false);
        };
        if entry.is_out_of_order() {
            let checked = self.container(container)?.checked.get(text);
            if checked.is_none_or(|(count, _)| *count != entry.count()) {
                let places: Vec<usize> = entry.places().collect();
                self.check_proxy(container, &places)?;
            }
        }
        Ok(true)
    }

    /// `Container._validate_out_of_order_table` for one key.
    pub(super) fn validate_key(&mut self, container: usize, key: usize) -> Done<()> {
        let text = self.key(key)?.text.clone();
        let Some(entry) = self.entry(container, &text)? else {
            return Ok(());
        };
        if !entry.is_out_of_order() {
            return Ok(());
        }
        let count = entry.count();
        let known = self.container(container)?.checked.get(&text).copied();
        let (done, copies) = match known {
            Some((done, copies)) if done <= count => (done, copies),
            _ => (0, self.add_container()),
        };
        let entry = self.entry(container, &text)?.ok_or(NotMine)?;
        let places: Vec<usize> = entry.places_from(done).collect();
        for place in places {
            self.add_copies(copies, container, place)?;
        }
        self.validate_all(copies)?;
        let found = self.container_mut(container)?;
        found.checked.insert(text, (count, copies));
        Ok(())
    }

    fn add_copies(&mut self, copies: usize, container: usize, place: usize) -> Done<()> {
        if let Item::Table(table) = self.at(container, place)?.1 {
            let inner = self.table(table)?.container;
            for (key, item) in self.container(inner)?.body.clone() {
                let copy = self.copy(item)?;
                self.append(copies, key, copy, true)?;
            }
        }
        Ok(())
    }

    /// `Container._validate_out_of_order_table` for all keys.
    pub fn validate_all(&mut self, container: usize) -> Done<()> {
        if self.container(container)?.out_of_order.is_empty() {
            return Ok(());
        }
        for key in self.container(container)?.out_of_order.clone() {
            self.validate_key(container, key)?;
        }
        Ok(())
    }

    /// Does what the constructor of `OutOfOrderTableProxy` does, only to see whether it works.
    pub(super) fn check_proxy(&mut self, container: usize, places: &[usize]) -> Done<()> {
        let mark = self.mark();
        let joined = self.add_container();
        for &place in places {
            if let Item::Table(table) = self.at(container, place)?.1 {
                let inner = self.table(table)?.container;
                for (key, item) in self.container(inner)?.body.clone() {
                    self.join_part(joined, key, item)?;
                }
            }
        }
        self.validate_all(joined)?;
        self.release(&mark);
        Ok(())
    }

    /// One turn of the loop in that constructor, with `_merge_aot_fragment`.
    fn join_part(&mut self, joined: usize, key: Option<usize>, item: Item<'a>) -> Done<()> {
        let Some(key) = key else {
            return self.append(joined, None, item, false);
        };
        let entry = self.entry(joined, &self.key(key)?.text)?;
        if let (Item::Aot(new), Some(entry)) = (item, entry)
            && !entry.is_out_of_order()
        {
            let place = entry.first;
            if let Item::Aot(old) = self.at(joined, place)?.1 {
                let tables = [&*self.aot(old)?.tables, &*self.aot(new)?.tables].concat();
                let merged = self.add_aot(tables, None);
                let body = &mut self.container_mut(joined)?.body;
                body.get_mut(place).ok_or(NotMine)?.1 = merged;
                return Ok(());
            }
        }
        self.raw_append(joined, key, item)
    }

    /// `copy.deepcopy` for the structure of an item.
    fn copy(&mut self, item: Item<'a>) -> Done<Item<'a>> {
        self.step()?;
        match item {
            Item::Table(table) => self.copy_table(table).map(Item::Table),
            Item::Aot(aot) => {
                let mut copy = self.aot(aot)?.clone();
                for table in &mut copy.tables {
                    *table = self.copy_table(*table)?;
                }
                Ok(Item::Aot(add(&mut self.aots, copy)))
            }
            _ => Ok(item),
        }
    }

    fn copy_table(&mut self, table: usize) -> Done<usize> {
        let mut table = self.table(table)?.clone();
        let Container {
            body,
            entries,
            places,
            table_keys,
            out_of_order,
            ..
        } = self.container(table.container)?;
        let mut copy = Container {
            body: body.clone(),
            entries: entries.clone(),
            places: places.clone(),
            table_keys: table_keys.clone(),
            out_of_order: out_of_order.clone(),
            ..Container::default()
        };
        for (_, item) in &mut copy.body {
            *item = self.copy(*item)?;
        }
        table.container = add(&mut self.containers, copy);
        Ok(self.add_table(table))
    }

    /// `Container._validate_table_candidate`.
    pub(super) fn check_candidate(&self, current: usize, candidate: usize) -> Done<()> {
        let (current, candidate) = (self.table(current)?, self.table(candidate)?);
        for &(key, item) in &self.container(candidate.container)?.body {
            let Some(key) = key else { continue };
            let key = self.key(key)?;
            let Some(entry) = self.entry(current.container, &key.text)? else {
                continue;
            };
            for place in entry.places() {
                let (_, existing) = self.at(current.container, place)?;
                self.check_pair(existing, item, key.is_dotted)?;
            }
        }
        Ok(())
    }

    fn check_pair(&self, existing: Item<'a>, item: Item<'a>, is_dotted: bool) -> Done<()> {
        match (existing, item) {
            (Item::Table(existing), Item::Table(new)) => {
                let is_super = self.table(existing)?.is_super;
                if !is_super && (is_dotted || !self.table(new)?.is_super) {
                    return Err(NotMine);
                }
                self.check_candidate(existing, new)
            }
            (Item::Aot(_), Item::Table(_) | Item::Aot(_)) | (Item::Table(_), Item::Aot(_)) => {
                if is_dotted {
                    Err(NotMine)
                } else {
                    Ok(())
                }
            }
            (Item::Table(_) | Item::Aot(_), _) | (_, Item::Table(_) | Item::Aot(_)) => Err(NotMine),
            _ => {
                if is_dotted {
                    Err(NotMine)
                } else {
                    Ok(())
                }
            }
        }
    }
}
