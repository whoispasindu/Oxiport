//! The methods of `HTMLRenderer`, and the functions of the plugins.

use std::fmt::Write;

use pyo3::exceptions::PyIndexError;

use super::attributes::{abbreviation, attribute, title};
use super::{Odd, Renderer};
use crate::blocks::Stop;
use crate::chars::is_space;
use crate::text::{after, escape_into, part, rstrip, safe_into, strip, strip_tags};
use crate::token::{Attrs, Body, Kind, Link, Token};
use crate::url::sanitize;

const CHECKBOX: &str = r#"<input class="task-list-item-checkbox" type="checkbox" disabled"#;

/// What comes before and after the children of simple tokens.
fn frame(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Emphasis => ("<em>", "</em>"),
        Kind::Strong => ("<strong>", "</strong>"),
        Kind::Paragraph => ("<p>", "</p>\n"),
        Kind::BlockQuote => ("<blockquote>\n", "</blockquote>\n"),
        Kind::ListItem => ("<li>", "</li>\n"),
        Kind::Strikethrough => ("<del>", "</del>"),
        Kind::Mark => ("<mark>", "</mark>"),
        Kind::Insert => ("<ins>", "</ins>"),
        Kind::Superscript => ("<sup>", "</sup>"),
        Kind::Subscript => ("<sub>", "</sub>"),
        Kind::Footnotes => (
            "<section class=\"footnotes\">\n<ol>\n",
            "</ol>\n</section>\n",
        ),
        Kind::Table => ("<table>\n", "</table>\n"),
        Kind::TableHead => ("<thead>\n<tr>\n", "</tr>\n</thead>\n"),
        Kind::TableBody => ("<tbody>\n", "</tbody>\n"),
        Kind::TableRow => ("<tr>\n", "</tr>\n"),
        Kind::DefList => ("<dl>\n", "</dl>\n"),
        Kind::DefListHead => ("<dt>", "</dt>\n"),
        Kind::DefListItem => ("<dd>", "</dd>\n"),
        Kind::BlockSpoiler => ("<div class=\"spoiler\">\n", "</div>\n"),
        Kind::InlineSpoiler => ("<span class=\"spoiler\">", "</span>"),
        Kind::LineBreak => ("<br />\n", ""),
        Kind::SoftBreak => ("\n", ""),
        Kind::ThematicBreak => ("<hr />\n", ""),
        _ => ("", ""),
    }
}

impl Renderer<'_, '_> {
    /// Renders a token whose method nobody has changed.
    pub(super) fn builtin(&mut self, token: &Token) -> Result<Odd, Stop> {
        if let Body::Raw(raw) = &token.body {
            self.raw(token, raw)?;
            return Ok(None);
        }
        let start = self.made.len();
        let end = self.open(token);
        let inside = self.made.len();
        if let Some(text) = self.body(token)? {
            self.made.truncate(start);
            return self.call_with(token, text);
        }
        if token.kind == Kind::Link && self.calls.is_some() {
            let text = self.made.split_off(inside);
            self.made.truncate(start);
            self.open(token);
            self.made.push_str(&text);
        }
        match (token.kind, &token.attrs) {
            (Kind::Image, Attrs::Link(link)) => self.image(link, inside),
            (Kind::FootnoteItem, Attrs::Note { index, .. }) => self.close_note(*index, inside),
            (Kind::TaskListItem, Attrs::Checked(is_checked)) => {
                self.check(*is_checked, inside);
            }
            (Kind::Heading, Attrs::Heading { level, .. }) => {
                self.write(format_args!("</h{level}>\n"));
            }
            _ => self.made.push_str(end),
        }
        Ok(None)
    }

    fn write(&mut self, text: std::fmt::Arguments<'_>) {
        let _ = self.made.write_fmt(text);
    }

