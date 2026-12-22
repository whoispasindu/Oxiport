//! All steps from values to a table.

use pyo3::intern;
use pyo3::prelude::*;

use crate::align::Align;
use crate::cell::{Cell, Text};
use crate::column::Aligner;
use crate::draw::{Cells, Grid, draw};
use crate::input::Input;
use crate::layout::{Chosen, Layout, Parts, read_padding};
use crate::options::Options;
use crate::original::Original;
use crate::prepare::{Contents, fill_first_column, wrap};
use crate::stop::{Outcome, Stop};
use crate::value::{Formats, Kind, Written, column_kind, format};
use crate::width::Ruler;

const LARGE: usize = 2000;

/// A finished table.
pub struct Drawn {
    /// The text.
    pub text: String,
    /// Whether it is HTML for notebooks.
    pub is_html: bool,
}

/// The alignment of the whole table.
struct Aligns {
    numbers: Align,
    texts: Align,
    all_columns: Option<Align>,
    all_headers: Option<Align>,
}

impl Aligns {
    fn new(options: &Options<'_>, chosen: &Chosen<'_>) -> Self {
        let (numbers, texts) = if chosen.is("pretty") {
            (Align::Center, Align::Center)
        } else {
            (Align::Decimal, Align::Left)
        };
        let is_colon_grid = chosen.is("colon_grid");
        Self {
            numbers: options.numbers.unwrap_or(numbers),
            texts: options.texts.unwrap_or(texts),
            all_columns: if is_colon_grid {
                Some(Align::Left)
            } else {
                options.all_columns
            },
            all_headers: if is_colon_grid {
                Some(Align::Left)
            } else {
                options.all_headers
            },
        }
    }

    fn columns(&self, kinds: &[Kind], chosen: &[Align]) -> Vec<Align> {
        let usual = |kind: &Kind| {
            if matches!(kind, Kind::Int | Kind::Float) {
                self.numbers
            } else {
                self.texts
            }
        };
        let mut aligns = kinds
            .iter()
            .map(|kind| self.all_columns.unwrap_or(usual(kind)))
            .collect::<Vec<_>>();
        set_aligns(&mut aligns, chosen, 0, &[]);
        aligns
    }

    /// The alignment of the headers. Without one for all headers, the columns get the alignment of their headers.
    fn headers(
        &self,
        input: &Input<'_>,
        count: usize,
        columns: &mut Vec<Align>,
        chosen: &[Align],
    ) -> Vec<Align> {
        let mut aligns = match self.all_headers {
            Some(align) => vec![align; count],
            None if columns.is_empty() => vec![self.texts; input.headers.len()],
            None => columns.clone(),
        };
        set_aligns(&mut aligns, chosen, input.added_headers, columns);
        if self.all_headers.is_none() && !columns.is_empty() {
            columns.clone_from(&aligns);
        }
        aligns
    }
}

