//! `[label]: destination "title"`

use super::state::Parent;
use super::{Chain, State, interrupts};
use crate::chars::{byte, cut, normalize_reference};
use crate::config::{DEFINITIONS, Outcome};
use crate::helpers;
use crate::refs::Reference;
use crate::token::{Definition, Meta, Token};
use crate::url;

/// The most code points a label may have.
const MAX_LABEL_LENGTH: usize = 999;

/// The lines of one definition, which are read one by one.
struct Lines {
    text: String,
    next: usize,
}

impl Lines {
    /// Adds the next line, if the definition can go on there.
    fn more(&mut self, state: &mut State<'_, '_>) -> Outcome<bool> {
        let line = self.next;
        let end = state.line_max;
        if line >= end || state.is_empty(line) {
            return Ok(false);
        }
        state.context.watch.step()?;
        if !state.is_code_block(line) && state.line_info(line).indent >= 0 {
            let parent = state.parent;
            state.parent = Parent::Reference;
            let terminated = interrupts(state, Chain::Paragraph, line, end)?;
            state.parent = parent;
            if terminated {
                return Ok(false);
            }
        }
        let info = state.line_info(line);
        self.text
            .push_str(cut(state.src, info.text_start(), info.end + 1));
        self.next += 1;
        Ok(true)
    }

    /// Skips spaces and line ends, adding lines at the ends.
    fn skip(&mut self, state: &mut State<'_, '_>, mut pos: usize) -> Outcome<usize> {
        while pos < self.text.len() {
            match byte(&self.text, pos) {
                b'\n' => {
                    self.more(state)?;
                }
                b' ' | b'\t' => {}
                _ => break,
            }
            pos += 1;
        }
        Ok(pos)
    }

    /// Where the `]` of the label is.
    fn label_end(&mut self, state: &mut State<'_, '_>) -> Outcome<Option<usize>> {
        let mut pos = 1;
        let mut count = 1;
        while pos < self.text.len() && count <= MAX_LABEL_LENGTH + 1 {
            match byte(&self.text, pos) {
                b'[' => return Ok(None),
                b']' => return Ok(Some(pos)),
                b'\n' => {
                    self.more(state)?;
                }
                b'\\' => {
                    pos += 1;
                    count += 1;
                    if pos < self.text.len() && byte(&self.text, pos) == b'\n' {
                        self.more(state)?;
                    }
                }
                _ => {}
            }
            pos += crate::chars::char_at(&self.text, pos).map_or(1, char::len_utf8);
            count += 1;
        }
        Ok(None)
    }

    fn skip_blanks(&self, mut pos: usize) -> usize {
        while matches!(byte(&self.text, pos), b' ' | b'\t') {
            pos += 1;
        }
        pos
    }

    fn at_line_end(&self, pos: usize) -> bool {
        pos >= self.text.len() || byte(&self.text, pos) == b'\n'
    }

    /// The title after the destination, and the position after the whole definition.
    fn title(
        &mut self,
        state: &mut State<'_, '_>,
        after: usize,
    ) -> Outcome<Option<(String, usize)>> {
        let after_line = self.next;
        let start = self.skip(state, after)?;
        let mut pos = start;
        let mut found = helpers::title(&self.text, pos, self.text.len(), None)?;
        while found.can_continue {
            let before = self.text.len();
            if !self.more(state)? {
                break;
            }
            pos = before;
            found = helpers::title(&self.text, pos, self.text.len(), Some(found))?;
        }
        let mut title = String::new();
        if pos < self.text.len() && start != after && found.ok {
            title = found.text;
            pos = found.pos;
        } else {
            pos = after;
            self.next = after_line;
        }
        pos = self.skip_blanks(pos);
        if !self.at_line_end(pos) && !title.is_empty() {
            title.clear();
            self.next = after_line;
            pos = self.skip_blanks(after);
        }
        Ok(self.at_line_end(pos).then_some((title, pos)))
    }
}

fn record(state: &mut State<'_, '_>, start: usize, found: Definition) -> Outcome<()> {
    let map = (start, state.line);
    state.context.refs.add(Reference {
        label: found.id.clone(),
        title: found.title.as_str().into(),
        href: found.url.as_str().into(),
        map,
    })?;
    if state.context.config.has(DEFINITIONS) {
        let mut token = Token::new("definition", "", 0);
        token.meta = Meta::Definition(Box::new(found));
        token.map = Some(map);
        state.push(token);
    }
    Ok(())
}

pub fn reference(state: &mut State<'_, '_>, start: usize, silent: bool) -> Outcome<bool> {
    let info = state.line_info(start);
    let pos = info.text_start();
    if state.is_code_block(start) || byte(state.src, pos) != b'[' {
        return Ok(false);
    }
    let mut lines = Lines {
        text: cut(state.src, pos, info.end + 1).to_owned(),
        next: start + 1,
    };
    let Some(label_end) = lines.label_end(state)? else {
        return Ok(false);
    };
    if byte(&lines.text, label_end + 1) != b':' {
        return Ok(false);
    }
    let pos = lines.skip(state, label_end + 2)?;
    let Some((target, pos)) = helpers::destination(&lines.text, pos, lines.text.len())? else {
        return Ok(false);
    };
    let href = url::normalize(&target)?;
    if !url::is_valid(&href) {
        return Ok(false);
    }
    let Some((title, _)) = lines.title(state, pos)? else {
        return Ok(false);
    };
    let label = cut(&lines.text, 1, label_end).to_owned();
    let id = normalize_reference(&label)?;
    if id.is_empty() {
        return Ok(false);
    }
    if silent {
        return Ok(true);
    }
    state.line = lines.next;
    let found = Definition {
        id,
        title,
        url: href,
        label,
    };
    record(state, start, found)?;
    Ok(true)
}
