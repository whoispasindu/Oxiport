//! The original's XPath expressions as functions.

use crate::dom::{Dom, Id};
use crate::flags::Flags;
use crate::names::{Name, Set};
use crate::text;

const FRAMES: Set = Set::of(&[Name::ARTICLE, Name::DIV, Name::MAIN, Name::SECTION]);
const BLOCKS: Set = Set::of(&[
    Name::DIV,
    Name::ITEM,
    Name::LIST,
    Name::P,
    Name::SECTION,
    Name::SPAN,
]);
const COMMENTS: Set = Set::of(&[Name::DIV, Name::LIST, Name::SECTION]);
const COMMENT_BLOCKS: Set = COMMENTS.with(Set::of(&[Name::DETAILS]));
const HTML_LISTS: Set = Set::of(&[Name::OL, Name::UL]);

fn class(dom: &Dom, id: Id, groups: Flags) -> bool {
    dom.attribute(id, Name::CLASS)
        .is_some_and(|attribute| attribute.flags.any(groups))
}

fn ident(dom: &Dom, id: Id, groups: Flags) -> bool {
    dom.attribute(id, Name::ID)
        .is_some_and(|attribute| attribute.flags.any(groups))
}

/// XPath's text of `@a|@b`: the attribute that comes first in the page.
fn first(dom: &Dom, id: Id, a: Name, b: Name) -> Option<&crate::dom::Attribute> {
    dom.attributes(id)
        .iter()
        .find(|attribute| attribute.name == a || attribute.name == b)
}

fn first_marked(dom: &Dom, id: Id, groups: Flags) -> bool {
    first(dom, id, Name::ID, Name::CLASS).is_some_and(|attribute| attribute.flags.any(groups))
}

fn select(dom: &Dom, top: Id, wanted: impl Fn(Id) -> bool) -> Vec<Id> {
    dom.below(top).filter(|id| wanted(*id)).collect()
}

/// `BODY_XPATH`, how many expressions there are.
pub const BODIES: usize = 5;

/// The first result of an expression in `BODY_XPATH`.
pub fn body(dom: &Dom, top: Id, expression: usize) -> Option<Id> {
    dom.below(top).find(|id| {
        let (id, tag) = (*id, dom.tag(*id));
        match expression {
            0 => {
                FRAMES.has(tag)
                    && (dom.value(id, Name::ITEMPROP) == "articleBody"
                        || ident(dom, id, Flags::ARTICLE_ID)
                        || class(dom, id, Flags::ARTICLE_CLASS))
            }
            1 => tag == Name::ARTICLE,
            2 => {
                FRAMES.has(tag)
                    && (dom.value(id, Name::ROLE) == "article"
                        || ident(dom, id, Flags::STORY_ID)
                        || class(dom, id, Flags::STORY_CLASS))
            }
            3 => {
                FRAMES.has(tag)
                    && (ident(dom, id, Flags::MAIN_ID) || class(dom, id, Flags::MAIN_CLASS))
            }
            _ => {
                tag == Name::MAIN
                    || FRAMES.has(tag)
                        && (class(dom, id, Flags::MAIN_START)
                            || ident(dom, id, Flags::MAIN_START)
                            || dom.value(id, Name::ROLE).starts_with("main"))
            }
        }
    })
}

/// `COMMENTS_XPATH`, how many expressions there are.
pub const COMMENT_SECTIONS: usize = 4;

/// The first result of an expression in `COMMENTS_XPATH`.
pub fn comment_section(dom: &Dom, top: Id, expression: usize) -> Option<Id> {
    dom.below(top).find(|id| {
        let (id, tag) = (*id, dom.tag(*id));
        COMMENTS.has(tag)
            && match expression {
                0 => {
                    first_marked(dom, id, Flags::COMMENT_LIST)
                        || class(dom, id, Flags::COMMENT_PAGE)
                }
                1 => {
                    first_marked(dom, id, Flags::COMMENT_PART)
                        || class(dom, id, Flags::COMMENT_ARTICLE)
                }
                2 => ident(dom, id, Flags::THREAD),
                _ => {
                    tag != Name::LIST
                        && (ident(dom, id, Flags::SOCIAL) || class(dom, id, Flags::COMMENT))
                }
            }
    })
}

fn is_comment_id(dom: &Dom, id: Id, others: Flags) -> bool {
    dom.attribute(id, Name::ID)
        .is_some_and(|value| value.flags.starts_comments() || value.flags.any(others))
}

fn is_comment_class(dom: &Dom, id: Id) -> bool {
    dom.attribute(id, Name::CLASS)
        .is_some_and(|value| value.flags.starts_comments() || value.flags.any(Flags::COMMENT_END))
}

/// `REMOVE_COMMENTS_XPATH`.
pub fn removed_comments(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        COMMENT_BLOCKS.has(dom.tag(id))
            && (is_comment_id(dom, id, Flags::THREAD) || is_comment_class(dom, id))
    })
}

/// `REMOVE_COMMENTS_AND_LISTS_XPATH`.
pub fn removed_comments_and_lists(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        let is_list = HTML_LISTS.has(dom.tag(id));
        let others = if is_list { Flags::COMOL } else { Flags::THREAD };
        (is_list || COMMENT_BLOCKS.has(dom.tag(id)))
            && (is_comment_id(dom, id, others) || is_comment_class(dom, id))
            && dom.find(id, Name::H1).next().is_none()
    })
}

