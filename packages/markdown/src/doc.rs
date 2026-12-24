//! What the steps of one conversion share, in place of the attributes of `Markdown`.

use std::collections::HashSet;
use std::sync::Arc;

use crate::dict::Dict;
use crate::footnotes::Notes;
use crate::text::{Decline, ETX, STX};

/// Raw HTML that placeholders stand for, `util.HtmlStash`.
#[derive(Debug, Default)]
pub struct Stash {
    /// How many blocks earlier conversions have left. They are not copied.
    pub base: usize,
    pub blocks: Vec<String>,
    /// How many of the blocks come from steps of the original code.
    pub given: usize,
}

impl Stash {
    /// Keeps some HTML and gives the placeholder for it.
    pub fn store(&mut self, html: String) -> String {
        self.blocks.push(html);
        format!("{STX}wzxhzdk:{}{ETX}", self.base + self.blocks.len() - 1)
    }

    pub fn is_empty(&self) -> bool {
        self.base == 0 && self.blocks.is_empty()
    }

    /// The HTML of a number, if it was given out.
    pub fn get(&self, number: usize) -> Result<Option<&str>, Decline> {
        let index = number.checked_sub(self.base).ok_or(Decline)?;
        Ok(self.blocks.get(index).map(String::as_str))
    }
}

/// The settings and collections of a conversion.
#[derive(Debug, Default)]
pub struct Doc {
    pub tab: usize,
    pub is_xhtml: bool,
    pub escaped: Vec<char>,
    pub block_tags: Arc<HashSet<String>>,
    pub stash: Stash,
    pub references: Dict<(String, Option<String>)>,
    pub notes: Notes,
    pub abbreviations: Dict<String>,
}

impl Doc {
    /// `Markdown.is_block_level`.
    pub fn is_block(&self, tag: &str) -> bool {
        let tag = tag.trim_end_matches('/');
        if tag
            .bytes()
            .any(|byte| byte.is_ascii_uppercase() || !byte.is_ascii())
        {
            return self.block_tags.contains(&tag.to_lowercase());
        }
        self.block_tags.contains(tag)
    }
}
