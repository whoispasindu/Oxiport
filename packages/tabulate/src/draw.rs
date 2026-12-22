//! Puts lines and rows together.

use crate::align::{Align, RowAlign};
use crate::layout::Layout;
use crate::line::Line;
use crate::multiline::unstack;
use crate::options::PerColumn;
use crate::row::{Piece, RowStyle};
use crate::stop::{Outcome, Stop};
use crate::text::reserve;

/// Aligned texts, column by column.
pub enum Cells<'a> {
    /// Texts with one line.
    Flat(Vec<Vec<Piece<'a>>>),
    /// Texts with any number of lines.
    Stacked(Vec<Vec<String>>),
}

/// A table that is ready to be drawn.
pub struct Grid<'a> {
    /// The headers, as a single row.
    pub headers: Option<Cells<'a>>,
    /// The alignment of the headers.
    pub header_aligns: Vec<Align>,
    /// The rows.
    pub cells: Cells<'a>,
    /// The number of rows without separating lines.
    pub row_count: usize,
    /// The indices of rows, and `None` for separating lines.
    pub order: Vec<Option<usize>>,
    /// The widths of the columns.
    pub widths: Vec<usize>,
    /// The alignment of the columns.
    pub aligns: Vec<Align>,
}

impl Grid<'_> {
    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.headers.is_none() && self.order.is_empty()
    }
}

struct Page<'a> {
    out: String,
    has_lines: bool,
    padding: usize,
    widths: &'a [usize],
    padded_widths: Vec<usize>,
}

impl Page<'_> {
    fn begin(&mut self) {
        if self.has_lines {
            self.out.push('\n');
        }
        self.has_lines = true;
    }

    fn line(&mut self, line: &Line, aligns: &[Align]) -> Outcome<()> {
        self.begin();
        line.write(&mut self.out, &self.padded_widths, aligns)
    }

    fn row(
        &mut self,
        cells: &Cells<'_>,
        row: usize,
        style: Option<&RowStyle>,
        aligns: &[Align],
        row_align: RowAlign,
    ) -> Outcome<()> {
        let style = style.ok_or(Stop::LeaveToPython)?;
        match cells {
            Cells::Flat(columns) => {
                let pieces: Vec<&Piece<'_>> = columns
                    .iter()
                    .filter_map(|column| column.get(row))
                    .collect();
                self.begin();
                style.write(
                    &mut self.out,
                    &pieces,
                    self.padding,
                    &self.padded_widths,
                    aligns,
                )
            }
            Cells::Stacked(columns) => {
                let texts: Vec<&str> = columns
                    .iter()
                    .filter_map(|column| column.get(row))
                    .map(String::as_str)
                    .collect();
                for line in unstack(&texts, self.widths, row_align) {
                    self.begin();
                    let pieces: Vec<&Piece<'_>> = line.iter().collect();
                    style.write(&mut self.out, &pieces, self.padding, self.widths, aligns)?;
                }
                Ok(())
            }
        }
    }
}

/// Draws the table.
pub fn draw(grid: &Grid<'_>, layout: &Layout, row_aligns: &PerColumn<RowAlign>) -> Outcome<String> {
    let has_headers = grid.headers.is_some();
    let shown = |line: &'_ Option<Line>, name| line.is_some() && !layout.hides(name, has_headers);
    let mut page = Page {
        out: String::new(),
        has_lines: false,
        padding: layout.padding,
        widths: &grid.widths,
        padded_widths: grid
            .widths
            .iter()
            .map(|width| width + 2 * layout.padding)
            .collect(),
    };
    if grid.is_empty() {
        return Ok(page.out);
    }
    let line_width = page.padded_widths.iter().map(|width| width + 1).sum();
    reserve(&mut page.out, grid.order.len() + 4, line_width)?;
    if let Some(line) = layout
        .above
        .as_ref()
        .filter(|_| shown(&layout.above, "lineabove"))
    {
        page.line(line, &grid.aligns)?;
    }
    if let Some(headers) = &grid.headers {
        page.row(
            headers,
            0,
            layout.header.as_ref(),
            &grid.header_aligns,
            RowAlign::Top,
        )?;
        if let Some(line) = layout
            .below_header
            .as_ref()
            .filter(|_| shown(&layout.below_header, "linebelowheader"))
        {
            page.line(line, &grid.aligns)?;
        }
    }
    match (&layout.between, grid.order.split_last()) {
        (Some(line), Some((last, others))) if shown(&layout.between, "linebetweenrows") => {
            draw_with_lines(&mut page, grid, layout, line, (*last, others), row_aligns)?;
        }
        _ => draw_rows(&mut page, grid, layout)?,
    }
    if let Some(line) = layout
        .below
        .as_ref()
        .filter(|_| shown(&layout.below, "linebelow"))
    {
        page.line(line, &grid.aligns)?;
    }
    Ok(page.out)
}

fn draw_with_lines(
    page: &mut Page<'_>,
    grid: &Grid<'_>,
    layout: &Layout,
    line: &Line,
    (last, others): (Option<usize>, &[Option<usize>]),
    row_aligns: &PerColumn<RowAlign>,
) -> Outcome<()> {
    let style = layout.data.as_ref();
    let given = if let PerColumn::Each(aligns) = row_aligns {
        aligns.len()
    } else {
        0
    };
    let count = given.max(grid.row_count);
    let align = |index| row_aligns.get(index).copied().unwrap_or(RowAlign::Top);
    for (index, row) in others.iter().take(count).enumerate() {
        if let Some(row) = row {
            page.row(&grid.cells, *row, style, &grid.aligns, align(index))?;
        }
        page.line(line, &grid.aligns)?;
    }
    let last = last.ok_or(Stop::LeaveToPython)?;
    page.row(
        &grid.cells,
        last,
        style,
        &grid.aligns,
        align(count.saturating_sub(1)),
    )
}

fn draw_rows(page: &mut Page<'_>, grid: &Grid<'_>, layout: &Layout) -> Outcome<()> {
    for row in &grid.order {
        match (row, layout.separator()) {
            (Some(row), _) => page.row(
                &grid.cells,
                *row,
                layout.data.as_ref(),
                &grid.aligns,
                RowAlign::Top,
            )?,
            (None, Some(line)) => page.line(line, &grid.aligns)?,
            (None, None) => page.begin(),
        }
    }
    Ok(())
}
