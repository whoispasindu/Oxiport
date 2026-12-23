//! The built-in copy of jusText: splits a page into blocks and keeps those that read like content.

use std::rc::Rc;

use crate::dom::{Attribute, Dom, Id};
use crate::names::{Name, Set};
use crate::run::{HEADINGS, Run};
use crate::select;
use crate::text;

const PARAGRAPHS: Set = HEADINGS.with(Set::of(&[
    Name::BODY,
    Name::BLOCKQUOTE,
    Name::CAPTION,
    Name::CENTER,
    Name::COL,
    Name::COLGROUP,
    Name::DD,
    Name::DIV,
    Name::DL,
    Name::DT,
    Name::FIELDSET,
    Name::FORM,
    Name::LEGEND,
    Name::OPTGROUP,
    Name::OPTION,
    Name::P,
    Name::PRE,
    Name::SELECT,
    Name::TABLE,
    Name::TD,
    Name::TFOOT,
    Name::TH,
    Name::THEAD,
    Name::TR,
    Name::OL,
    Name::UL,
    Name::LI,
    Name::ADDRESS,
    Name::ARTICLE,
    Name::ASIDE,
    Name::DETAILS,
    Name::DIALOG,
    Name::DIR,
    Name::FIGCAPTION,
    Name::FIGURE,
    Name::FOOTER,
    Name::HEADER,
    Name::HGROUP,
    Name::HR,
    Name::MAIN,
    Name::MENU,
    Name::NAV,
    Name::SECTION,
    Name::SUMMARY,
]));
const SKIPPED: Set = Set::of(&[
    Name::HEAD,
    Name::MARQUEE,
    Name::TEXTAREA,
    Name::IFRAME,
    Name::NOEMBED,
    Name::NOFRAMES,
    Name::DIALOG,
]);
const INLINE: Set = Set::of(&[
    Name::A,
    Name::B,
    Name::STRONG,
    Name::I,
    Name::EM,
    Name::U,
    Name::KBD,
    Name::SAMP,
    Name::TT,
    Name::VAR,
    Name::SUB,
    Name::SUP,
    Name::CODE,
    Name::DEL,
    Name::S,
    Name::STRIKE,
    Name::IMG,
]);
const IMAGE_ATTRIBUTES: Set =
    Set::of(&[Name::SRC, Name::ALT, Name::TITLE, Name::WIDTH, Name::HEIGHT]);
const LISTS: Set = Set::of(&[Name::OL, Name::UL, Name::DL]);
const LENGTH_LOW: usize = 50;
const LENGTH_HIGH: usize = 150;
const MAX_LINK_DENSITY: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Bad,
    Short,
    NearGood,
    Good,
}

#[derive(Clone)]
enum Piece {
    Text(Rc<str>),
    Open(Id),
    Close,
}

struct Block {
    text: String,
    kind: Name,
    list: usize,
    pieces: Vec<Piece>,
    class: Class,
}

/// Walks over the starts and ends of elements.
struct Events {
    top: Id,
    next: Option<(Id, bool)>,
}

impl Events {
    fn new(top: Id) -> Self {
        Events {
            top,
            next: Some((top, true)),
        }
    }

    fn step(&mut self, dom: &Dom) -> Option<(Id, bool)> {
        let (id, is_start) = self.next?;
        self.next = match (is_start, dom.first(id)) {
            (true, Some(first)) => Some((first, true)),
            (true, None) => Some((id, false)),
            (false, _) if id == self.top => None,
            (false, _) => match dom.next(id) {
                Some(next) => Some((next, true)),
                None => dom.parent(id).map(|parent| (parent, false)),
            },
        };
        Some((id, is_start))
    }

    fn skip(&mut self, id: Id) {
        self.next = Some((id, false));
    }
}

/// Every run of spaces as one space, or as one line break if it holds any.
fn normalize(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find(text::is_space) {
        let (before, after) = rest.split_at(start);
        let end = after.find(|c| !text::is_space(c)).unwrap_or(after.len());
        let (spaces, next) = after.split_at(end);
        out.push_str(before);
        out.push(if spaces.contains(['\n', '\r']) {
            '\n'
        } else {
            ' '
        });
        rest = next;
    }
    out.push_str(rest);
    out
}

