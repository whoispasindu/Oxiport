//! Linked list of pending diff operations and replay/finalization logic.

use crate::diff::places::{Locations, PathPart, PlaceId, format_path};
use crate::diff::tree::{NodeId, Tree};
use crate::stop::{Found, Stop, Watch};

/// Index of a node in the doubly-linked list of pending operations.
pub type LinkId = usize;

/// Finalized operation ready to be turned into a Python dict.
#[derive(Debug)]
pub enum FinalOp {
    Add { path: String, value: NodeId },
    Remove { path: String },
    Replace { path: String, value: NodeId },
    Move { from: String, path: String },
    Test { path: String, value: NodeId },
    Append { path: String, suffix: String },
}

/// Operation stored during diff construction using stable location ids.
#[derive(Debug, Clone)]
pub enum PendingOp {
    Add { path: PlaceId, value: NodeId },
    Remove { path: PlaceId },
    Replace { path: PlaceId, value: NodeId },
    Move { from: PlaceId, path: PlaceId },
    Test { path: PlaceId, value: NodeId },
    Append { path: PlaceId, suffix: String },
}

#[derive(Debug)]
struct Link {
    prev: LinkId,
    next: LinkId,
    op: Option<PendingOp>,
}

/// Doubly-linked list of pending operations stored in a `Vec`.
#[derive(Debug)]
pub struct OpList {
    links: Vec<Link>,
}

impl Default for OpList {
    fn default() -> Self {
        Self {
            links: vec![Link {
                prev: 0,
                next: 0,
                op: None,
            }],
        }
    }
}

impl OpList {
    /// Appends `op` to the end of the list and returns its link id.
    pub fn insert(&mut self, op: PendingOp) -> Found<LinkId> {
        let id = self.links.len();
        let last = self.links.first().ok_or(Stop::NotMine)?.prev;
        self.links.push(Link {
            prev: last,
            next: 0,
            op: Some(op),
        });
        self.links.get_mut(last).ok_or(Stop::NotMine)?.next = id;
        self.links.first_mut().ok_or(Stop::NotMine)?.prev = id;
        Ok(id)
    }

    /// Unlinks `id` from the list.
    pub fn remove(&mut self, id: LinkId) -> Found<()> {
        let (prev, next) = {
            let link = self.links.get(id).ok_or(Stop::NotMine)?;
            (link.prev, link.next)
        };
        self.links.get_mut(prev).ok_or(Stop::NotMine)?.next = next;
        self.links.get_mut(next).ok_or(Stop::NotMine)?.prev = prev;
        self.links.get_mut(id).ok_or(Stop::NotMine)?.op = None;
        Ok(())
    }

    /// Returns the operation stored at `id`, if still active.
    pub fn get(&self, id: LinkId) -> Option<&PendingOp> {
        self.links.get(id).and_then(|link| link.op.as_ref())
    }
}

enum ReplayedOp {
    Add {
        path: Vec<PathPart>,
        value: NodeId,
    },
    Remove {
        path: Vec<PathPart>,
    },
    Replace {
        path: Vec<PathPart>,
        value: NodeId,
    },
    Move {
        from: Vec<PathPart>,
        path: Vec<PathPart>,
    },
    Test {
        path: Vec<PathPart>,
        value: NodeId,
    },
    Append {
        path: Vec<PathPart>,
        suffix: String,
    },
}

fn replay_one(op: &PendingOp, locations: &mut Locations) -> Found<ReplayedOp> {
    match op {
        PendingOp::Move { from, path } => {
            let from_parts = locations.parts(*from)?;
            locations.set_present(*from, false)?;
            let path_parts = locations.parts(*path)?;
            locations.set_present(*path, true)?;
            Ok(ReplayedOp::Move {
                from: from_parts,
                path: path_parts,
            })
        }
        PendingOp::Remove { path } => {
            let path_parts = locations.parts(*path)?;
            locations.set_present(*path, false)?;
            Ok(ReplayedOp::Remove { path: path_parts })
        }
        PendingOp::Add { path, value } => {
            let path_parts = locations.parts(*path)?;
            locations.set_present(*path, true)?;
            Ok(ReplayedOp::Add {
                path: path_parts,
                value: *value,
            })
        }
        PendingOp::Replace { path, value } => Ok(ReplayedOp::Replace {
            path: locations.parts(*path)?,
            value: *value,
        }),
        PendingOp::Test { path, value } => Ok(ReplayedOp::Test {
            path: locations.parts(*path)?,
            value: *value,
        }),
        PendingOp::Append { path, suffix } => Ok(ReplayedOp::Append {
            path: locations.parts(*path)?,
            suffix: suffix.clone(),
        }),
    }
}

fn replay(list: &OpList, locations: &mut Locations, watch: &mut Watch) -> Found<Vec<ReplayedOp>> {
    locations.reset_arrays()?;
    let mut ops = Vec::new();
    let mut curr = list.links.first().ok_or(Stop::NotMine)?.next;
    while curr != 0 {
        watch.step()?;
        let link = list.links.get(curr).ok_or(Stop::NotMine)?;
        let op = link.op.as_ref().ok_or(Stop::NotMine)?;
        ops.push(replay_one(op, locations)?);
        curr = link.next;
    }
    Ok(ops)
}

fn finalize_op(op: &ReplayedOp, tree: &Tree) -> Found<FinalOp> {
    Ok(match op {
        ReplayedOp::Add { path, value } => FinalOp::Add {
            path: format_path(path, tree)?,
            value: *value,
        },
        ReplayedOp::Remove { path } => FinalOp::Remove {
            path: format_path(path, tree)?,
        },
        ReplayedOp::Replace { path, value } => FinalOp::Replace {
            path: format_path(path, tree)?,
            value: *value,
        },
        ReplayedOp::Move { from, path } => FinalOp::Move {
            from: format_path(from, tree)?,
            path: format_path(path, tree)?,
        },
        ReplayedOp::Test { path, value } => FinalOp::Test {
            path: format_path(path, tree)?,
            value: *value,
        },
        ReplayedOp::Append { path, suffix } => FinalOp::Append {
            path: format_path(path, tree)?,
            suffix: suffix.clone(),
        },
    })
}

/// Replays operations against arrays, merges adjacent `remove` + `add` pairs, and formats paths.
pub fn execute(
    list: &OpList,
    locations: &mut Locations,
    tree: &Tree,
    watch: &mut Watch,
) -> Found<Vec<FinalOp>> {
    let operations = replay(list, locations, watch)?;
    let mut out = Vec::with_capacity(operations.len());
    let mut i = 0;
    while let Some(first) = operations.get(i) {
        if let (
            ReplayedOp::Remove { path: first_path },
            Some(ReplayedOp::Add {
                path: second_path,
                value,
            }),
        ) = (first, operations.get(i + 1))
            && first_path == second_path
        {
            out.push(FinalOp::Replace {
                path: format_path(second_path, tree)?,
                value: *value,
            });
            i += 2;
            continue;
        }
        out.push(finalize_op(first, tree)?);
        i += 1;
    }
    Ok(out)
}
