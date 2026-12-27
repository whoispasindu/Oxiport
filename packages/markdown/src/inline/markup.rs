//! Raw HTML, entities, mail addresses, footnotes and line breaks.

use super::links::in_brackets;
use super::{Found, Inline, Stashed};
use crate::chars::{entity_name, is_space};
use crate::footnotes::{fill, marker_at};
use crate::serialize::serialize;
use crate::steps::unescape;
use crate::text::{AMP, Decline, after, char_at, part};
use crate::tree::Text;

/// The address without `mailto:`.
fn without_scheme(mail: &str) -> &str {
    let scheme = "mailto:";
    match mail.get(..scheme.len()) {
        Some(start) if start.eq_ignore_ascii_case(scheme) => after(mail, scheme.len()),
        _ => mail,
    }
}

impl Inline<'_> {
    pub(super) fn line_break(&mut self, text: &str, start: usize, mark: &str) -> Option<Found> {
        let at = start + after(text, start).find(mark)?;
        let id = self.tree.make("br");
        Some(Found::Replace {
            with: Stashed::Element(id),
            start: at,
            end: at + mark.len(),
        })
    }

    pub(super) fn automail(&mut self, text: &str, start: usize) -> Result<Option<Found>, Decline> {
        let Some((at, address)) = in_brackets(text, start).find(|(_, address)| is_mail(address))
        else {
            return Ok(None);
        };
        let mail = self.unescape(address);
        let mail = without_scheme(&mail);
        let mut shown = String::new();
        for letter in mail.chars() {
            match entity_name(letter)? {
                Some(name) => shown += &format!("{AMP}{name};"),
                None => shown += &format!("{AMP}#{};", letter as u32),
            }
        }
        let target = "mailto:".chars().chain(mail.chars());
        let target = target
            .map(|letter| format!("{AMP}#{};", letter as u32))
            .collect();
        let id = self.tree.make("a");
        self.tree[id].text = Text::atomic(shown);
        self.tree[id].set("href", Some(target));
        Ok(Some(Found::Replace {
            with: Stashed::Element(id),
            start: at,
            end: at + address.len() + 2,
        }))
    }

    pub(super) fn html(&mut self, text: &str, start: usize) -> Result<Option<Found>, Decline> {
        for (index, _) in after(text, start).match_indices('<') {
            let at = start + index;
            if let Some(length) = html_length(after(text, at)) {
                return self.raw(text, at, at + length);
            }
        }
        Ok(None)
    }

    pub(super) fn entity(&mut self, text: &str, start: usize) -> Result<Option<Found>, Decline> {
        for (index, _) in after(text, start).match_indices('&') {
            let at = start + index;
            if let Some(length) = entity_length(after(text, at)) {
                return self.raw(text, at, at + length);
            }
        }
        Ok(None)
    }

    /// Keeps a part of the text as raw HTML.
    fn raw(&mut self, text: &str, start: usize, end: usize) -> Result<Option<Found>, Decline> {
        let html = self.restore(part(text, start..end), 0)?;
        let placeholder = self.doc.stash.store(unescape(&html)?);
        Ok(Some(Found::Replace {
            with: Stashed::Text(placeholder),
            start,
            end,
        }))
    }

    /// `HtmlInlineProcessor.unescape`: turns elements back into HTML.
    fn restore(&self, text: &str, depth: usize) -> Result<String, Decline> {
        if depth > super::DEEPEST {
            return Err(Decline);
        }
        self.replace_placeholders(text, |stashed| match stashed {
            Stashed::Element(id) => {
                self.restore(&serialize(self.tree, *id, self.doc.is_xhtml), depth + 1)
            }
            Stashed::Text(text) => Ok(format!("\\{text}")),
        })
    }

    pub(super) fn footnote(&mut self, text: &str, start: usize) -> Result<Option<Found>, Decline> {
        let mut start = start;
        while let Some(index) = after(text, start).find("[^") {
            let at = start + index;
            let Some((id, end)) = marker_at(text, at) else {
                return Ok(None);
            };
            start = end;
            if self.doc.notes.texts.get(id).is_none() {
                continue;
            }
            let added = self.note_link(id)?;
            return Ok(Some(Found::Replace {
                with: Stashed::Element(added),
                start: at,
                end,
            }));
        }
        Ok(None)
    }

    fn note_link(&mut self, id: &str) -> Result<usize, Decline> {
        let notes = &mut self.doc.notes;
        if notes.order.get(id).is_none() {
            notes.order.set(id.to_owned(), ());
        }
        let number = notes.number(id).ok_or(Decline)?;
        let (own, target) = (notes.unique_reference(id)?, format!("#{}", notes.id(id)));
        let shown = fill(&notes.settings.superscript, number);
        let sup = self.tree.make("sup");
        let link = self.tree.add(sup, "a");
        self.tree[sup].set("id", Some(own));
        self.tree[link].set("href", Some(target));
        self.tree[link].set("class", Some("footnote-ref".to_owned()));
        self.tree[link].text = Text::plain(shown);
        Ok(sup)
    }
}

