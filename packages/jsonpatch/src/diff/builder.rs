//! Diff builder implementing `DiffBuilder` and `_AppendDiffBuilder`.

use std::collections::HashMap;

use crate::diff::Options;
use crate::diff::ids::SameId;
use crate::diff::ops::{FinalOp, LinkId, OpList, PendingOp, execute};
use crate::diff::places::{Locations, PathPart, PlaceId, is_inside, without_item_equals};
use crate::diff::runs;
use crate::diff::tree::{NodeId, Tree, Value};
use crate::stop::{Found, Stop, Watch};

const ST_ADD: usize = 0;
const ST_REMOVE: usize = 1;

struct Builder<'a, 'w> {
    tree: &'a Tree,
    options: Options,
    watch: &'w mut Watch,
    ops: OpList,
    index_storage: [HashMap<SameId, Vec<LinkId>>; 2],
    remove_tests: HashMap<LinkId, LinkId>,
    locations: Locations,
}

impl<'a, 'w> Builder<'a, 'w> {
    fn new(tree: &'a Tree, options: Options, watch: &'w mut Watch) -> Self {
        Self {
            tree,
            options,
            watch,
            ops: OpList::default(),
            index_storage: [HashMap::new(), HashMap::new()],
            remove_tests: HashMap::new(),
            locations: Locations::default(),
        }
    }

    fn store_index(&mut self, value: NodeId, link: LinkId, slot: usize) -> Found<()> {
        if self.options.optimization {
            let key = self.tree.same_id(value)?;
            let map = self.index_storage.get_mut(slot).ok_or(Stop::NotMine)?;
            map.entry(key).or_default().push(link);
        }
        Ok(())
    }

    fn take_index(&mut self, value: NodeId, slot: usize) -> Found<Option<LinkId>> {
        if !self.options.optimization {
            return Ok(None);
        }
        let key = self.tree.same_id(value)?;
        let map = self.index_storage.get_mut(slot).ok_or(Stop::NotMine)?;
        Ok(map.get_mut(&key).and_then(Vec::pop))
    }

    fn insert_test(&mut self, place: PlaceId, value: NodeId) -> Found<Option<LinkId>> {
        if self.options.tests {
            Ok(Some(
                self.ops.insert(PendingOp::Test { path: place, value })?,
            ))
        } else {
            Ok(None)
        }
    }

    fn with_key(
        &mut self,
        path: &mut Vec<PathPart>,
        key: Option<PathPart>,
        work: impl FnOnce(&mut Self, &mut Vec<PathPart>) -> Found<()>,
    ) -> Found<()> {
        if let Some(part) = key {
            path.push(part);
        }
        let result = work(self, path);
        if key.is_some() {
            path.pop();
        }
        result
    }

    fn item_added(&mut self, path: &mut Vec<PathPart>, key: PathPart, item: NodeId) -> Found<()> {
        self.watch.step()?;
        path.push(key);
        if let Some(link) = self.take_index(item, ST_REMOVE)? {
            let Some(PendingOp::Remove { path: removed }) = self.ops.get(link) else {
                return Err(Stop::NotMine);
            };
            let removed = *removed;
            let source = self.locations.parts(removed)?;
            if !is_inside(path, &source) {
                if let Some(test_link) = self.remove_tests.remove(&link) {
                    self.ops.remove(test_link)?;
                }
                self.ops.remove(link)?;
                let same_pos = source == *path;
                path.pop();
                if same_pos {
                    self.locations.set_present(removed, true)?;
                } else {
                    let dest = self.locations.new_location(path, key)?;
                    self.ops.insert(PendingOp::Move {
                        from: removed,
                        path: dest,
                    })?;
                }
                return Ok(());
            }
        }
        path.pop();
        let dest = self.locations.new_location(path, key)?;
        let new_link = self.ops.insert(PendingOp::Add {
            path: dest,
            value: item,
        })?;
        self.store_index(item, new_link, ST_ADD)
    }

    fn item_removed(&mut self, path: &mut Vec<PathPart>, key: PathPart, item: NodeId) -> Found<()> {
        self.watch.step()?;
        path.push(key);
        let location = self.locations.location(path)?;
        if let Some(link) = self.take_index(item, ST_ADD)? {
            let Some(PendingOp::Add {
                path: added_loc, ..
            }) = self.ops.get(link)
            else {
                return Err(Stop::NotMine);
            };
            let added_loc = *added_loc;
            let added = self.locations.parts(added_loc)?;
            self.ops.remove(link)?;
            let stays = without_item_equals(path, &added);
            path.pop();
            if stays {
                self.locations.set_present(added_loc, false)?;
            } else {
                self.locations.set_present(location, false)?;
                self.ops.insert(PendingOp::Move {
                    from: location,
                    path: added_loc,
                })?;
            }
            return Ok(());
        }
        path.pop();
        let test_link = self.insert_test(location, item)?;
        self.locations.set_present(location, false)?;
        let new_link = self.ops.insert(PendingOp::Remove { path: location })?;
        if let Some(t) = test_link {
            self.remove_tests.insert(new_link, t);
        }
        self.store_index(item, new_link, ST_REMOVE)
    }