fn classify(source: &str, link_len: usize, in_select: bool) -> Class {
    let len = text::len(source);
    if link_len as f64 / len as f64 > MAX_LINK_DENSITY || in_select || source.contains('\u{a9}') {
        return Class::Bad;
    }
    match len {
        len if len < LENGTH_LOW => {
            if link_len > 0 {
                Class::Bad
            } else {
                Class::Short
            }
        }
        len if len > LENGTH_HIGH => Class::Good,
        _ => Class::NearGood,
    }
}

fn nearest(classes: &[Class], skip: &[Class]) -> Vec<(Class, Class)> {
    let mut sides = vec![(Class::Bad, Class::Bad); classes.len()];
    let mut last = Class::Bad;
    for (side, class) in sides.iter_mut().zip(classes) {
        side.0 = last;
        last = if skip.contains(class) { last } else { *class };
    }
    last = Class::Bad;
    for (side, class) in sides.iter_mut().zip(classes).rev() {
        side.1 = last;
        last = if skip.contains(class) { last } else { *class };
    }
    sides
}

fn revise(blocks: &mut [Block]) {
    let classes: Vec<Class> = blocks.iter().map(|block| block.class).collect();
    let sure = nearest(&classes, &[Class::Short, Class::NearGood]);
    let any = nearest(&classes, &[Class::Short]);
    for ((block, (before, after)), near) in blocks.iter_mut().zip(sure).zip(any) {
        if block.class != Class::Short {
            continue;
        }
        let near = if before == Class::Bad { near.0 } else { near.1 };
        block.class = match (before == after, near) {
            (true, _) => before,
            (false, Class::NearGood) => Class::Good,
            _ => Class::Bad,
        };
    }
    let classes: Vec<Class> = blocks.iter().map(|block| block.class).collect();
    for (block, sides) in blocks.iter_mut().zip(nearest(&classes, &[Class::NearGood])) {
        if block.class == Class::NearGood {
            block.class = if sides == (Class::Bad, Class::Bad) {
                Class::Bad
            } else {
                Class::Good
            };
        }
    }
}

fn hides(style: &str) -> bool {
    let style = text::fold_all(style);
    style.match_indices("display").any(|(start, word)| {
        let after = style.get(start + word.len()..).unwrap_or("");
        text::lstrip(after)
            .strip_prefix(':')
            .is_some_and(|value| text::lstrip(value).starts_with("none"))
    })
}

fn is_skipped(dom: &Dom, id: Id) -> bool {
    match dom.tag(id) {
        tag if SKIPPED.has(tag) => return true,
        Name::NOSCRIPT => {
            return dom.is_leaf(id) && text::lstrip(dom.text(id).unwrap_or("")).starts_with('<');
        }
        Name::HTML | Name::BODY => return false,
        _ => {}
    }
    if matches!(
        &*dom.value(id, Name::ROLE).to_lowercase(),
        "dialog" | "alertdialog"
    ) {
        return true;
    }
    hides(dom.value(id, Name::STYLE)) && {
        let names =
            text::fold_all(&[dom.value(id, Name::CLASS), " ", dom.value(id, Name::ID)].concat());
        !["faq", "accordion", "collaps"]
            .iter()
            .any(|word| names.contains(word))
    }
}

/// The state of the walk over a page.
#[derive(Default)]
struct Splitter {
    blocks: Vec<Block>,
    pieces: Vec<Piece>,
    inline: Vec<Id>,
    opened: Vec<Id>,
    stack: Vec<Name>,
    lists: Vec<usize>,
    list_count: usize,
    link_len: usize,
    in_link: bool,
}

impl Splitter {
    fn has(&self, tag: Name) -> bool {
        self.stack.contains(&tag)
    }

