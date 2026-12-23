//! Tables.

use super::{Parser, Queue};
use crate::text::{after, line_end, part, run_of};
use crate::tree::{Id, Name, Text};

/// Which sides of the header row have a border.
#[derive(Clone, Copy)]
struct Border(bool);

impl Parser<'_> {
    pub(super) fn table(&mut self, parent: Id, blocks: &mut Queue<'_>, has_align: bool) -> bool {
        let Some((border, aligns)) = test(blocks.next()) else {
            return false;
        };
        let block = blocks.take();
        let mut rows = block.split('\n');
        let table = self.tree.add(parent, "table");
        let head = self.tree.add(table, "thead");
        self.row(
            head,
            "th",
            border.cells(rows.next().unwrap_or_default()),
            &aligns,
            has_align,
        );
        let body = self.tree.add(table, "tbody");
        let mut rows = rows.skip(1).peekable();
        if rows.peek().is_none() {
            let row = self.tree.add(body, "tr");
            for _ in &aligns {
                self.tree.add(row, "td");
            }
        }
        for row in rows {
            self.row(body, "td", border.cells(row), &aligns, has_align);
        }
        true
    }

    fn row(
        &mut self,
        parent: Id,
        tag: &'static str,
        cells: Vec<&str>,
        aligns: &[Option<&str>],
        has_align: bool,
    ) {
        let row = self.tree.add(parent, "tr");
        for (index, align) in aligns.iter().enumerate() {
            let cell = self.tree.add(row, tag);
            self.tree[cell].text =
                Text::plain(cells.get(index).map_or("", |cell| cell.trim_matches(' ')));
            if let Some(align) = align {
                let (name, value) = if has_align {
                    ("align", (*align).to_owned())
                } else {
                    ("style", format!("text-align: {align};"))
                };
                self.tree[cell].set(Name::Borrowed(name), Some(value));
            }
        }
    }
}

/// Whether the first two rows of a block are those of a table, and how its columns are aligned.
fn test(block: &str) -> Option<(Border, Vec<Option<&'static str>>)> {
    let first_end = line_end(block, 0);
    let header = part(block, 0..first_end).trim_matches(' ');
    if first_end == block.len() {
        return None;
    }
    let border = Border(header.starts_with('|') || without_border(header).is_some());
    let count = border.cells(header).len();
    let rest = after(block, first_end + 1);
    let is_bordered = |row: &str| {
        let row = row.trim_matches(' ');
        row.starts_with('|') || without_border(row).is_some()
    };
    if count == 1 && !(border.0 && rest.split('\n').all(is_bordered)) {
        return None;
    }
    let cells = border.cells(part(rest, 0..line_end(rest, 0)));
    let is_separator = |cell: &&str| {
        cell.bytes()
            .all(|byte| matches!(byte, b'|' | b':' | b'-' | b' '))
    };
    if cells.len() != count || !cells.iter().all(is_separator) {
        return None;
    }
    let align = |cell: &str| match (cell.starts_with(':'), cell.ends_with(':')) {
        (true, true) => Some("center"),
        (true, false) => Some("left"),
        (false, true) => Some("right"),
        (false, false) => None,
    };
    Some((
        border,
        cells
            .into_iter()
            .map(|cell| align(cell.trim_matches(' ')))
            .collect(),
    ))
}

/// The row without the border at its end, if it has one that is not escaped.
fn without_border(row: &str) -> Option<&str> {
    let row = row.strip_suffix('|')?;
    let kept = row.trim_end_matches('\\');
    ((row.len() - kept.len()) % 2 == 0).then_some(kept)
}

impl Border {
    /// `_split_row`.
    fn cells(self, row: &str) -> Vec<&str> {
        let mut row = row.trim_matches(' ');
        if self.0 {
            row = row.strip_prefix('|').unwrap_or(row);
            row = without_border(row).unwrap_or(row);
        }
        split(row)
    }
}

/// `_split`: splits at every `|` that is neither escaped nor inside code.
fn split(row: &str) -> Vec<&str> {
    if !row.contains(['`', '\\']) {
        return row.split('|').collect();
    }
    let (pipes, ticks) = scan(row);
    let mut regions = code_regions(&ticks).into_iter().peekable();
    let mut cells = Vec::new();
    let mut start = 0;
    for pipe in pipes {
        while regions.next_if(|&(_, end)| end < pipe).is_some() {}
        if regions.peek().is_some_and(|&(start, _)| start <= pipe) {
            continue;
        }
        cells.push(part(row, start..pipe));
        start = pipe + 1;
    }
    cells.push(after(row, start));
    cells
}

/// Backticks that follow each other.
struct Ticks {
    start: usize,
    end: usize,
    count: usize,
    is_escaped: bool,
}

fn scan(row: &str) -> (Vec<usize>, Vec<Ticks>) {
    let (mut pipes, mut ticks) = (Vec::new(), Vec::new());
    let mut at = 0;
    while let Some(found) = after(row, at).find(['\\', '`', '|']) {
        let start = at + found;
        let is_escaped = row.as_bytes()[start] == b'\\';
        let count = run_of(row, start + usize::from(is_escaped), b'`');
        at = start + 1;
        if count > 0 {
            at = start + usize::from(is_escaped) + count;
            ticks.push(Ticks {
                start,
                end: at - 1,
                count,
                is_escaped,
            });
        } else if !is_escaped {
            pipes.push(start);
        } else if matches!(row.as_bytes().get(at), Some(b'\\' | b'|')) {
            at += 1;
        }
    }
    (pipes, ticks)
}

/// Where code starts and ends. The escaped backtick only counts when it closes.
fn code_regions(ticks: &[Ticks]) -> Vec<(usize, usize)> {
    let mut regions = Vec::new();
    let mut index = 0;
    while let Some(open) = ticks.get(index) {
        index += 1;
        let size = open.count - usize::from(open.is_escaped);
        if size == 0 {
            continue;
        }
        if let Some(found) = ticks[index..].iter().position(|close| close.count == size) {
            regions.push((open.start, ticks[index + found].end));
            index += found + 1;
        }
    }
    regions
}
