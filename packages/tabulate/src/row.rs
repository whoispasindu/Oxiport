//! Rows of cells in all kinds of markup.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::align::Align;
use crate::cell::Text;
use crate::line::write_asciidoc;
use crate::stop::{Outcome, Stop};
use crate::text::{push_spaces, strip_end};

/// A text with spaces around it.
pub struct Piece<'a> {
    /// The number of spaces before it.
    pub left: usize,
    /// The text.
    pub text: &'a str,
    /// The number of spaces after it.
    pub right: usize,
}

impl Piece<'_> {
    /// Appends the text and all spaces.
    pub fn write(&self, out: &mut String, padding: usize) {
        push_spaces(out, self.left + padding);
        out.push_str(self.text);
        push_spaces(out, self.right + padding);
    }

    fn write_replaced<'r>(
        &self,
        out: &mut String,
        padding: usize,
        rule: impl Fn(char) -> Option<&'r str>,
    ) {
        let spaces = |count| std::iter::repeat_n(' ', count + padding);
        for c in spaces(self.left)
            .chain(self.text.chars())
            .chain(spaces(self.right))
        {
            match rule(c) {
                Some(replacement) => out.push_str(replacement),
                None => out.push(c),
            }
        }
    }
}

/// Which characters LaTeX needs in another form.
pub type EscapeRules = HashMap<char, Text>;

