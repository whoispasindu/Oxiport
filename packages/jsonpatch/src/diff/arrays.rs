//! Stable tracking of array items across insertions, removals, and moves.

use crate::stop::{Found, Stop};

/// How far apart labels of items inserted one after another are.
const STEP: i128 = 1 << 16;
/// How far apart labels are initially and after relabeling.
const GAP: i128 = 1 << 32;

/// Identifies one tracked array inside a diff.
pub type ArrayId = u32;
/// Identifies one item inside an `ArrayItems`.
pub type ItemId = u32;

#[derive(Debug, Clone, Copy)]
struct ItemData {
    label: i128,
    initial: bool,
}

/// Tracks all items an array has during a diff, ordered by numeric labels.
#[derive(Debug, Default)]
pub struct ArrayItems {
    storage: Vec<ItemData>,
    items: Vec<ItemId>,
    labels: Vec<i128>,
    present: Vec<ItemId>,
    present_labels: Vec<i128>,
}

impl ArrayItems {
    /// Returns the current index of `item`, or where it would be if present.
    pub fn index(&self, item: ItemId) -> Found<usize> {
        let label = self.storage.get(item as usize).ok_or(Stop::NotMine)?.label;
        Ok(self.present_labels.partition_point(|&v| v < label))
    }

    /// Returns the item at `index`, creating initial items on demand.
    pub fn at(&mut self, index: usize) -> Found<ItemId> {
        while self.present.len() <= index {
            let label = self.labels.last().map_or(0, |&last| last + GAP);
            let id = u32::try_from(self.storage.len()).map_err(|_| Stop::NotMine)?;
            self.storage.push(ItemData {
                label,
                initial: true,
            });
            self.items.push(id);
            self.labels.push(label);
            self.present.push(id);
            self.present_labels.push(label);
        }
        self.present.get(index).copied().ok_or(Stop::NotMine)
    }

    fn label_for_position(&mut self, position: usize) -> Found<i128> {
        if self.labels.is_empty() {
            return Ok(0);
        }
        if position == 0 {
            let first = *self.labels.first().ok_or(Stop::NotMine)?;
            return Ok(first - GAP);
        }
        if position == self.labels.len() {
            let last = *self.labels.last().ok_or(Stop::NotMine)?;
            return Ok(last + GAP);
        }
        let mut low = *self.labels.get(position - 1).ok_or(Stop::NotMine)?;
        let mut high = *self.labels.get(position).ok_or(Stop::NotMine)?;
        if high - low < 2 {
            self.relabel()?;
            low = *self.labels.get(position - 1).ok_or(Stop::NotMine)?;
            high = *self.labels.get(position).ok_or(Stop::NotMine)?;
        }
        Ok(low + STEP.min((high - low) / 2))
    }

    /// Inserts a new non-initial item at `index` and marks it present.
    pub fn insert(&mut self, index: usize) -> Found<ItemId> {
        let position = if index > 0 {
            let prev = self.at(index - 1)?;
            let prev_label = self.storage.get(prev as usize).ok_or(Stop::NotMine)?.label;
            self.labels.partition_point(|&v| v <= prev_label)
        } else {
            0
        };
        let label = self.label_for_position(position)?;
        let id = u32::try_from(self.storage.len()).map_err(|_| Stop::NotMine)?;
        self.storage.push(ItemData {
            label,
            initial: false,
        });
        self.items.insert(position, id);
        self.labels.insert(position, label);
        self.add(id)?;
        Ok(id)
    }

    fn relabel(&mut self) -> Found<()> {
        self.labels.clear();
        for (i, &id) in self.items.iter().enumerate() {
            let label = (i as i128) * GAP;
            self.labels.push(label);
            self.storage
                .get_mut(id as usize)
                .ok_or(Stop::NotMine)?
                .label = label;
        }
        self.present_labels.clear();
        for &id in &self.present {
            let label = self.storage.get(id as usize).ok_or(Stop::NotMine)?.label;
            self.present_labels.push(label);
        }
        Ok(())
    }

    /// Marks `item` as present in the array.
    pub fn add(&mut self, item: ItemId) -> Found<()> {
        let label = self.storage.get(item as usize).ok_or(Stop::NotMine)?.label;
        let position = self.present_labels.partition_point(|&v| v < label);
        self.present.insert(position, item);
        self.present_labels.insert(position, label);
        Ok(())
    }

    /// Marks `item` as absent from the array.
    pub fn remove(&mut self, item: ItemId) -> Found<()> {
        let label = self.storage.get(item as usize).ok_or(Stop::NotMine)?.label;
        let position = self.present_labels.partition_point(|&v| v < label);
        if self.present.get(position) != Some(&item) {
            return Err(Stop::NotMine);
        }
        self.present.remove(position);
        self.present_labels.remove(position);
        Ok(())
    }

    /// Restores the array to only its initial items from the source document.
    pub fn reset(&mut self) -> Found<()> {
        self.present.clear();
        self.present_labels.clear();
        for &id in &self.items {
            let data = *self.storage.get(id as usize).ok_or(Stop::NotMine)?;
            if data.initial {
                self.present.push(id);
                self.present_labels.push(data.label);
            }
        }
        Ok(())
    }
}
