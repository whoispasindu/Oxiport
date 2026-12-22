//! The metadata of all regions, converted from the Python objects of the package.
//!
//! Programs can swap the dictionaries that hold the metadata, as the original's own tests do. Every call checks that
//! they are still the ones that were converted, and starts again if not.

mod formats;
mod region;
mod state;

pub use formats::{Format, alternate_formats, apply};
pub use region::{Desc, Kind, Region};
pub use state::{State, forget};
