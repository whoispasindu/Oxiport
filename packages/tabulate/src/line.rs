//! Horizontal lines.

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::align::Align;
use crate::cell::Text;
use crate::stop::{Outcome, Stop};
use crate::text::strip_end;

/// How a horizontal line looks.
pub enum Line {
    /// Characters repeated over each column.
    Plain {
        /// The start, the repeated part, the part between two columns, and the end.
        parts: [Text; 4],
    },
    /// Dashes with colons for the alignment.
    Pipe,
    /// Equals signs with colons for the alignment.
    ColonGrid,
    /// The start of an HTML table without a header.
    Html,
    /// The start of a LaTeX table: its environment and its first line.
    Latex(&'static str, &'static str),
    /// The start of an AsciiDoc table.
    Asciidoc,
}

impl Line {
    /// Finds one of the library's own functions by its name.
    pub fn named(name: &str) -> Outcome<Self> {
        Ok(match name {
            "pipe" => Self::Pipe,
            "colon_grid" => Self::ColonGrid,
            "html" => Self::Html,
            "latex" => Self::Latex("tabular", "\\hline"),
            "latex_booktabs" => Self::Latex("tabular", "\\toprule"),
            "latex_longtable" => Self::Latex("longtable", "\\hline"),
            "asciidoc" => Self::Asciidoc,
            _ => return Err(Stop::LeaveToPython),
        })
    }

    /// Reads a `Line` tuple.
    pub fn read(parts: &Bound<'_, PyTuple>) -> Outcome<Self> {
        let parts = parts
            .iter()
            .map(|part| Text::read(&part))
            .collect::<Outcome<Vec<_>>>()?;
        parts
            .try_into()
            .map(|parts| Self::Plain { parts })
            .map_err(|_| Stop::LeaveToPython)
    }

    /// Appends the line. The widths include the space around the texts.
    pub fn write(&self, out: &mut String, widths: &[usize], aligns: &[Align]) -> Outcome<()> {
        match self {
            Self::Plain { parts } => write_plain(out, parts, widths),
            Self::Pipe => write_colons(out, ('|', '-'), widths, aligns, |align| {
                align.pick((true, false), (false, true), (true, true), (false, false))
            }),
            Self::ColonGrid => write_colons(out, ('+', '='), widths, aligns, |align| match align {
                Align::Decimal => (false, false),
                _ => align.pick((true, false), (false, true), (true, true), (false, false)),
            }),
            Self::Html => out.push_str("<table>\n<tbody>"),
            Self::Latex(environment, line) => {
                out.push_str("\\begin{");
                out.push_str(environment);
                out.push_str("}{");
                out.extend(aligns.iter().map(|align| align.pick('l', 'r', 'c', 'l')));
                out.push_str("}\n");
                out.push_str(line);
            }
            Self::Asciidoc => write_asciidoc(out, widths, aligns, false)?,
        }
        Ok(())
    }
}

fn write_plain(out: &mut String, [begin, fill, separator, end]: &[Text; 4], widths: &[usize]) {
    let start = out.len();
    out.push_str(begin);
    for (index, &width) in widths.iter().enumerate() {
        if index > 0 {
            out.push_str(separator);
        }
        out.extend(std::iter::repeat_n(&**fill, width));
    }
    out.push_str(end);
    strip_end(out, start);
}

fn write_colons(
    out: &mut String,
    (edge, fill): (char, char),
    widths: &[usize],
    aligns: &[Align],
    colons: impl Fn(Align) -> (bool, bool),
) {
    out.push(edge);
    let count = if aligns.is_empty() {
        widths.len()
    } else {
        widths.len().min(aligns.len())
    };
    for (index, &width) in widths.iter().take(count).enumerate() {
        if index > 0 {
            out.push(edge);
        }
        let (left, right) = aligns
            .get(index)
            .map_or((false, false), |align| colons(*align));
        out.extend(left.then_some(':'));
        out.extend(std::iter::repeat_n(
            fill,
            width.saturating_sub(usize::from(left) + usize::from(right)),
        ));
        out.extend(right.then_some(':'));
    }
    out.push(edge);
}

/// Appends the first lines of an AsciiDoc table.
pub fn write_asciidoc(
    out: &mut String,
    widths: &[usize],
    aligns: &[Align],
    has_header: bool,
) -> Outcome<()> {
    let signs = aligns
        .iter()
        .map(|align| align.pick(Some('<'), Some('>'), Some('^'), None));
    let signs = signs
        .collect::<Option<Vec<_>>>()
        .ok_or(Stop::LeaveToPython)?;
    let columns: Vec<String> = widths
        .iter()
        .zip(signs)
        .map(|(width, sign)| format!("{sign}{width}"))
        .collect();
    out.push_str("[cols=\"");
    out.push_str(&columns.join(","));
    out.push_str(if has_header {
        "\",options=\"header\"]\n|===="
    } else {
        "\"]\n|===="
    });
    Ok(())
}
