//! `tree_cleaning` and the removal of unwanted sections.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::dom::{Id, filled, join};
use crate::images;
use crate::names::{Name, Set};
use crate::run::Run;
use crate::select;
use crate::text;

const CLEANED: Set = Set::of(&[
    Name::ASIDE,
    Name::EMBED,
    Name::FENCEDFRAME,
    Name::FOOTER,
    Name::HEAD,
    Name::IFRAME,
    Name::MENU,
    Name::OBJECT,
    Name::SCRIPT,
    Name::APPLET,
    Name::AUDIO,
    Name::CANVAS,
    Name::FIGURE,
    Name::MAP,
    Name::PICTURE,
    Name::SVG,
    Name::VIDEO,
    Name::AREA,
    Name::BLINK,
    Name::BUTTON,
    Name::DATALIST,
    Name::DIALOG,
    Name::FRAME,
    Name::FRAMESET,
    Name::FIELDSET,
    Name::LINK,
    Name::INPUT,
    Name::LABEL,
    Name::LEGEND,
    Name::MARQUEE,
    Name::MATH,
    Name::MENUITEM,
    Name::NAV,
    Name::NOINDEX,
    Name::NOSCRIPT,
    Name::OPTGROUP,
    Name::OPTION,
    Name::OUTPUT,
    Name::PARAM,
    Name::PROGRESS,
    Name::RP,
    Name::RT,
    Name::RTC,
    Name::SELECT,
    Name::SOURCE,
    Name::STYLE,
    Name::TRACK,
    Name::TEXTAREA,
    Name::TIME,
    Name::USE,
]);
const STRIPPED: Set = Set::of(&[
    Name::ABBR,
    Name::ACRONYM,
    Name::ADDRESS,
    Name::BDI,
    Name::BDO,
    Name::BIG,
    Name::CITE,
    Name::DATA,
    Name::DFN,
    Name::FONT,
    Name::HGROUP,
    Name::IMG,
    Name::INS,
    Name::MARK,
    Name::META,
    Name::NOBR,
    Name::RUBY,
    Name::SMALL,
    Name::TBODY,
    Name::TEMPLATE,
    Name::TFOOT,
    Name::THEAD,
    Name::WBR,
]);
const CUT_EMPTY: Set = Set::of(&[
    Name::ARTICLE,
    Name::B,
    Name::BLOCKQUOTE,
    Name::DD,
    Name::DIV,
    Name::DT,
    Name::EM,
    Name::H1,
    Name::H2,
    Name::H3,
    Name::H4,
    Name::H5,
    Name::H6,
    Name::I,
    Name::LI,
    Name::MAIN,
    Name::P,
    Name::PRE,
    Name::Q,
    Name::SECTION,
    Name::SPAN,
    Name::STRONG,
]);
const IMAGE_PARENTS: Set = Set::of(&[Name::FIGURE, Name::PICTURE, Name::SOURCE]);
const TABLES: Set = Set::of(&[Name::TABLE, Name::TD, Name::TH, Name::TR]);
const ALTERNATES: Set = Set::of(&[Name::NOSCRIPT, Name::FENCEDFRAME]);
const UNDO_MAX_WORDS: usize = 50;