    fn kind(&self) -> Name {
        let list = || {
            self.stack
                .iter()
                .find(|tag| matches!(**tag, Name::OL | Name::UL))
                .copied()
        };
        match self.stack.last() {
            Some(tag) if HEADINGS.has(*tag) => *tag,
            _ if self.has(Name::PRE) => Name::CODE,
            _ if self.has(Name::LI) || self.has(Name::DD) || self.has(Name::DT) => {
                list().unwrap_or(Name::UL)
            }
            _ if self.has(Name::BLOCKQUOTE) => Name::QUOTE,
            _ => Name::P,
        }
    }

    fn close(&mut self) {
        if !self.pieces.is_empty() {
            let texts = self.pieces.iter().filter_map(|piece| {
                if let Piece::Text(text) = piece {
                    Some(&**text)
                } else {
                    None
                }
            });
            let raw: String = texts.collect();
            let kind = self.kind();
            let text = if kind == Name::CODE {
                text::rstrip(raw.trim_start_matches(['\r', '\n'])).to_owned()
            } else {
                normalize(text::strip(&raw))
            };
            let mut pieces: Vec<Piece> = self.opened.iter().map(|id| Piece::Open(*id)).collect();
            pieces.append(&mut self.pieces);
            if !text.is_empty() {
                let class = classify(&text, self.link_len, self.has(Name::SELECT));
                let list = self.lists.first().copied().unwrap_or(0);
                self.blocks.push(Block {
                    text,
                    kind,
                    list,
                    pieces,
                    class,
                });
            }
            self.link_len = 0;
        }
        self.opened.clone_from(&self.inline);
    }

    fn start(&mut self, tag: Name, id: Id) {
        if PARAGRAPHS.has(tag) {
            self.close();
            self.stack.push(tag);
            if LISTS.has(tag) {
                self.list_count += 1;
                self.lists.push(self.list_count);
            }
        } else if tag == Name::BR {
            self.pieces.push(Piece::Text(
                if self.has(Name::PRE) { "\n" } else { " " }.into(),
            ));
        } else if INLINE.has(tag) {
            self.pieces.push(Piece::Open(id));
            self.inline.push(id);
            self.in_link = self.in_link || tag == Name::A;
        }
    }

    fn end(&mut self, tag: Name) {
        if PARAGRAPHS.has(tag) {
            self.close();
            self.stack.pop();
            if LISTS.has(tag) {
                self.lists.pop();
            }
        } else if INLINE.has(tag) {
            self.pieces.push(Piece::Close);
            self.inline.pop();
            self.in_link = self.in_link && tag != Name::A;
        }
    }

    fn add(&mut self, text: Option<&Rc<str>>) {
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return;
        };
        if !text.contains(|c| !text::is_space(c)) && !self.has(Name::PRE) {
            return self.pieces.push(Piece::Text(" ".into()));
        }
        self.pieces.push(Piece::Text(text.clone()));
        if self.in_link {
            self.link_len += text::len(&normalize(text));
        }
    }
}

