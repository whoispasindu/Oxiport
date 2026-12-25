//! A path that is ready to be compared with many patterns.

/// Where the parts of a path start and end. The list is used again for the next path.
#[derive(Debug, Default)]
pub struct Bounds(Vec<(usize, usize)>);

impl Bounds {
    /// Splits a path at its slashes.
    pub fn split<'p>(&'p mut self, text: &'p str) -> Path<'p> {
        self.0.clear();
        let mut start = 0;
        for (at, byte) in text.bytes().enumerate() {
            if byte == b'/' {
                self.0.push((start, at));
                start = at + 1;
            }
        }
        self.0.push((start, text.len()));
        Path {
            text,
            bounds: &self.0,
        }
    }
}

/// A path and its parts.
#[derive(Debug, Clone, Copy)]
pub struct Path<'p> {
    pub text: &'p str,
    bounds: &'p [(usize, usize)],
}

impl<'p> Path<'p> {
    /// The number of the last part. It has no slash behind it.
    pub fn last(&self) -> usize {
        self.bounds.len().saturating_sub(1)
    }

    /// The part with this number.
    pub fn part(&self, number: usize) -> Option<&'p [u8]> {
        let (start, end) = self.bounds.get(number)?;
        self.text.as_bytes().get(*start..*end)
    }

    /// Whether the part with this number has no text.
    pub fn is_empty(&self, number: usize) -> bool {
        self.bounds
            .get(number)
            .is_some_and(|(start, end)| start == end)
    }
}
