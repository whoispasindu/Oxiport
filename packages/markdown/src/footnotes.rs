//! What the extension `footnotes` remembers.

use std::collections::HashSet;

use crate::dict::Dict;
use crate::text::{Decline, after, part, run_of};

/// Stands for the text of a link back to the place of a footnote.
pub const BACKLINK: &str = "\u{2}zz1337820767766393qq\u{3}";
/// Stands for a space in front of such a link.
pub const SPACE: &str = "\u{2}qq3936677670287331zz\u{3}";

/// The options of the extension.
#[derive(Clone, Debug, Default)]
pub struct NoteSettings {
    pub marker: String,
    pub separator: String,
    pub backlink_text: String,
    pub backlink_title: String,
    pub superscript: String,
    /// The number of the document, if it is a part of the ids.
    pub prefix: Option<u64>,
    pub is_definition_order: bool,
}

/// The footnotes of a document and the references to them.
#[derive(Debug, Default)]
pub struct Notes {
    pub settings: NoteSettings,
    pub texts: Dict<String>,
    pub order: Dict<()>,
    pub found: Dict<usize>,
    pub used: HashSet<String>,
    pub last: Dict<String>,
    /// Whether the text of a footnote is read, in which nothing is defined.
    pub is_parsing: bool,
}

impl Notes {
    pub fn define(&mut self, id: &str, text: String) {
        self.texts.set(id.to_owned(), text);
    }

    /// `makeFootnoteId`.
    pub fn id(&self, id: &str) -> String {
        self.make_id("fn", id)
    }

    /// `makeFootnoteRefId`.
    pub fn reference_id(&self, id: &str) -> String {
        self.make_id("fnref", id)
    }

    fn make_id(&self, start: &str, id: &str) -> String {
        let separator = &self.settings.separator;
        match self.settings.prefix {
            Some(prefix) => format!("{start}{separator}{prefix}-{id}"),
            None => format!("{start}{separator}{id}"),
        }
    }

    /// `unique_ref` for a reference that was found in the text.
    pub fn unique_reference(&mut self, id: &str) -> Result<String, Decline> {
        let original = self.reference_id(id);
        let mut reference = self.last.get(&original).unwrap_or(&original).clone();
        while self.used.contains(&reference) {
            let (name, rest) = self.split(&reference)?;
            let digits = after(name, "fnref".len());
            let number = if digits.is_empty() {
                1
            } else {
                digits.parse::<u64>().map_err(|_| Decline)?
            };
            reference = format!("fnref{}{}{rest}", number + 1, self.settings.separator);
        }
        self.used.insert(reference.clone());
        self.last.set(original.clone(), reference.clone());
        let count = self.found.get(&original).copied().unwrap_or(0) + 1;
        self.found.set(original, count);
        Ok(reference)
    }

    /// Splits an id at the first separator.
    pub fn split<'t>(&self, id: &'t str) -> Result<(&'t str, &'t str), Decline> {
        id.split_once(self.settings.separator.as_str())
            .ok_or(Decline)
    }

    /// The number that stands for a footnote in the text.
    pub fn number(&self, id: &str) -> Option<usize> {
        let index = if self.settings.is_definition_order {
            self.texts.position(id)
        } else {
            self.order.position(id)
        };
        index.map(|index| index + 1)
    }
}

/// `str.format` with one number, for a template with at most one `{}`.
pub fn fill(template: &str, number: usize) -> String {
    template.replacen("{}", &number.to_string(), 1)
}

/// Where `[^name]` ends, and the name.
pub fn marker_at(text: &str, start: usize) -> Option<(&str, usize)> {
    if run_of(text, start + 1, b'^') == 0 {
        return None;
    }
    let end = after(text, start + 2).find(']')?;
    Some((part(text, start + 2..start + 2 + end), start + 3 + end))
}