    fn append_suffix(&self, old_item: NodeId, item: NodeId) -> Found<Option<String>> {
        let (Value::Str(old_id), Value::Str(new_id)) =
            (self.tree.value(old_item)?, self.tree.value(item)?)
        else {
            return Ok(None);
        };
        let (old_s, new_s) = (self.tree.string(*old_id)?, self.tree.string(*new_id)?);
        Ok(new_s
            .strip_prefix(old_s)
            .filter(|suffix| !suffix.is_empty())
            .map(str::to_owned))
    }

    fn item_replaced(
        &mut self,
        path: &mut Vec<PathPart>,
        key: Option<PathPart>,
        item: NodeId,
        old_item: NodeId,
    ) -> Found<()> {
        self.watch.step()?;
        let not_root = !path.is_empty() || key.is_some();
        if let Some(k) = key {
            path.push(k);
        }
        let location = self.locations.location(path)?;
        if key.is_some() {
            path.pop();
        }
        self.insert_test(location, old_item)?;
        if self.options.append
            && not_root
            && let Some(suffix) = self.append_suffix(old_item, item)?
        {
            self.ops.insert(PendingOp::Append {
                path: location,
                suffix,
            })?;
            return Ok(());
        }
        self.ops.insert(PendingOp::Replace {
            path: location,
            value: item,
        })?;
        Ok(())
    }

    fn compare_dicts(&mut self, path: &mut Vec<PathPart>, src: NodeId, dst: NodeId) -> Found<()> {
        let tree = self.tree;
        let (Value::Dict(src_dict), Value::Dict(dst_dict)) = (tree.value(src)?, tree.value(dst)?)
        else {
            return Err(Stop::NotMine);
        };
        for &(key, src_val) in &src_dict.entries {
            if dst_dict.get(key).is_none() {
                self.item_removed(path, PathPart::Key(key), src_val)?;
            }
        }
        for &(key, dst_val) in &dst_dict.entries {
            if src_dict.get(key).is_none() {
                self.item_added(path, PathPart::Key(key), dst_val)?;
            }
        }
        for &(key, src_val) in &src_dict.entries {
            if let Some(dst_val) = dst_dict.get(key) {
                self.compare_values(path, Some(PathPart::Key(key)), src_val, dst_val)?;
            }
        }
        Ok(())
    }

    fn compare_list_pair(
        &mut self,
        path: &mut Vec<PathPart>,
        key: usize,
        old: NodeId,
        new: NodeId,
    ) -> Found<()> {
        let tree = self.tree;
        match (tree.value(old)?, tree.value(new)?) {
            (Value::Dict(_), Value::Dict(_)) => {
                self.with_key(path, Some(PathPart::Index(key)), |b, p| {
                    b.compare_dicts(p, old, new)
                })
            }
            (Value::List(_), Value::List(_)) => {
                self.with_key(path, Some(PathPart::Index(key)), |b, p| {
                    b.compare_lists(p, old, new)
                })
            }
            _ if tree.same_id(old)? == tree.same_id(new)? => Ok(()),
            _ => {
                self.item_removed(path, PathPart::Index(key), old)?;
                self.item_added(path, PathPart::Index(key), new)
            }
        }
    }

    fn compare_lists(&mut self, path: &mut Vec<PathPart>, src: NodeId, dst: NodeId) -> Found<()> {
        let tree = self.tree;
        let (Value::List(src_items), Value::List(dst_items)) = (tree.value(src)?, tree.value(dst)?)
        else {
            return Err(Stop::NotMine);
        };
        let runs = runs::differing_runs(tree, src_items, dst_items, self.watch)?;
        for (i1, i2, j1, j2) in runs {
            let paired = (i2 - i1).min(j2 - j1);
            for offset in 0..paired {
                let old = *src_items.get(i1 + offset).ok_or(Stop::NotMine)?;
                let new = *dst_items.get(j1 + offset).ok_or(Stop::NotMine)?;
                self.compare_list_pair(path, j1 + offset, old, new)?;
            }
            for &old in src_items.get(i1 + paired..i2).unwrap_or_default() {
                self.item_removed(path, PathPart::Index(j1 + paired), old)?;
            }
            for (offset, &new) in dst_items
                .get(j1 + paired..j2)
                .unwrap_or_default()
                .iter()
                .enumerate()
            {
                self.item_added(path, PathPart::Index(j1 + paired + offset), new)?;
            }
        }
        Ok(())
    }

    fn compare_values(
        &mut self,
        path: &mut Vec<PathPart>,
        key: Option<PathPart>,
        src: NodeId,
        dst: NodeId,
    ) -> Found<()> {
        let tree = self.tree;
        match (tree.value(src)?, tree.value(dst)?) {
            (Value::Dict(_), Value::Dict(_)) => {
                self.with_key(path, key, |b, p| b.compare_dicts(p, src, dst))
            }
            (Value::List(_), Value::List(_)) => {
                self.with_key(path, key, |b, p| b.compare_lists(p, src, dst))
            }
            _ if tree.same_id(src)? == tree.same_id(dst)? => Ok(()),
            _ => self.item_replaced(path, key, dst, src),
        }
    }
}

/// Runs the diff builder on `src` and `dst` and returns finalized operations.
pub fn build(
    tree: &Tree,
    src: NodeId,
    dst: NodeId,
    options: Options,
    watch: &mut Watch,
) -> Found<Vec<FinalOp>> {
    let mut builder = Builder::new(tree, options, watch);
    let mut path = Vec::new();
    builder.compare_values(&mut path, None, src, dst)?;
    execute(
        &builder.ops,
        &mut builder.locations,
        builder.tree,
        builder.watch,
    )
}