impl Run<'_> {
    /// `extract_paragraphs`: the kind, the list number and the element of every block of content.
    fn extract_paragraphs(&mut self, root: Id) -> Vec<(Name, usize, Id)> {
        let mut splitter = Splitter::default();
        let mut events = Events::new(root);
        let mut skipped = None;
        while let Some((id, is_start)) = events.step(&self.dom) {
            let node = self.dom.node(id);
            if !is_start {
                if skipped != Some(id) {
                    splitter.end(node.tag);
                }
                splitter.add(node.tail.as_ref());
                continue;
            }
            if id != root && (select::is_basic_noise(&self.dom, id) || is_skipped(&self.dom, id)) {
                skipped = Some(id);
                splitter.pieces.push(Piece::Text(" ".into()));
                events.skip(id);
                continue;
            }
            splitter.start(node.tag, id);
            splitter.add(node.text.as_ref());
        }
        splitter.close();
        revise(&mut splitter.blocks);
        let good = splitter
            .blocks
            .into_iter()
            .filter(|block| block.class == Class::Good);
        good.map(|block| (block.kind, block.list, self.build_block(block)))
            .collect()
    }

    fn build_block(&mut self, block: Block) -> Id {
        let top = self.dom.create(Name::P);
        if block.kind == Name::CODE {
            self.dom.edit(top).text = Some(block.text.into());
            return top;
        }
        let mut current = top;
        for piece in block.pieces {
            match piece {
                Piece::Close => current = self.dom.parent(current).unwrap_or(top),
                Piece::Text(text) => self.dom.add_text(current, text),
                Piece::Open(source) => {
                    let tag = self.dom.tag(source);
                    let list = self
                        .dom
                        .attributes(source)
                        .iter()
                        .filter(|item| self.is_inline_attribute(tag, item));
                    let list = list.cloned().collect();
                    current = self.dom.create_in(current, tag);
                    self.dom.set_attributes(current, list);
                }
            }
        }
        top
    }

    fn is_inline_attribute(&self, tag: Name, attribute: &Attribute) -> bool {
        !attribute.value.is_empty()
            && match tag {
                Name::A => attribute.name == Name::HREF,
                Name::IMG => {
                    IMAGE_ATTRIBUTES.has(attribute.name)
                        || self.dom.names.text(attribute.name).starts_with("data-src")
                }
                _ => false,
            }
    }

    /// `justext_rescue`.
    pub fn justext(&mut self, tree: Id) -> (Id, String) {
        let body = self.dom.create(Name::BODY);
        self.html_bodies.push(body);
        let mut current: Option<(Id, usize)> = None;
        for (kind, number, block) in self.extract_paragraphs(tree) {
            if matches!(kind, Name::OL | Name::UL) {
                let list = match current.filter(|(_, list)| *list == number) {
                    Some((list, _)) => list,
                    None => {
                        let list = self.dom.create_in(body, Name::LIST);
                        let rend = self.dom.names.text(kind).into();
                        self.dom.set(list, Name::REND, rend);
                        list
                    }
                };
                current = Some((list, number));
                self.dom.edit(block).tag = Name::ITEM;
                self.dom.append(list, block);
                continue;
            }
            current = None;
            if HEADINGS.has(kind) {
                let rend = self.dom.names.text(kind).into();
                self.dom.set(block, Name::REND, rend);
            }
            self.dom.edit(block).tag = if HEADINGS.has(kind) { Name::HEAD } else { kind };
            self.dom.append(body, block);
        }
        self.convert_markup(body);
        for block in self.blocks(body) {
            if self.dom.tag(block) != Name::CODE {
                self.tidy_spacing(block);
            }
        }
        let texts: Vec<String> = self
            .blocks(body)
            .into_iter()
            .map(|block| self.dom.content(block))
            .collect();
        (body, text::trim(&texts.join(" ")))
    }

    fn blocks(&self, body: Id) -> Vec<Id> {
        let list = self.dom.children(body);
        list.flat_map(|id| {
            if self.dom.tag(id) == Name::LIST {
                self.dom.child_list(id)
            } else {
                vec![id]
            }
        })
        .collect()
    }

    fn tidy_spacing(&mut self, block: Id) {
        let mut events = Events::new(block);
        let mut last: Option<(Id, bool)> = None;
        let mut space = true;
        while let Some((id, is_start)) = events.step(&self.dom) {
            let Some(value) = self
                .dom
                .slot(id, is_start)
                .as_deref()
                .filter(|value| !value.is_empty())
            else {
                continue;
            };
            let mut value = normalize(value);
            if space {
                let before = last.and_then(|(id, is_text)| self.dom.slot(id, is_text).as_deref());
                match before.filter(|before| value.starts_with('\n') && before.ends_with(' ')) {
                    Some(before) => {
                        let short = Some(before.trim_end_matches(' ').into());
                        if let Some((id, is_text)) = last {
                            *self.dom.slot(id, is_text) = short;
                        }
                    }
                    None => value = text::lstrip(&value).to_owned(),
                }
            }
            if !value.is_empty() {
                space = text::ends_with_space(&value);
                last = Some((id, is_start));
            }
            *self.dom.slot(id, is_start) = Some(value.into());
        }
        if let Some((id, is_text)) = last {
            let slot = self.dom.slot(id, is_text);
            *slot = slot.as_deref().map(|value| text::rstrip(value).into());
        }
    }
}
