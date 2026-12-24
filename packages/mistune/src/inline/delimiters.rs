//! Indexes of closing delimiters, `_inline/delimiters.py`.

use std::collections::HashMap;

use crate::chars::is_space;
use crate::text::{after, before, byte_at, char_before, find, run};

/// What is known about the closing delimiters of one text.
#[derive(Debug, Default)]
pub struct Delimiters {
    /// Where runs of backticks start, by their length.
    code: Option<HashMap<usize, Vec<usize>>>,
    ends: HashMap<(&'static str, bool), Vec<usize>>,
}

impl Delimiters {
    /// The next run of exactly `size` backticks.
    pub fn code_end(&mut self, src: &str, size: usize, pos: usize) -> Option<usize> {
        if self.code.is_none() {
            let start = find(src, "`", pos)?;
            if run(src, start, |byte| byte == b'`') == size {
                return Some(start);
            }
        }
        let runs = self.code.get_or_insert_with(|| code_runs(src));
        let starts = runs.get(&size)?;
        let index = starts.partition_point(|&start| start < pos);
        starts.get(index).copied()
    }

    /// The next closing marker. `is_formatting` leaves out those that can not end a formatted text.
    pub fn find(
        &mut self,
        src: &str,
        marker: &'static str,
        pos: usize,
        is_formatting: bool,
    ) -> Option<usize> {
        let ends = self
            .ends
            .entry((marker, is_formatting))
            .or_insert_with(|| all_ends(src, marker, is_formatting));
        let pos = pos + usize::from(is_formatting);
        let index = ends.partition_point(|&end| end < pos);
        ends.get(index).copied()
    }
}

fn code_runs(src: &str) -> HashMap<usize, Vec<usize>> {
    let mut runs: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut pos = 0;
    while let Some(start) = find(src, "`", pos) {
        let length = run(src, start, |byte| byte == b'`');
        runs.entry(length).or_default().push(start);
        pos = start + length;
    }
    runs
}

fn all_ends(src: &str, marker: &str, is_formatting: bool) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut backslashes = Backslashes::default();
    let mut pos = 0;
    while let Some(place) = find(src, marker, pos) {
        if !is_formatting || is_closer(src, place, marker, &mut backslashes) {
            ends.push(place);
        }
        pos = place + 1;
    }
    ends
}

/// The last run of backslashes that was counted.
#[derive(Default)]
struct Backslashes {
    end: usize,
    count: usize,
}

impl Backslashes {
    fn before(&mut self, src: &str, end: usize) -> usize {
        if self.end != end {
            let text = before(src, end);
            self.count = end - text.trim_end_matches('\\').len();
            self.end = end;
        }
        self.count
    }
}

/// `_formatting_closer`.
fn is_closer(src: &str, start: usize, marker: &str, backslashes: &mut Backslashes) -> bool {
    let first = byte_at(marker, 0);
    let end = start + marker.len();
    if byte_at(src, end) == first && !after(src, end).starts_with(marker) {
        return false;
    }
    match char_before(src, start) {
        None => false,
        Some(letter) if u8::try_from(letter).ok() != first => !is_space(letter),
        Some(_) => backslashes.before(src, start - 1) % 2 == 1,
    }
}
