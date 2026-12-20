use std::collections::HashMap;

use pyo3::exceptions::{PyException, PyMemoryError, PyRecursionError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

const PAGE_SIZE: u64 = 8_192;
const PAGE_SIZE_USIZE: usize = 8_192;
const MAX_PAGES: usize = 1024;

/// Error returned when Rust declines an input or must propagate a non-`Exception` Python error.
#[derive(Debug)]
pub enum Stop {
    /// Decline processing so Python can run the original implementation.
    Declined,
    /// Propagate an error that a second run must not repeat: `KeyboardInterrupt`, `MemoryError`,
    /// `RecursionError` and the like.
    Raise(PyErr),
}

/// Result alias using [`Stop`] as the error type.
pub type Result<T> = std::result::Result<T, Stop>;

impl From<PyErr> for Stop {
    fn from(err: PyErr) -> Self {
        Python::attach(|py| {
            if err.is_instance_of::<PyException>(py)
                && !err.is_instance_of::<PyMemoryError>(py)
                && !err.is_instance_of::<PyRecursionError>(py)
            {
                Stop::Declined
            } else {
                Stop::Raise(err)
            }
        })
    }
}

/// A cursor over a Python binary file that behaves like the file's own seek/read/tell.
pub struct Source<'py> {
    file: Bound<'py, PyAny>,
    position: i64,
    size: Option<i64>,
    pages: HashMap<u64, Bound<'py, PyBytes>>,
    last_page: Option<(u64, Bound<'py, PyBytes>)>,
}

impl<'py> Source<'py> {
    /// Wrap a Python binary file positioned at `position`.
    pub fn new(file: Bound<'py, PyAny>, position: i64) -> Self {
        Self {
            file,
            position,
            size: None,
            pages: HashMap::new(),
            last_page: None,
        }
    }

    /// Move the cursor to `position`, declining negative positions.
    pub fn seek(&mut self, position: i64) -> Result<()> {
        if position < 0 {
            return Err(Stop::Declined);
        }
        self.position = position;
        Ok(())
    }

    /// Return the current cursor position.
    pub fn tell(&self) -> i64 {
        self.position
    }

    /// Read up to `count` bytes from the current cursor position.
    pub fn read(&mut self, count: usize) -> Result<Vec<u8>> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut cursor = u64::try_from(self.position).map_err(|_| Stop::Declined)?;
        let mut remaining = count;
        let mut out = Vec::with_capacity(count.min(PAGE_SIZE_USIZE));

        while remaining > 0 {
            let page_index = cursor / PAGE_SIZE;
            let offset = usize::try_from(cursor % PAGE_SIZE).map_err(|_| Stop::Declined)?;
            let page = self.fetch_page(page_index)?;
            let data = page.as_bytes();
            let Some(avail) = data.get(offset..) else {
                break;
            };
            if avail.is_empty() {
                break;
            }
            let take = remaining.min(avail.len());
            let Some(src) = avail.get(..take) else {
                break;
            };
            out.extend_from_slice(src);
            remaining -= take;
            cursor = cursor
                .checked_add(u64::try_from(take).map_err(|_| Stop::Declined)?)
                .ok_or(Stop::Declined)?;
            if data.len() < PAGE_SIZE_USIZE && take == avail.len() {
                break;
            }
        }

        self.position = i64::try_from(cursor).map_err(|_| Stop::Declined)?;
        Ok(out)
    }

    /// Read up to `N` bytes into a zero-padded stack array without allocating.
    pub fn read_array<const N: usize>(&mut self) -> Result<([u8; N], usize)> {
        let mut out = [0u8; N];
        if N == 0 {
            return Ok((out, 0));
        }
        let mut cursor = u64::try_from(self.position).map_err(|_| Stop::Declined)?;
        if let Some(fast) = self.try_read_last_page::<N>(cursor) {
            let new_pos = cursor
                .checked_add(u64::try_from(N).map_err(|_| Stop::Declined)?)
                .ok_or(Stop::Declined)?;
            self.position = i64::try_from(new_pos).map_err(|_| Stop::Declined)?;
            return Ok((fast, N));
        }

        let mut filled = 0usize;
        while filled < N {
            let page_index = cursor / PAGE_SIZE;
            let offset = usize::try_from(cursor % PAGE_SIZE).map_err(|_| Stop::Declined)?;
            let page = self.fetch_page(page_index)?;
            let data = page.as_bytes();
            let Some(avail) = data.get(offset..) else {
                break;
            };
            if avail.is_empty() {
                break;
            }
            let take = (N - filled).min(avail.len());
            let Some(end) = filled.checked_add(take) else {
                break;
            };
            let (Some(src), Some(dst)) = (avail.get(..take), out.get_mut(filled..end)) else {
                break;
            };
            dst.copy_from_slice(src);
            filled = end;
            cursor = cursor
                .checked_add(u64::try_from(take).map_err(|_| Stop::Declined)?)
                .ok_or(Stop::Declined)?;
            if data.len() < PAGE_SIZE_USIZE && take == avail.len() {
                break;
            }
        }

        self.position = i64::try_from(cursor).map_err(|_| Stop::Declined)?;
        Ok((out, filled))
    }

    /// Read up to `count` bytes directly from the underlying Python file.
    pub fn read_bytes(&mut self, count: u64) -> Result<Bound<'py, PyBytes>> {
        let start = u64::try_from(self.position).map_err(|_| Stop::Declined)?;
        let py = self.file.py();
        if count == 0 {
            return Ok(PyBytes::new(py, &[]));
        }
        self.file
            .call_method1(intern!(py, "seek"), (self.position,))?;
        let data: Bound<'py, PyBytes> = self
            .file
            .call_method1(intern!(py, "read"), (count,))?
            .cast_into()
            .map_err(|_| Stop::Declined)?;
        let got = u64::try_from(data.as_bytes().len()).map_err(|_| Stop::Declined)?;
        if got > 0 {
            let new_pos = start.checked_add(got).ok_or(Stop::Declined)?;
            self.position = i64::try_from(new_pos).map_err(|_| Stop::Declined)?;
        }
        Ok(data)
    }

    /// Return bytes before the first NUL within `count` bytes while advancing as `read(count)` does.
    pub fn read_until_nul(&mut self, count: u64) -> Result<Vec<u8>> {
        let start = u64::try_from(self.position).map_err(|_| Stop::Declined)?;
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cursor = start;
        let mut remaining = count;
        let mut found_nul = false;

        while remaining > 0 {
            let page_index = cursor / PAGE_SIZE;
            let offset = usize::try_from(cursor % PAGE_SIZE).map_err(|_| Stop::Declined)?;
            let page = self.fetch_page(page_index)?;
            let data = page.as_bytes();
            let Some(avail) = data.get(offset..) else {
                break;
            };
            if avail.is_empty() {
                break;
            }
            let avail_len = u64::try_from(avail.len()).map_err(|_| Stop::Declined)?;
            let take_u64 = remaining.min(avail_len);
            let take = usize::try_from(take_u64).map_err(|_| Stop::Declined)?;
            let Some(src) = avail.get(..take) else {
                break;
            };
            if let Some(nul_pos) = src.iter().position(|&b| b == 0) {
                if let Some(before) = src.get(..nul_pos) {
                    out.extend_from_slice(before);
                }
                found_nul = true;
                break;
            }
            out.extend_from_slice(src);
            cursor = cursor.checked_add(take_u64).ok_or(Stop::Declined)?;
            remaining -= take_u64;
            if data.len() < PAGE_SIZE_USIZE && take == avail.len() {
                break;
            }
        }

        let new_pos = if remaining == 0 && !found_nul {
            cursor
        } else {
            let size = u64::try_from(self.file_size()?).map_err(|_| Stop::Declined)?;
            compute_next_cursor(start, count, size)
        };
        self.position = i64::try_from(new_pos).map_err(|_| Stop::Declined)?;
        Ok(out)
    }

    /// Synchronize the underlying Python file cursor to the current position.
    pub fn finish(&mut self) -> Result<()> {
        let py = self.file.py();
        self.file
            .call_method1(intern!(py, "seek"), (self.position,))?;
        Ok(())
    }

    fn try_read_last_page<const N: usize>(&self, pos: u64) -> Option<[u8; N]> {
        let (cached, page) = self.last_page.as_ref()?;
        if *cached != pos / PAGE_SIZE {
            return None;
        }
        let offset = usize::try_from(pos % PAGE_SIZE).ok()?;
        let end = offset.checked_add(N)?;
        let src = page.as_bytes().get(offset..end)?;
        src.try_into().ok()
    }

    fn fetch_page(&mut self, page_index: u64) -> Result<Bound<'py, PyBytes>> {
        if let Some((cached, page)) = &self.last_page
            && *cached == page_index
        {
            return Ok(page.clone());
        }
        if let Some(page) = self.pages.get(&page_index) {
            let cloned = page.clone();
            self.last_page = Some((page_index, cloned.clone()));
            return Ok(cloned);
        }
        let page_start = page_index.checked_mul(PAGE_SIZE).ok_or(Stop::Declined)?;
        let page_start_i64 = i64::try_from(page_start).map_err(|_| Stop::Declined)?;
        let py = self.file.py();
        py.check_signals()?;
        self.file
            .call_method1(intern!(py, "seek"), (page_start_i64,))?;
        let page: Bound<'py, PyBytes> = self
            .file
            .call_method1(intern!(py, "read"), (PAGE_SIZE_USIZE,))?
            .cast_into()
            .map_err(|_| Stop::Declined)?;
        if self.pages.len() >= MAX_PAGES {
            self.pages.clear();
        }
        self.pages.insert(page_index, page.clone());
        self.last_page = Some((page_index, page.clone()));
        Ok(page)
    }

    fn file_size(&mut self) -> Result<i64> {
        if let Some(size) = self.size {
            return Ok(size);
        }
        let py = self.file.py();
        let size = self
            .file
            .call_method1(intern!(py, "seek"), (0i64, 2i32))?
            .extract::<i64>()?;
        if size < 0 {
            return Err(Stop::Declined);
        }
        self.size = Some(size);
        Ok(size)
    }
}

fn compute_next_cursor(start: u64, count: u64, size: u64) -> u64 {
    if start >= size {
        start
    } else {
        start.checked_add(count).map_or(size, |end| end.min(size))
    }
}

#[cfg(test)]
mod tests {
    use super::compute_next_cursor;

    #[test]
    fn cursor_rule_handles_bounds_and_overflow() {
        assert_eq!(compute_next_cursor(10, 20, 100), 30);
        assert_eq!(compute_next_cursor(10, 4_000_000_000, 100), 100);
        assert_eq!(compute_next_cursor(10, u64::MAX, 100), 100);
        assert_eq!(compute_next_cursor(100, 20, 100), 100);
        assert_eq!(compute_next_cursor(150, 20, 100), 150);
        assert_eq!(compute_next_cursor(150, u64::MAX, 100), 150);
    }
}
