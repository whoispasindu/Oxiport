//! The Python classes and functions that the Rust code makes, compares and calls.

use pyo3::prelude::*;
use pyo3::types::PyDict;

macro_rules! objects {
    ($($field:ident = $name:literal,)*) => {
        /// The objects by name, as `_fast.py` gives them.
        #[pyclass(frozen, module = "oxiport_openpyxl._core")]
        #[derive(Debug)]
        pub struct Types {
            $(pub $field: Py<PyAny>,)*
        }

        #[pymethods]
        impl Types {
            #[new]
            fn new(objects: &Bound<'_, PyDict>) -> PyResult<Self> {
                Ok(Self {
                    $($field: objects.as_any().get_item($name)?.unbind(),)*
                })
            }
        }
    };
}

objects! {
    cell = "Cell",
    merged_cell = "MergedCell",
    read_only_cell = "ReadOnlyCell",
    empty_cell = "EMPTY_CELL",
    style_array = "StyleArray",
    new_array = "new_array",
    new_object = "new_object",
    element = "Element",
    datetime = "datetime",
    date = "date",
    time = "time",
    timedelta = "timedelta",
    to_excel = "to_excel",
    from_iso8601 = "from_ISO8601",
    from_excel = "from_excel",
    windows_epoch = "WINDOWS_EPOCH",
    mac_epoch = "MAC_EPOCH",
    write_only_cell = "WriteOnlyCell",
}