/// `[^<> !]+@[^@<> ]+`
fn is_mail(text: &str) -> bool {
    let Some((name, host)) = text.rsplit_once('@') else {
        return false;
    };
    !name.is_empty() && !host.is_empty() && !text.contains(' ') && !name.contains('!')
}

/// How long the entity at the beginning of a text is.
fn entity_length(text: &str) -> Option<usize> {
    let name = after(text, 1);
    let end = name.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '#')?;
    if !after(name, end).starts_with(';') {
        return None;
    }
    let name = part(name, 0..end);
    let is_right = match name.strip_prefix('#') {
        None => !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric()),
        Some(number) => match number.strip_prefix('x') {
            Some(digits) => {
                !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
            }
            None => !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()),
        },
    };
    is_right.then_some(end + 2)
}

/// How long the tag, comment or instruction at the beginning of a text is.
pub fn html_length(text: &str) -> Option<usize> {
    for (open, close) in [("<!--", "-->"), ("<?", "?>"), ("<![CDATA[", "]]>")] {
        if let Some(inside) = text.strip_prefix(open) {
            return Some(open.len() + end_of(inside, open, close)? + close.len());
        }
    }
    tag_length(text)
}

/// Where the next `close` is, unless another `open` comes before it.
fn end_of(text: &str, open: &str, close: &str) -> Option<usize> {
    let is_first = |letter| open.starts_with(letter) || close.starts_with(letter);
    for (index, _) in text.match_indices(is_first) {
        let rest = after(text, index);
        if rest.starts_with(open) {
            return None;
        }
        if rest.starts_with(close) {
            return Some(index);
        }
    }
    None
}

/// How long the tag at the beginning of a text is.
fn tag_length(text: &str) -> Option<usize> {
    let mut at = if after(text, 1).starts_with('/') {
        2
    } else {
        1
    };
    if !char_at(text, at)?.is_ascii_alphabetic() {
        return None;
    }
    at += run(text, at, |letter| {
        !is_space(letter) && !matches!(letter, '"' | '\'' | '<' | '>' | '@')
    });
    loop {
        let name = at + run(text, at, is_space);
        let length = run(text, name, is_unquoted);
        if name == at || length == 0 {
            break;
        }
        at = name + length;
        at = value_end(text, at).unwrap_or(at);
    }
    at += run(text, at, is_space);
    at += usize::from(after(text, at).starts_with('/'));
    after(text, at).starts_with('>').then_some(at + 1)
}

/// Where the value of an attribute ends, if it has one.
fn value_end(text: &str, at: usize) -> Option<usize> {
    let at = at + run(text, at, is_space);
    let value = after(text, at).strip_prefix('=')?;
    let start = at + 1 + run(value, 0, is_space);
    match char_at(text, start)? {
        quote @ ('"' | '\'') => Some(start + 2 + after(text, start + 1).find(quote)?),
        _ => Some(start + run(text, start, is_unquoted)).filter(|&end| end > start),
    }
}

fn is_unquoted(letter: char) -> bool {
    !is_space(letter) && !matches!(letter, '"' | '\'' | '=' | '<' | '>')
}

/// How many bytes from an index on have letters of a kind.
fn run(text: &str, start: usize, is_right: impl Fn(char) -> bool) -> usize {
    let rest = after(text, start);
    rest.find(|letter| !is_right(letter)).unwrap_or(rest.len())
}
