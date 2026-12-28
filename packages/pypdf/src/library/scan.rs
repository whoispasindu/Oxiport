//! Stream scanner fast paths on `Library`.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::library::Library;
use crate::library::convert::exact_usize;
use crate::scan::stream::scan_bytes_io;
use crate::scan::{comment, string};
use crate::stop::Found;

impl Library {
    pub(super) fn read_string_found<'py>(
        &self,
        stream: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyBytes>> {
        self.guard.check_string(stream.py())?;
        let out = scan_bytes_io(stream, &self.bytes_io, 256, string::scan)?;
        Ok(PyBytes::new(stream.py(), &out))
    }

    pub(super) fn skip_comment_found(&self, stream: &Bound<'_, PyAny>) -> Found<bool> {
        self.guard.check_comment(stream.py())?;
        scan_bytes_io(stream, &self.bytes_io, 128, comment::skip_one)?;
        Ok(true)
    }

    pub(super) fn skip_comments_found(
        &self,
        stream: &Bound<'_, PyAny>,
        limit: &Bound<'_, PyAny>,
    ) -> Found<bool> {
        self.guard.check_comment(stream.py())?;
        let limit = if limit.is_none() {
            None
        } else {
            Some(exact_usize(limit)?)
        };
        scan_bytes_io(stream, &self.bytes_io, 256, |slice, is_eof| {
            comment::skip_many(slice, is_eof, limit)
        })?;
        Ok(true)
    }
}