/// Draws a table.
pub fn draw_table<'py>(
    py: Python<'py>,
    original: &Original<'py>,
    parts: &Parts<'_, 'py>,
    options: &Options<'py>,
    mut input: Input<'py>,
) -> Outcome<Drawn> {
    let mut chosen = Chosen::new(&options.table_format, original)?;
    let mut layout = chosen.layout(original, parts)?;
    let settings = Settings::read(original, py)?;
    if !can_draw(&layout, options, &input) {
        return Err(Stop::LeaveToPython);
    }
    wrap(original, options, &mut input)?;
    if chosen.is("rst") {
        fill_first_column(&mut input)?;
    }
    let is_pretty = chosen.is("pretty");
    let aligns = Aligns::new(options, &chosen);
    let count = input.rows.iter().map(Vec::len).max().unwrap_or(0);
    let numbers = if is_pretty {
        vec![false; count]
    } else {
        options.parsed.expand(count)?
    };
    let contents = Contents::scan(original, &input)?;
    let is_multiline = contents.has_breaks && chosen.use_multiline(original)?;
    if is_multiline {
        layout = chosen.layout(original, parts)?;
    }

    let kinds = kinds(original, &input, &numbers)?;
    let (buffer, texts) = texts(original, options, &input, &kinds, contents.has_codes)?;
    let texts = texts
        .iter()
        .map(|column| column.iter().map(|text| text.get(&buffer)).collect())
        .collect();
    let mut columns = aligns.columns(&kinds, &options.columns);

    let measure = if settings.is_wide {
        original.wide_measure()?
    } else {
        None
    };
    let aligner = Aligner {
        original,
        ruler: Ruler::new(measure, contents.has_codes),
        keeps_spaces: options.keeps_spaces,
        has_codes: contents.has_codes,
        is_multiline,
    };
    let shown = if chosen.is("colon_grid") {
        vec![Align::Left; count]
    } else {
        columns.clone()
    };
    let least = least_widths(
        &aligner,
        &input.headers,
        count,
        if is_pretty { 0 } else { settings.padding },
    )?;
    let (cells, mut widths) = align_columns(&aligner, texts, &shown, &least)?;
    let mut headers = Vec::new();
    if !input.headers.is_empty() {
        if count == 0 {
            widths = least;
        }
        headers = aligns.headers(&input, widths.len(), &mut columns, &options.headers);
    }

    let row_count = if count == 0 { 0 } else { input.rows.len() };
    let grid = Grid {
        headers: align_headers(&aligner, &input.headers, &headers, &widths)?,
        header_aligns: headers,
        cells,
        row_count,
        order: order(row_count, &input.separators),
        widths,
        aligns: columns,
    };
    let is_html = layout.is_html() && !grid.is_empty();
    let row_aligns = &options.rows;
    let text = if row_count * count < LARGE {
        draw(&grid, &layout, row_aligns)?
    } else {
        py.detach(|| draw(&grid, &layout, row_aligns))?
    };
    Ok(Drawn { text, is_html })
}

/// Finds errors that Python has to raise, before Rust asks for the texts of any objects.
fn can_draw(layout: &Layout, options: &Options<'_>, input: &Input<'_>) -> bool {
    let has_styles = (input.headers.is_empty() || layout.header.is_some())
        && (input.rows.is_empty() || layout.data.is_some());
    let last = (input.rows.len() + input.separators.len()).saturating_sub(1);
    let ends_with_separator = layout.between.is_some() && input.separators.contains(&last);
    let aligns = [options.numbers, options.texts, options.all_columns];
    let mut aligns = aligns.iter().flatten().chain(&options.columns);
    let has_signs =
        !layout.is_asciidoc() || aligns.all(|align| align.pick(true, true, true, false));
    has_styles && !ends_with_separator && has_signs
}

/// Settings that programs change.
struct Settings {
    padding: usize,
    is_wide: bool,
}

impl Settings {
    fn read<'py>(original: &Original<'py>, py: Python<'py>) -> Outcome<Self> {
        let padding = original.setting(intern!(py, "MIN_PADDING"))?;
        Ok(Self {
            padding: read_padding(&padding)?,
            is_wide: original
                .setting(intern!(py, "WIDE_CHARS_MODE"))?
                .is_truthy()?,
        })
    }
}

fn kinds<'py>(
    original: &Original<'py>,
    input: &Input<'py>,
    numbers: &[bool],
) -> Outcome<Vec<Kind>> {
    let kind = |(index, parses_numbers): (usize, &bool)| {
        column_kind(
            original,
            input
                .rows
                .iter()
                .map(|row| row.get(index).unwrap_or(&Cell::Missing)),
            *parses_numbers,
        )
    };
    numbers.iter().enumerate().map(kind).collect()
}

