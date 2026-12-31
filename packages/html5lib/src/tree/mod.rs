//! Arena-based tree builder mirroring `treebuilders/etree.py` and `base.py`.

mod builder;
mod formatting;
mod node;

pub use builder::{ScopeTarget, ScopeVariant, Tree};
pub use node::{Node, NodeId, NodeKind, attrs_equal};
