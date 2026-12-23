//! Removes parts that consist mostly of links.

use crate::dom::{Dom, Id};
use crate::names::{Name, Set};
use crate::run::Run;
use crate::select;

const FARM_RATIO: f64 = 0.9;

/// The number of links with text, their length and how many are short.
struct Links {
    len: usize,
    count: usize,
    short: usize,
}

fn measure(dom: &Dom, links: &[Id]) -> Links {
    let mut found = Links {
        len: 0,
        count: 0,
        short: 0,
    };
    for len in links
        .iter()
        .map(|link| dom.trimmed_len(*link))
        .filter(|len| *len > 0)
    {
        found.len += len;
        found.count += 1;
        found.short += usize::from(len < 10);
    }
    found
}

fn is_paragraph_listing(dom: &Dom, links: &[Id]) -> bool {
    links.iter().all(|link| {
        dom.parent(*link).is_some_and(|parent| {
            dom.tag(parent) == Name::P && dom.find(parent, Name::REF).nth(1).is_none()
        })
    })
}

/// `link_density_test`.
fn test(dom: &Dom, id: Id, precise: bool) -> (bool, bool) {
    let links: Vec<Id> = dom.find(id, Name::REF).collect();
    if links.is_empty() || dom.find(id, Name::GRAPHIC).next().is_some() {
        return (false, false);
    }
    let len = dom.trimmed_len(id);
    if let [link] = links[..] {
        let link_len = dom.trimmed_len(link);
        if link_len > (if precise { 10 } else { 100 }) && link_len as f64 > len as f64 * 0.9 {
            return (true, false);
        }
    }
    let limit = match (dom.tag(id) == Name::P, dom.next(id).is_none()) {
        (true, true) => 60,
        (true, false) => 30,
        (false, true) => 300,
        (false, false) => 100,
    };
    if len < limit {
        let links = measure(dom, &links);
        if links.count == 0 {
            return (true, false);
        }
        let (link_len, full) = (links.len as f64, len as f64);
        let many_short = links.count > 1
            && links.short as f64 / links.count as f64 > 0.8
            && link_len > full * 0.02;
        return (link_len > full * 0.8 || many_short, true);
    }
    if links.len() > 4 {
        let found = measure(dom, &links);
        let is_farm = found.len as f64 > len as f64 * FARM_RATIO && found.len < 100 * found.count;
        return (is_farm && !is_paragraph_listing(dom, &links), false);
    }
    (false, false)
}

fn is_link_table(dom: &Dom, id: Id) -> bool {
    let links: Vec<Id> = dom.find(id, Name::REF).collect();
    if links.is_empty() {
        return false;
    }
    let len = dom.trimmed_len(id);
    len >= 200 && measure(dom, &links).len as f64 > len as f64 * if len < 1000 { 0.8 } else { 0.5 }
}

impl Run<'_> {
    /// `delete_by_link_density`.
    fn delete_link_blocks(&mut self, tree: Id, tag: Name, backtracking: bool) {
        const KEEPERS: Set = Set::of(&[Name::ITEM, Name::TD, Name::TH]);
        let precise = self.is_precise();
        let (max_len, depth) = if precise { (200, 1) } else { (100, 3) };
        let dom = &self.dom;
        let is_farm = |id: &Id| {
            let (result, short) = test(dom, *id, precise);
            let is_short = || {
                backtracking && short && dom.count(*id) >= depth && dom.trimmed_len(*id) < max_len
            };
            (result || is_short())
                && !(tag == Name::P && dom.parent_tag(*id).is_some_and(|tag| KEEPERS.has(tag)))
        };
        let farms = dom
            .all(tree)
            .filter(|id| dom.tag(*id) == tag)
            .filter(is_farm)
            .collect();
        self.delete_all(farms);
    }

    /// `prune_unwanted_sections`.
    pub fn prune_sections(&mut self, tree: Id, tags: Set, keep_teasers: bool) {
        let precise = self.is_precise();
        self.prune_noise(tree, true);
        if !tags.has(Name::GRAPHIC) {
            self.delete_all(select::captions(&self.dom, tree));
        }
        if !self.is_recall() {
            if !keep_teasers {
                self.delete_all(select::teasers(&self.dom, tree));
            }
            if precise {
                self.delete_all(self.dom.find(tree, Name::HEADER).collect());
                self.delete_all(select::links_and_borders(&self.dom, tree));
            }
        }
        for _ in 0..2 {
            self.delete_link_blocks(tree, Name::DIV, true);
            self.delete_link_blocks(tree, Name::LIST, false);
            self.delete_link_blocks(tree, Name::P, false);
        }
        if tags.has(Name::TABLE) || precise {
            let is_table =
                |id: &Id| self.dom.tag(*id) == Name::TABLE && is_link_table(&self.dom, *id);
            for table in self.dom.all(tree).filter(is_table).collect::<Vec<_>>() {
                self.dom.delete(table, false);
            }
        }
        if precise {
            while let Some(last) = self
                .dom
                .last(tree)
                .filter(|last| self.dom.tag(*last) == Name::HEAD)
            {
                self.dom.delete(last, false);
            }
            self.delete_link_blocks(tree, Name::HEAD, false);
            self.delete_link_blocks(tree, Name::QUOTE, false);
        }
        let keep_links = tags.has(Name::REF);
        self.dom.strip_tags(tree, |tag| {
            tag == Name::SPAN || tag == Name::REF && !keep_links
        });
    }
}