/// The first expression of `RAW_TREE_PRUNE_XPATH`.
pub fn appended_articles(dom: &Dom, top: Id) -> Vec<Id> {
    const TAGS: Set = Set::of(&[Name::DIV, Name::SECTION, Name::ASIDE]);
    let marked = |id, groups| ident(dom, id, groups) || class(dom, id, groups);
    select(dom, top, |id| {
        TAGS.has(dom.tag(id))
            && (marked(id, Flags::MVP) || marked(id, Flags::SCROLL) && !holds_the_title(dom, id))
    })
}

fn holds_the_title(dom: &Dom, id: Id) -> bool {
    if dom.find(id, Name::H1).next().is_some() {
        return true;
    }
    let root = dom.root(id);
    let Some(title) = dom.find(id, Name::H2).next() else {
        return false;
    };
    dom.all(root).all(|other| dom.tag(other) != Name::H1)
        && dom
            .all(root)
            .take_while(|other| *other != title)
            .all(|other| {
                dom.tag(other) != Name::H2 || dom.ancestors(title).any(|above| above == other)
            })
}

/// The second expression of `RAW_TREE_PRUNE_XPATH`.
pub fn share_buttons(dom: &Dom, top: Id) -> Vec<Id> {
    const TAGS: Set = Set::of(&[Name::DIV, Name::SECTION, Name::ASIDE]);
    select(dom, top, |id| {
        TAGS.has(dom.tag(id)) && class(dom, id, Flags::ELEMENTOR)
    })
}

/// Whether an expression of `OVERALL_DISCARD_XPATH` selects the element.
pub fn is_discarded(dom: &Dom, id: Id) -> bool {
    if dom.attributes(id).is_empty() {
        return false;
    }
    BLOCKS.has(dom.tag(id))
        && (dom.get(id, Name::DATA_LP).is_some()
            || dom
                .get(id, Name::ROLE)
                .is_some_and(|role| role.contains("nav") || role.contains("Nav"))
            || dom
                .value(id, Name::DATA_COMPONENT)
                .contains("MostPopularStories")
            || first_marked(dom, id, Flags::COOKIE)
            || ident(dom, id, Flags::DISCARD_ID)
            || class(dom, id, Flags::DISCARD_CLASS))
        || is_hidden(dom, id)
}

fn is_hidden(dom: &Dom, id: Id) -> bool {
    first_marked(dom, id, Flags::REPLY)
        || first(dom, id, Name::ID, Name::STYLE)
            .is_some_and(|attribute| attribute.value.contains("hidden"))
        || dom
            .get(id, Name::STYLE)
            .is_some_and(|style| style.contains("display:none") || style.contains("display: none"))
        || ident(dom, id, Flags::HIDING_ID)
        || class(dom, id, Flags::HIDING_CLASS)
        || dom.value(id, Name::ARIA_HIDDEN) == "true"
}

/// `TEASER_DISCARD_XPATH`.
pub fn teasers(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        BLOCKS.has(dom.tag(id)) && (ident(dom, id, Flags::TEASER) || class(dom, id, Flags::TEASER))
    })
}

/// The second expression of `PRECISION_DISCARD_XPATH`.
pub fn links_and_borders(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        let marked = first(dom, id, Name::ID, Name::CLASS).is_some_and(|attribute| {
            let mut parts = attribute.value.split(text::is_space);
            parts.any(|part| {
                part.starts_with("bottom") || part.ends_with("bottom") || part == "link"
            })
        });
        BLOCKS.has(dom.tag(id)) && (marked || dom.value(id, Name::STYLE).contains("border"))
    })
}

/// `DISCARD_IMAGE_ELEMENTS`.
pub fn captions(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        BLOCKS.has(dom.tag(id))
            && (ident(dom, id, Flags::CAPTION) || class(dom, id, Flags::CAPTION))
    })
}

/// The first expression of `COMMENTS_DISCARD_XPATH`.
pub fn answer_forms(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        matches!(dom.tag(id), Name::DIV | Name::SECTION) && ident(dom, id, Flags::RESPOND)
    })
}

/// The third expression of `COMMENTS_DISCARD_XPATH`.
pub fn comment_noise(dom: &Dom, top: Id) -> Vec<Id> {
    select(dom, top, |id| {
        class(dom, id, Flags::COMMENT_NOISE)
            || dom.value(id, Name::STYLE).contains("display:none")
            || first_marked(dom, id, Flags::REPLY.or(Flags::AKISMET))
    })
}

/// `COMMENTS_DIV_TEXT_XPATH`.
pub fn comment_texts(dom: &Dom, top: Id) -> Vec<Id> {
    const INNER: Set = Set::of(&[Name::DIV, Name::P, Name::LIST]);
    select(dom, top, |id| {
        dom.tag(id) == Name::DIV && !dom.below(id).any(|id| INNER.has(dom.tag(id))) && {
            let content = dom.content(id);
            let words = content
                .split([' ', '\t', '\n', '\r'])
                .filter(|word| !word.is_empty());
            words.map(|word| text::len(word) + 1).sum::<usize>() > 80
        }
    })
}

/// Whether `BASIC_CLEAN_XPATH` selects the element.
pub fn is_basic_noise(dom: &Dom, id: Id) -> bool {
    const TAGS: Set = Set::of(&[
        Name::ASIDE,
        Name::FENCEDFRAME,
        Name::FOOTER,
        Name::SCRIPT,
        Name::STYLE,
        Name::SVG,
        Name::TEMPLATE,
    ]);
    TAGS.has(dom.tag(id))
        || dom.tag(id) == Name::DIV && first_marked(dom, id, Flags::FOOTER)
        || ident(dom, id, Flags::CONSENT)
        || class(dom, id, Flags::CONSENT)
}
