//! Trie of stable locations and tracked array state for a diff.

use std::collections::HashMap;

use crate::diff::arrays::{ArrayId, ArrayItems, ItemId};
use crate::diff::tree::{StrId, Tree};
use crate::pointer::{self, Segment};
use crate::stop::{Found, Stop};

/// Identifier for a location in the location trie.
pub type PlaceId = u32;

/// The empty root location `()`.
const ROOT: PlaceId = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Key(StrId),
    Item(ArrayId, ItemId),
}

/// One step in a current path with concrete array indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPart {
    Key(StrId),
    Index(usize),
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    parent: PlaceId,
    part: Part,
}

/// Deduplicated trie of locations together with the tracked arrays at each location.
#[derive(Debug)]
pub struct Locations {
    entries: Vec<Option<Entry>>,
    children: HashMap<(PlaceId, Part), PlaceId>,
    arrays: Vec<ArrayItems>,
    arrays_by_place: HashMap<PlaceId, ArrayId>,
}

impl Default for Locations {
    fn default() -> Self {
        Self {
            entries: vec![None],
            children: HashMap::new(),
            arrays: Vec::new(),
            arrays_by_place: HashMap::new(),
        }
    }
}

impl Locations {
    fn child(&mut self, parent: PlaceId, part: Part) -> Found<PlaceId> {
        if let Some(&id) = self.children.get(&(parent, part)) {
            return Ok(id);
        }
        let id = u32::try_from(self.entries.len()).map_err(|_| Stop::NotMine)?;
        self.entries.push(Some(Entry { parent, part }));
        self.children.insert((parent, part), id);
        Ok(id)
    }

    fn array_id(&mut self, place: PlaceId) -> Found<ArrayId> {
        if let Some(&id) = self.arrays_by_place.get(&place) {
            return Ok(id);
        }
        let id = u32::try_from(self.arrays.len()).map_err(|_| Stop::NotMine)?;
        self.arrays.push(ArrayItems::default());
        self.arrays_by_place.insert(place, id);
        Ok(id)
    }

    /// Resolves current path parts into their stable location id.
    pub fn location(&mut self, parts: &[PathPart]) -> Found<PlaceId> {
        let mut loc = ROOT;
        for &part in parts {
            let step = match part {
                PathPart::Key(key) => Part::Key(key),
                PathPart::Index(idx) => {
                    let array_id = self.array_id(loc)?;
                    let item = self
                        .arrays
                        .get_mut(array_id as usize)
                        .ok_or(Stop::NotMine)?
                        .at(idx)?;
                    Part::Item(array_id, item)
                }
            };
            loc = self.child(loc, step)?;
        }
        Ok(loc)
    }

    /// Creates the stable location of a newly inserted item at `(path, key)`.
    pub fn new_location(&mut self, path: &[PathPart], key: PathPart) -> Found<PlaceId> {
        let loc = self.location(path)?;
        let step = match key {
            PathPart::Key(k) => Part::Key(k),
            PathPart::Index(idx) => {
                let array_id = self.array_id(loc)?;
                let item = self
                    .arrays
                    .get_mut(array_id as usize)
                    .ok_or(Stop::NotMine)?
                    .insert(idx)?;
                Part::Item(array_id, item)
            }
        };
        self.child(loc, step)
    }

    /// Marks the trailing array item of `place` present or absent.
    pub fn set_present(&mut self, place: PlaceId, present: bool) -> Found<()> {
        let last = self
            .entries
            .get(place as usize)
            .and_then(|entry| entry.map(|e| e.part));
        if let Some(Part::Item(array_id, item_id)) = last {
            let array = self
                .arrays
                .get_mut(array_id as usize)
                .ok_or(Stop::NotMine)?;
            if present {
                array.add(item_id)?;
            } else {
                array.remove(item_id)?;
            }
        }
        Ok(())
    }

    /// Resets all tracked arrays to their initial source-document items.
    pub fn reset_arrays(&mut self) -> Found<()> {
        for array in &mut self.arrays {
            array.reset()?;
        }
        Ok(())
    }

    /// Resolves `place` into current path parts using current array indices.
    pub fn parts(&self, mut place: PlaceId) -> Found<Vec<PathPart>> {
        let mut raw = Vec::new();
        while place != ROOT {
            let entry = self
                .entries
                .get(place as usize)
                .and_then(|e| *e)
                .ok_or(Stop::NotMine)?;
            raw.push(entry.part);
            place = entry.parent;
        }
        raw.reverse();
        let mut out = Vec::with_capacity(raw.len());
        for part in raw {
            match part {
                Part::Key(key) => out.push(PathPart::Key(key)),
                Part::Item(array_id, item_id) => {
                    let array = self.arrays.get(array_id as usize).ok_or(Stop::NotMine)?;
                    out.push(PathPart::Index(array.index(item_id)?));
                }
            }
        }
        Ok(out)
    }
}

/// Returns whether `parts` is strictly inside `container`.
pub fn is_inside(parts: &[PathPart], container: &[PathPart]) -> bool {
    parts.len() > container.len() && parts.starts_with(container)
}

/// Checks whether `_without_item(source, added) == added`.
pub fn without_item_equals(source: &[PathPart], added: &[PathPart]) -> bool {
    let Some((&last, prefix)) = added.split_last() else {
        return source == added;
    };
    let depth = prefix.len();
    if let PathPart::Index(loc_idx) = last
        && is_inside(source, prefix)
        && let Some(&PathPart::Index(src_idx)) = source.get(depth)
        && src_idx > loc_idx
    {
        let mut shifted = source.to_vec();
        if let Some(slot) = shifted.get_mut(depth) {
            *slot = PathPart::Index(src_idx - 1);
        }
        return shifted == added;
    }
    source == added
}

/// Formats concrete path parts as an RFC 6901 JSON Pointer string.
pub fn format_path(parts: &[PathPart], tree: &Tree) -> Found<String> {
    let mut segments = Vec::with_capacity(parts.len());
    for &part in parts {
        match part {
            PathPart::Key(key) => segments.push(Segment::Key(tree.string(key)?)),
            PathPart::Index(idx) => segments.push(Segment::Index(idx)),
        }
    }
    Ok(pointer::join(&segments))
}