impl Run<'_> {
    /// `tree_cleaning`.
    pub fn clean_tree(&mut self, tree: Id) -> Id {
        self.recover_math(tree);
        let (mut cleaned, mut stripped) = (CLEANED, STRIPPED);
        if self.options.tables {
            self.prepare_tables(tree);
        } else {
            cleaned = cleaned.with(TABLES);
        }
        if self.options.images {
            cleaned = cleaned.without(IMAGE_PARENTS);
            stripped = stripped.without(Set::of(&[Name::IMG]));
            self.save_noscript_images(tree);
        }
        let is_shown = |id| {
            [Name::SHADOWROOTMODE, Name::SHADOWROOT]
                .iter()
                .any(|name| self.dom.get(id, *name).is_some())
        };
        let templates: Vec<Id> = self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::TEMPLATE)
            .collect();
        for template in templates
            .into_iter()
            .filter(|id| !is_shown(*id))
            .collect::<Vec<_>>()
        {
            self.dom.delete(template, true);
        }
        self.dom.strip_tags(tree, |tag| stripped.has(tag));
        let tree = self.remove_noise(tree, cleaned);
        if self
            .dom
            .below(tree)
            .any(|id| self.is_prefixed(self.dom.tag(id)))
        {
            let prefixed: HashSet<Name> = self
                .dom
                .below(tree)
                .map(|id| self.dom.tag(id))
                .filter(|tag| self.is_prefixed(*tag))
                .collect();
            self.dom.strip_tags(tree, |tag| prefixed.contains(&tag));
        }
        self.handle_forms(tree);
        let keep_tail = !self.is_precise();
        for id in self
            .dom
            .below(tree)
            .filter(|id| self.is_cut(*id))
            .collect::<Vec<_>>()
        {
            self.dom.delete(id, keep_tail);
        }
        tree
    }

    fn is_prefixed(&self, tag: Name) -> bool {
        self.dom.names.text(tag).contains(':')
    }

    fn is_cut(&self, id: Id) -> bool {
        CUT_EMPTY.has(self.dom.tag(id)) && self.dom.text(id).is_none() && self.dom.is_leaf(id)
    }

    fn recover_math(&mut self, tree: Id) {
        for id in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::MATH)
            .collect::<Vec<_>>()
        {
            let source = self
                .dom
                .find(id, Name::ANNOTATION)
                .find(|id| self.dom.value(*id, Name::ENCODING) == "application/x-tex");
            let latex = text::trim(match source {
                Some(source) => self.dom.text(source).unwrap_or(""),
                None => self.dom.value(id, Name::ALTTEXT),
            });
            if latex.is_empty() {
                continue;
            }
            let (open, close) = if self.dom.value(id, Name::DISPLAY) == "block" {
                ("\\[", "\\]")
            } else {
                ("\\(", "\\)")
            };
            let tail = [open, &latex, close, self.dom.tail(id).unwrap_or("")].concat();
            self.dom.edit(id).tail = Some(tail.into());
        }
    }

    fn prepare_tables(&mut self, tree: Id) {
        for id in self.dom.all(tree).collect::<Vec<_>>() {
            let is_layout = match self.dom.tag(id) {
                Name::FIGURE => self.dom.find(id, Name::TABLE).next().is_some(),
                Name::TABLE => matches!(self.dom.value(id, Name::ROLE), "presentation" | "none"),
                _ => false,
            };
            if is_layout {
                self.dom.edit(id).tag = Name::DIV;
            }
        }
        for id in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::TFOOT)
            .collect::<Vec<_>>()
        {
            if let Some(parent) = self
                .dom
                .parent(id)
                .filter(|parent| self.dom.tag(*parent) == Name::TABLE)
            {
                self.dom.append(parent, id);
            }
        }
        for head in self.dom.find(tree, Name::THEAD).collect::<Vec<_>>() {
            for row in self.dom.child_list(head) {
                for cell in self.dom.child_list(row) {
                    if self.dom.tag(row) == Name::TR && self.dom.tag(cell) == Name::TD {
                        self.dom.edit(cell).tag = Name::TH;
                    }
                }
            }
        }
    }

    fn save_noscript_images(&mut self, tree: Id) {
        const NOSCRIPT: Set = Set::of(&[Name::NOSCRIPT]);
        let mut seen: HashMap<Id, HashSet<Option<Rc<str>>>> = HashMap::new();
        for noscript in self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::NOSCRIPT)
            .collect::<Vec<_>>()
        {
            let Some(parent) = self.dom.parent(noscript) else {
                return self.fail();
            };
            let dom = &mut self.dom;
            let present = seen.entry(parent).or_insert_with(|| {
                let images = dom
                    .find(parent, Name::IMG)
                    .filter(|id| !dom.is_inside(*id, NOSCRIPT));
                images.map(|id| images::source(dom, id)).collect()
            });
            for image in dom.find(noscript, Name::IMG).collect::<Vec<_>>() {
                let source = images::source(dom, image);
                if source.is_some()
                    && !present.contains(&source)
                    && dom.value(image, Name::WIDTH) != "1"
                {
                    dom.edit(image).tail = None;
                    dom.insert_before(noscript, image);
                    present.insert(source);
                }
            }
        }
    }

    fn remove_noise(&mut self, tree: Id, cleaned: Set) -> Id {
        let loses_all = {
            let is_paragraph =
                |id: &Id| self.dom.tag(*id) == Name::P && !self.dom.is_inside(*id, ALTERNATES);
            let mut paragraphs = self.dom.all(tree).filter(is_paragraph).peekable();
            paragraphs.peek().is_some() && paragraphs.all(|id| self.dom.is_inside(id, cleaned))
        };
        let backup = loses_all.then(|| self.dom.copy(tree));
        self.dom.strip_elements(tree, |tag| cleaned.has(tag), false);
        let Some(backup) = backup else { return tree };
        let mut words = 0;
        self.dom
            .each_text(tree, |text| words += text::words(text).count());
        if !self.is_recall() && words >= UNDO_MAX_WORDS {
            return tree;
        }
        if !self.options.tables && !self.is_recall() {
            self.dom.strip_tags(backup, |tag| TABLES.has(tag));
        }
        backup
    }

    fn handle_forms(&mut self, tree: Id) {
        let forms: Vec<Id> = self
            .dom
            .all(tree)
            .filter(|id| self.dom.tag(*id) == Name::FORM)
            .collect();
        if forms.is_empty() {
            return;
        }
        let total = self.dom.content_len(tree);
        for form in forms {
            if self.dom.content_len(form) * 2 > total {
                self.dom.edit(form).tag = Name::DIV;
            } else {
                self.dom.delete(form, true);
            }
        }
    }

    /// `prune_unwanted_nodes` without a backup.
    pub fn delete_all(&mut self, list: Vec<Id>) {
        for id in list {
            self.dom.delete(id, true);
        }
    }

    /// `prune_unwanted_nodes` with `OVERALL_DISCARD_XPATH`; `guarded` keeps all if too much text would go.
    pub fn prune_noise(&mut self, tree: Id, guarded: bool) {
        let (mut found, mut removed) = (Vec::new(), 0);
        let mut current = self.dom.first(tree);
        while let Some(id) = current {
            if select::is_discarded(&self.dom, id) {
                found.push(id);
                removed += if guarded { self.dom.content_len(id) } else { 0 };
                current = self.dom.after_subtree(tree, id);
            } else {
                current = self
                    .dom
                    .first(id)
                    .or_else(|| self.dom.after_subtree(tree, id));
            }
        }
        if found.is_empty() {
            return;
        }
        if !guarded || {
            let len = self.dom.content_len(tree);
            (len - removed) * 7 > len
        } {
            self.delete_all(found);
        }
    }

    /// The text before an element gets more text.
    pub fn move_tail_back(&mut self, id: Id) {
        let Some(tail) = filled(&self.dom.node(id).tail).cloned() else {
            return;
        };
        let slot = match (self.dom.previous(id), self.dom.parent(id)) {
            (Some(previous), _) => &mut self.dom.edit(previous).tail,
            (None, Some(parent)) => &mut self.dom.edit(parent).text,
            (None, None) => return,
        };
        *slot = join(slot.as_deref(), Some(&tail));
        self.dom.edit(id).tail = None;
    }
}
