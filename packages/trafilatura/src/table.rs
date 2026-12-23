//! `handle_table`.

use std::collections::{HashMap, HashSet};

use crate::dom::Id;
use crate::names::{Name, Set};
use crate::run::{CONSUMING, Run};
use crate::text;

const CELLS: Set = Set::of(&[Name::TD, Name::TH]);
const GROUPS: Set = Set::of(&[Name::THEAD, Name::TBODY, Name::TFOOT]);
const MAX_SPAN: usize = 100;

/// Columns that a cell from a row above still fills, with the number of rows left.
type Spans = HashMap<usize, usize>;

/// The rows of a source table.
struct Rows {
    list: Vec<Vec<Id>>,
    captions: Vec<String>,
    width: usize,
}

impl Run<'_> {
    fn span(&self, cell: Id, name: Name) -> usize {
        let Some(value) = self.dom.get(cell, name) else {
            return 1;
        };
        if !value.is_ascii() || value.len() > 4000 {
            self.fail();
        }
        if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return 1;
        }
        value.parse().unwrap_or(MAX_SPAN).min(MAX_SPAN)
    }

    fn create_cell(&mut self, row: Id, is_header: bool) -> Id {
        let cell = self.dom.create_in(row, Name::CELL);
        if is_header {
            self.dom.set(cell, Name::ROLE, "head".into());
        }
        cell
    }

    fn fill_spanned(&mut self, spans: &mut Spans, row: Id) {
        if spans.is_empty() {
            return;
        }
        let mut column = self.dom.count(row);
        while let Some(rows) = spans.get_mut(&column) {
            *rows -= 1;
            if *rows == 0 {
                spans.remove(&column);
            }
            self.create_cell(row, false);
            column += 1;
        }
    }

    fn finish_row(&mut self, table: Id, row: Id, spans: &mut Spans, width: usize) {
        self.fill_spanned(spans, row);
        for _ in self.dom.count(row)..width {
            self.create_cell(row, false);
        }
        let is_filled = |id: Id| {
            !self.dom.is_leaf(id) || self.dom.text(id).is_some_and(|text| !text.is_empty())
        };
        if self.dom.children(row).any(is_filled) {
            self.dom.append(table, row);
        }
    }

    fn read_rows(&mut self, table: Id) -> Rows {
        let mut rows = Rows {
            list: vec![Vec::new()],
            captions: Vec::new(),
            width: 0,
        };
        for id in self.dom.child_list(table) {
            match self.dom.tag(id) {
                Name::TR => {
                    let cells: Vec<Id> = self
                        .dom
                        .children(id)
                        .filter(|id| CELLS.has(self.dom.tag(*id)))
                        .collect();
                    rows.width = rows.width.max(
                        cells
                            .iter()
                            .map(|cell| self.span(*cell, Name::COLSPAN))
                            .sum(),
                    );
                    rows.list.push(cells);
                }
                tag if CELLS.has(tag) => {
                    if let Some(row) = rows.list.last_mut() {
                        row.push(id);
                    }
                    continue;
                }
                Name::CAPTION => {
                    rows.captions
                        .push(text::strip(&self.dom.spaced_content(id)).to_owned());
                    for inner in self.dom.below(id).collect::<Vec<_>>() {
                        if self.dom.tag(inner) == Name::GRAPHIC {
                            self.dom.edit(inner).tail = None;
                        } else {
                            self.dom.edit(inner).tag = Name::DONE;
                        }
                    }
                }
                Name::TABLE => continue,
                _ => {}
            }
            self.dom.edit(id).tag = Name::DONE;
        }
        rows.width = rows.width.min(MAX_SPAN);
        rows
    }

    /// `handle_table`.
    pub fn handle_table(&mut self, source: Id, tags: Set) -> Option<Id> {
        let table = self.dom.create(Name::TABLE);
        let tags = tags.with(Set::of(&[Name::DIV]));
        self.dom.strip_tags(source, |tag| GROUPS.has(tag));
        let inner_tables = self.dom.find(source, Name::TABLE);
        let nested: HashSet<Id> = inner_tables.flat_map(|inner| self.dom.all(inner)).collect();
        let rows = self.read_rows(source);
        for caption in rows
            .captions
            .into_iter()
            .filter(|caption| !caption.is_empty())
        {
            let row = self.dom.create(Name::ROW);
            let cell = self.create_cell(row, true);
            self.dom.edit(cell).text = Some(caption.into());
            self.finish_row(table, row, &mut Spans::new(), rows.width);
        }
        let mut has_header = false;
        let mut spans = Spans::new();
        for cells in rows.list {
            let row = self.dom.create(Name::ROW);
            let mut is_header_row = false;
            for source in cells {
                let is_header = self.dom.tag(source) == Name::TH && !has_header;
                is_header_row = is_header_row || is_header;
                self.fill_spanned(&mut spans, row);
                let (columns, below) = (
                    self.span(source, Name::COLSPAN),
                    self.span(source, Name::ROWSPAN),
                );
                if below > 1 {
                    let start = self.dom.count(row);
                    spans.extend((start..start + columns).map(|column| (column, below - 1)));
                }
                let cell = self.create_cell(row, is_header);
                self.fill_cell(cell, source, &nested, tags);
                for _ in 1..columns {
                    self.create_cell(row, is_header);
                }
                self.dom.edit(source).tag = Name::DONE;
            }
            self.finish_row(table, row, &mut spans, rows.width);
            has_header = has_header || is_header_row;
        }
        (!self.dom.is_leaf(table)).then_some(table)
    }

    fn fill_cell(&mut self, cell: Id, source: Id, nested: &HashSet<Id>, tags: Set) {
        let content = if self.dom.is_leaf(source) {
            self.process_node(source)
        } else {
            Some(source)
        };
        let Some(content) = content.map(|id| self.dom.node(id)) else {
            return;
        };
        let (text, tail) = (content.text.clone(), content.tail.clone());
        (self.dom.edit(cell).text, self.dom.edit(cell).tail) = (text, tail);
        if self.dom.is_leaf(source) {
            return;
        }
        self.dom.edit(source).tag = Name::DONE;
        let mut walk = self.dom.walk_below(source, |_| true);
        while let Some(child) = walk.step(&self.dom) {
            if self.dom.tag(child) == Name::DONE {
                continue;
            }
            if nested.contains(&child) {
                self.keep_nested_tail(cell, child, nested);
                continue;
            }
            if self.separates_inline(child) && !text::is_visible(self.dom.tail(child)) {
                self.dom.create_in(cell, Name::LB);
                self.dom.edit(child).tag = Name::DONE;
                continue;
            }
            let processed = match self.dom.tag(child) {
                Name::TD | Name::TH => {
                    self.dom.edit(child).tag = Name::CELL;
                    self.handle_textnode(child, true, true)
                }
                tag if CONSUMING.has(tag) => {
                    let node = self.handle_textnode(child, true, true);
                    node.or_else(|| (!self.dom.is_leaf(child)).then_some(child))
                }
                Name::LIST => {
                    let list = self.handle_list(child).filter(|_| self.is_recall());
                    self.append_block(cell, list, child);
                    continue;
                }
                _ => self.handle_element(child, tags),
            };
            if let Some(processed) = processed {
                self.define_element(processed, cell, true);
            }
            self.dom.edit(child).tag = Name::DONE;
        }
    }

    fn keep_nested_tail(&mut self, cell: Id, child: Id, nested: &HashSet<Id>) {
        if self.dom.tag(child) != Name::TABLE {
            return;
        }
        let outer = self
            .dom
            .ancestors(child)
            .find(|id| self.dom.tag(*id) == Name::TABLE);
        match outer {
            Some(outer) if nested.contains(&outer) => {}
            Some(_) => {
                self.append_block(cell, None, child);
                self.dom.edit(child).tail = None;
            }
            None => self.fail(),
        }
    }
}