    /// Adds what comes before the children, and gives what comes after them.
    fn open(&mut self, token: &Token) -> &'static str {
        match &token.attrs {
            Attrs::Link(link) if token.kind == Kind::Link => {
                self.made.push_str("<a");
                self.address("href", link);
                title(&mut self.made, link);
                self.made.push('>');
                "</a>"
            }
            Attrs::Heading { level, id, .. } => {
                self.write(format_args!("<h{level}"));
                if let Some(id) = id {
                    attribute(&mut self.made, "id", id);
                }
                self.made.push('>');
                ""
            }
            Attrs::List(list) if list.is_ordered => {
                match list.start {
                    Some(start) => self.write(format_args!("<ol start=\"{start}\">\n")),
                    None => self.made.push_str("<ol>\n"),
                }
                "</ol>\n"
            }
            Attrs::List(_) => {
                self.made.push_str("<ul>\n");
                "</ul>\n"
            }
            Attrs::Cell { align, is_head } => {
                let (open, close) = if *is_head {
                    ("  <th", "</th>\n")
                } else {
                    ("  <td", "</td>\n")
                };
                self.made.push_str(open);
                if let Some(align) = align {
                    self.write(format_args!(" style=\"text-align:{}\"", align.name()));
                }
                self.made.push('>');
                close
            }
            Attrs::Title(title) => {
                abbreviation(&mut self.made, title.as_str());
                "</abbr>"
            }
            Attrs::Note { index, .. } => {
                self.write(format_args!("<li id=\"fn-{index}\">"));
                ""
            }
            Attrs::Checked(_) => {
                self.made.push_str("<li class=\"task-list-item\">");
                ""
            }
            _ => {
                let (open, close) = frame(token.kind);
                self.made.push_str(open);
                close
            }
        }
    }

    fn address(&mut self, name: &str, link: &Link) {
        let url = sanitize(link.url(), &self.options.protocols);
        attribute(&mut self.made, name, url);
    }

    fn image(&mut self, link: &Link, inside: usize) {
        let text = self.made.split_off(inside);
        self.made.push_str("<img");
        self.address("src", link);
        attribute(&mut self.made, "alt", &strip_tags(&text));
        title(&mut self.made, link);
        self.made.push_str(" />");
    }

    fn close_note(&mut self, index: usize, inside: usize) {
        let end = inside + rstrip(after(&self.made, inside)).len();
        self.made.truncate(end);
        let is_paragraph = after(&self.made, inside).ends_with("</p>");
        if is_paragraph {
            self.made.truncate(end - 4);
        } else {
            self.made.push('\n');
        }
        self.write(format_args!(
            "<a href=\"#fnref-{index}\" class=\"footnote\">&#8617;</a>"
        ));
        self.made.push_str(if is_paragraph {
            "</p></li>\n"
        } else {
            "</li>\n"
        });
    }

    fn check(&mut self, is_checked: bool, inside: usize) {
        let text = self.made.split_off(inside);
        let rest = text.strip_prefix("<p>");
        if rest.is_some() {
            self.made.push_str("<p>");
        }
        self.made.push_str(CHECKBOX);
        self.made
            .push_str(if is_checked { " checked/>" } else { "/>" });
        self.made.push_str(rest.unwrap_or(&text));
        self.made.push_str("</li>\n");
    }

    /// The original fails if the language of a code block is an entity that stands for a blank.
    fn no_language(&self) -> Stop {
        if self.calls.is_none() {
            return Stop::Decline;
        }
        Stop::Raised(PyIndexError::new_err("list index out of range"))
    }

    /// Renders a token without children.
    fn raw(&mut self, token: &Token, raw: &str) -> Result<(), Stop> {
        let made = &mut self.made;
        match (token.kind, &token.attrs) {
            (Kind::Text, _) if self.options.escapes => escape_into(made, raw),
            (Kind::Text, _) => safe_into(made, raw),
            (Kind::CodeSpan, _) => {
                made.push_str("<code>");
                escape_into(made, raw);
                made.push_str("</code>");
            }
            (Kind::InlineHtml, _) if self.options.escapes => escape_into(made, raw),
            (Kind::InlineHtml, _) => made.push_str(raw),
            (Kind::BlockHtml, _) if self.options.escapes => {
                made.push_str("<p>");
                escape_into(made, strip(raw));
                made.push_str("</p>\n");
            }
            (Kind::BlockHtml, _) => {
                made.push_str(raw);
                made.push('\n');
            }
            (Kind::BlockCode, attrs) => {
                made.push_str("<pre><code");
                if let Attrs::Code { info, .. } = attrs
                    && !language(made, info.as_deref().unwrap_or_default())
                {
                    return Err(self.no_language());
                }
                made.push('>');
                escape_into(made, raw);
                made.push_str("</code></pre>\n");
            }
            (Kind::FootnoteRef, Attrs::Index(index)) => self.write(format_args!(
                "<sup class=\"footnote-ref\" id=\"fnref-{index}\"><a href=\"#fn-{index}\">{index}</a></sup>"
            )),
            (Kind::BlockMath, _) => {
                made.push_str("<div class=\"math\">$$\n");
                safe_into(made, raw);
                made.push_str("\n$$</div>\n");
            }
            (Kind::InlineMath, _) => {
                made.push_str("<span class=\"math\">\\(");
                safe_into(made, raw);
                made.push_str("\\)</span>");
            }
            (Kind::Ruby, Attrs::Ruby(ruby)) => {
                self.write(format_args!("<ruby>{raw}<rt>{ruby}</rt></ruby>"));
            }
            _ => made.push_str(raw),
        }
        Ok(())
    }
}

/// Adds the class for the language of a code block. Fails if there is text, but no word in it.
fn language(made: &mut String, info: &str) -> bool {
    let mut safe = String::with_capacity(info.len());
    safe_into(&mut safe, info);
    let start = safe.len() - safe.trim_start_matches(is_space).len();
    let word = after(&safe, start);
    let word = part(word, 0..word.find(is_space).unwrap_or(word.len()));
    if !word.is_empty() {
        attribute(made, "class", &format!("language-{word}"));
    }
    safe.is_empty() || !word.is_empty()
}
