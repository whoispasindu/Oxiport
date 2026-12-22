//! The metadata of all regions, converted from the Python objects of the package.
//!
//! Programs can change the metadata, as the original's own tests do. The Python side then calls `forget`, and lists and
//! public dictionaries are compared with what was converted each time they are used.

mod formats;
mod region;
mod state;

pub use formats::{Format, alternate_formats, apply};
pub use region::{Desc, Kind, Region};
pub use state::{State, forget};
