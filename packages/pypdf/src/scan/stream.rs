//! Chunked reader over an exact `io.BytesIO` without copying the full stream.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::scan::Scan;
use crate::stop::{Found, Stop, Watch};

const MAX_CHUNK: usize = 1 << 20;

fn seek_relative(stream: &Bound<'_, PyAny>, offset: isize) -> Found<()> {
    if offset == 0 {
        return Ok(());
    }
    let py = stream.py();
    stream.call_method1(intern!(py, "seek"), (offset, 1i32))?;
    Ok(())
}

fn rewind(stream: &Bound<'_, PyAny>, read_total: usize) -> Found<()> {
    if read_total == 0 {
        return Ok(());
    }
    let delta = isize::try_from(read_total).map_err(|_| Stop::NotMine)?;
    seek_relative(stream, -delta)
}

fn read_chunk<'py>(stream: &Bound<'py, PyAny>, size: usize) -> Found<Bound<'py, PyBytes>> {
    let py = stream.py();
    let obj = stream
        .call_method1(intern!(py, "read"), (size,))
        .map_err(|_| Stop::NotMine)?;
    if !obj.is_exact_instance_of::<PyBytes>() {
        return Err(Stop::NotMine);
    }
    obj.cast_into::<PyBytes>().map_err(|_| Stop::NotMine)
}

fn finish_scan<T>(
    stream: &Bound<'_, PyAny>,
    total_read: usize,
    outcome: Scan<T>,
) -> Found<Option<T>> {
    match outcome {
        Scan::Done(value, used) => {
            let back = total_read.checked_sub(used).ok_or(Stop::NotMine)?;
            rewind(stream, back)?;
            Ok(Some(value))
        }
        Scan::NotMine => {
            rewind(stream, total_read)?;
            Err(Stop::NotMine)
        }
        Scan::NeedMore => Ok(None),
    }
}

/// Scans an exact `io.BytesIO` in growing chunks, restoring position when declining.
pub fn scan_bytes_io<T, F>(
    stream: &Bound<'_, PyAny>,
    bytes_io: &Py<PyAny>,
    initial_chunk: usize,
    mut scan: F,
) -> Found<T>
where
    F: FnMut(&[u8], bool) -> Scan<T>,
{
    if !stream.get_type().is(bytes_io) {
        return Err(Stop::NotMine);
    }
    let first = read_chunk(stream, initial_chunk)?;
    let first_bytes = first.as_bytes();
    let first_len = first_bytes.len();
    let first_eof = first_len < initial_chunk;
    if let Some(value) = finish_scan(stream, first_len, scan(first_bytes, first_eof))? {
        return Ok(value);
    }
    if first_eof {
        rewind(stream, first_len)?;
        return Err(Stop::NotMine);
    }
    let mut buf = first_bytes.to_vec();
    let mut chunk_size = (initial_chunk << 1).min(MAX_CHUNK);
    let mut watch = Watch::default();
    loop {
        if let Err(err) = watch.step() {
            let _ = rewind(stream, buf.len());
            return Err(Stop::Raised(err));
        }
        let next = match read_chunk(stream, chunk_size) {
            Ok(bytes) => bytes,
            Err(stop) => {
                let _ = rewind(stream, buf.len());
                return Err(stop);
            }
        };
        let next_bytes = next.as_bytes();
        let is_eof = next_bytes.len() < chunk_size;
        buf.extend_from_slice(next_bytes);
        if let Some(value) = finish_scan(stream, buf.len(), scan(&buf, is_eof))? {
            return Ok(value);
        }
        if is_eof {
            rewind(stream, buf.len())?;
            return Err(Stop::NotMine);
        }
        chunk_size = (chunk_size << 1).min(MAX_CHUNK);
    }
}