/// Writes all values into a buffer, column by column.
fn texts<'a, 'py>(
    original: &Original<'py>,
    options: &'a Options<'py>,
    input: &'a Input<'py>,
    kinds: &[Kind],
    has_codes: bool,
) -> Outcome<(String, Vec<Vec<Written<'a>>>)> {
    let mut buffer = String::new();
    let mut write = |(index, kind): (usize, &Kind)| {
        let float = options.float_formats.get(index).map_or("g", |text| &**text);
        let int = options.int_formats.get(index).map_or("", |text| &**text);
        let missing = options.missing.get(index).map_or("", |text| &**text);
        let formats = Formats::new(float, int, missing);
        let cells = input
            .rows
            .iter()
            .map(|row| row.get(index).unwrap_or(&Cell::Missing));
        cells
            .map(|cell| format(original, cell, *kind, &formats, has_codes, &mut buffer))
            .collect()
    };
    let columns = kinds
        .iter()
        .enumerate()
        .map(&mut write)
        .collect::<Outcome<_>>()?;
    Ok((buffer, columns))
}

fn set_aligns(aligns: &mut [Align], chosen: &[Align], first: usize, columns: &[Align]) {
    for (index, (align, chosen)) in aligns.iter_mut().skip(first).zip(chosen).enumerate() {
        match (chosen, columns.get(first + index)) {
            (Align::Global, _) => {}
            (Align::Same, Some(column)) => *align = *column,
            _ => *align = *chosen,
        }
    }
}

/// The width that each header needs, or none without headers.
fn least_widths(
    aligner: &Aligner<'_, '_>,
    headers: &[Text],
    columns: usize,
    padding: usize,
) -> Outcome<Vec<usize>> {
    if headers.is_empty() {
        return Ok(vec![0; columns]);
    }
    headers
        .iter()
        .map(|header| {
            let width = padding.checked_add_signed(aligner.width(header)?);
            width.ok_or(Stop::LeaveToPython)
        })
        .collect()
}

fn align_columns<'a>(
    aligner: &Aligner<'_, '_>,
    texts: Vec<Vec<&'a str>>,
    aligns: &[Align],
    least: &[usize],
) -> Outcome<(Cells<'a>, Vec<usize>)> {
    let columns = texts
        .into_iter()
        .zip(aligns.iter().copied())
        .zip(least.iter().copied());
    if aligner.is_multiline {
        let (cells, widths) = columns
            .map(|((column, align), least)| aligner.align_lines(column, align, least))
            .collect::<Outcome<_>>()?;
        return Ok((Cells::Stacked(cells), widths));
    }
    let (cells, widths) = columns
        .map(|((column, align), least)| aligner.align(column, align, least))
        .collect::<Outcome<_>>()?;
    Ok((Cells::Flat(cells), widths))
}

fn align_headers<'a>(
    aligner: &Aligner<'_, '_>,
    headers: &'a [Text],
    aligns: &[Align],
    widths: &[usize],
) -> Outcome<Option<Cells<'a>>> {
    if headers.is_empty() {
        return Ok(None);
    }
    let columns = headers
        .iter()
        .zip(aligns.iter().copied())
        .zip(widths.iter().copied());
    Ok(Some(if aligner.is_multiline {
        let lines = columns.map(|((header, align), width)| {
            aligner
                .align_header_lines(header, align, width)
                .map(|text| vec![text])
        });
        Cells::Stacked(lines.collect::<Outcome<_>>()?)
    } else {
        let pieces = columns.map(|((header, align), width)| {
            aligner
                .align_header(header, align, width)
                .map(|piece| vec![piece])
        });
        Cells::Flat(pieces.collect::<Outcome<_>>()?)
    }))
}

/// Puts the separating lines back between the rows.
fn order(rows: usize, separators: &[usize]) -> Vec<Option<usize>> {
    let mut order: Vec<Option<usize>> = (0..rows).map(Some).collect();
    for &index in separators {
        order.insert(index.min(order.len()), None);
    }
    order
}