/// How a row looks.
pub enum RowStyle {
    /// The start, the part between two cells, and the end.
    Plain([Text; 3]),
    /// `|` or `!` before each cell.
    Mediawiki(char),
    /// Bars before each cell, and quotes around headers.
    Moinmoin(&'static str),
    /// The tag of the cells, and whether texts stay as they are.
    Html(&'static str, bool),
    /// Ampersands between the cells.
    Latex(EscapeRules),
    /// Signs for the alignment before each cell.
    Textile,
    /// Whether it is the header.
    Asciidoc(bool),
}

impl RowStyle {
    /// Finds one of the library's own functions by its name.
    pub fn named(name: &str, escape_rules: &Bound<'_, PyDict>) -> Outcome<Self> {
        Ok(match name {
            "mediawiki" => Self::Mediawiki('|'),
            "mediawiki_header" => Self::Mediawiki('!'),
            "moinmoin" => Self::Moinmoin(""),
            "moinmoin_header" => Self::Moinmoin("'''"),
            "html" => Self::Html("td", false),
            "html_header" => Self::Html("th", false),
            "unsafehtml" => Self::Html("td", true),
            "unsafehtml_header" => Self::Html("th", true),
            "latex" => Self::Latex(read_rules(escape_rules)?),
            "latex_raw" => Self::Latex(EscapeRules::new()),
            "textile" => Self::Textile,
            "asciidoc" => Self::Asciidoc(false),
            "asciidoc_header" => Self::Asciidoc(true),
            _ => return Err(Stop::LeaveToPython),
        })
    }

    /// Reads a `DataRow` tuple.
    pub fn read(parts: &Bound<'_, PyTuple>) -> Outcome<Self> {
        let parts = parts
            .iter()
            .map(|part| Text::read(&part))
            .collect::<Outcome<Vec<_>>>()?;
        parts
            .try_into()
            .map(Self::Plain)
            .map_err(|_| Stop::LeaveToPython)
    }

    /// Appends a row.
    pub fn write(
        &self,
        out: &mut String,
        cells: &[&Piece<'_>],
        padding: usize,
        widths: &[usize],
        aligns: &[Align],
    ) -> Outcome<()> {
        let aligned = cells.iter().zip(aligns);
        match self {
            Self::Plain([begin, separator, end]) => {
                write_plain(out, cells, padding, [begin, separator, end])
            }
            Self::Mediawiki(sign) => write_mediawiki(out, aligned, padding, *sign),
            Self::Moinmoin(quotes) => {
                for (cell, align) in aligned {
                    let style = align.pick(
                        "",
                        "<style=\"text-align: right;\">",
                        "<style=\"text-align: center;\">",
                        "",
                    );
                    out.extend(["||", style, " ", quotes]);
                    cell.write(out, padding);
                    out.extend([quotes, " "]);
                }
                out.push_str("||");
            }
            Self::Html(tag, is_unsafe) => write_html(out, aligned, padding, tag, *is_unsafe),
            Self::Latex(rules) => write_latex(out, cells, padding, rules),
            Self::Textile => write_textile(out, aligned, padding),
            Self::Asciidoc(is_header) => {
                if *is_header {
                    write_asciidoc(out, widths, aligns, true)?;
                    out.push('\n');
                }
                out.push('|');
                write_joined(out, cells, padding, "|");
            }
        }
        Ok(())
    }
}

fn read_rules(rules: &Bound<'_, PyDict>) -> Outcome<EscapeRules> {
    let mut found = EscapeRules::with_capacity(rules.len());
    for (key, replacement) in rules.iter() {
        let key = Text::read(&key)?;
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            found.insert(c, Text::read(&replacement)?);
        }
    }
    Ok(found)
}

fn write_joined(out: &mut String, cells: &[&Piece<'_>], padding: usize, separator: &str) {
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            out.push_str(separator);
        }
        cell.write(out, padding);
    }
}

fn write_plain(
    out: &mut String,
    cells: &[&Piece<'_>],
    padding: usize,
    [begin, separator, end]: [&str; 3],
) {
    let start = out.len();
    out.push_str(begin);
    write_joined(out, cells, padding, separator);
    out.push_str(end);
    strip_end(out, start);
}

type Aligned<'a, 'b> =
    std::iter::Zip<std::slice::Iter<'a, &'a Piece<'b>>, std::slice::Iter<'a, Align>>;

fn write_mediawiki(out: &mut String, cells: Aligned<'_, '_>, padding: usize, sign: char) {
    let start = out.len();
    out.push(sign);
    for (index, (cell, align)) in cells.enumerate() {
        if index > 0 {
            out.extend([sign, sign]);
        }
        let style = align.pick(
            "",
            "style=\"text-align: right;\"| ",
            "style=\"text-align: center;\"| ",
            "",
        );
        out.extend([" ", style]);
        cell.write(out, padding);
        out.push(' ');
    }
    strip_end(out, start);
}

fn write_html(
    out: &mut String,
    cells: Aligned<'_, '_>,
    padding: usize,
    tag: &str,
    is_unsafe: bool,
) {
    let is_header = tag == "th";
    out.push_str(if is_header {
        "<table>\n<thead>\n<tr>"
    } else {
        "<tr>"
    });
    for (cell, align) in cells {
        let style = align.pick(
            "",
            " style=\"text-align: right;\"",
            " style=\"text-align: center;\"",
            "",
        );
        out.extend(["<", tag, style, ">"]);
        if is_unsafe {
            cell.write(out, padding);
        } else {
            cell.write_replaced(out, padding, html_entity);
        }
        out.extend(["</", tag, ">"]);
    }
    out.push_str(if is_header {
        "</tr>\n</thead>\n<tbody>"
    } else {
        "</tr>"
    });
}

fn html_entity(c: char) -> Option<&'static str> {
    Some(match c {
        '&' => "&amp;",
        '<' => "&lt;",
        '>' => "&gt;",
        '"' => "&quot;",
        '\'' => "&#x27;",
        _ => return None,
    })
}

fn write_latex(out: &mut String, cells: &[&Piece<'_>], padding: usize, rules: &EscapeRules) {
    let start = out.len();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            out.push('&');
        }
        if rules.is_empty() {
            cell.write(out, padding);
        } else {
            cell.write_replaced(out, padding, |c| rules.get(&c).map(|text| &**text));
        }
    }
    out.push_str("\\\\");
    strip_end(out, start);
}

fn write_textile(out: &mut String, cells: Aligned<'_, '_>, padding: usize) {
    out.push('|');
    for (index, (cell, align)) in cells.enumerate() {
        if index > 0 {
            out.push('|');
        }
        out.push_str(align.pick("<.", ">.", "=.", ""));
        cell.write(out, padding);
        if index == 0 {
            out.push(' ');
        }
    }
    out.push('|');
}
