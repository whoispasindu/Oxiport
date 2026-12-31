//! Native paths for oxiport_h11.

use pyo3::prelude::*;

mod body;
mod checks;
mod connection;
mod events;
mod framing;
mod grammar;
mod guard;
mod headers;
mod home;
mod library;
mod names;
mod objects;
mod receive;
mod send;
mod state;
mod stop;

#[pymodule]
mod _core {
    #[pymodule_export]
    use crate::home::is_home;
    #[pymodule_export]
    use crate::library::Library;
}
