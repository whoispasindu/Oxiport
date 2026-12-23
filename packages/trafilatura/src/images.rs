//! Finds the source of images.

use std::rc::Rc;

use crate::dom::{Dom, Id};
use crate::names::Name;
use crate::run::Run;
use crate::text;

const PLACEHOLDERS: [&str; 7] = [
    "blank",
    "dummy",
    "spacer",
    "placeholder",
    "pixel",
    "1x1",
    "transparent",
];
const EXTENSIONS: [&str; 9] = [
    "avif", "bmp", "gif", "heic", "heif", "jpg", "jpeg", "png", "webp",
];

/// `is_image_file`.
fn is_image_file(source: &str) -> bool {
    if source.len() > 8192 && text::len(source) > 8192 {
        return false;
    }
    source.match_indices('.').any(|(dot, _)| {
        let (before, after) = source.split_at(dot);
        let after = &after[1..];
        !before.is_empty()
            && !text::ends_with_space(before)
            && EXTENSIONS.iter().any(|end| has_extension(after, end))
    })
}

fn has_extension(after: &str, extension: &str) -> bool {
    let mut rest = after.chars();
    extension
        .chars()
        .all(|c| rest.next().is_some_and(|other| text::fold(other) == c))
        && !rest.next().is_some_and(text::is_word)
}

fn is_placeholder(source: &str) -> bool {
    let path = source.split('?').next().unwrap_or("");
    let file = path.rsplit('/').next().unwrap_or("").to_lowercase();
    PLACEHOLDERS.iter().any(|name| file.starts_with(name))
}

/// `image_src`.
pub fn source(dom: &Dom, id: Id) -> Option<Rc<str>> {
    let mut placeholder = None;
    for name in [
        Name::DATA_SRC,
        Name::DATA_LAZY_SRC,
        Name::DATA_ORIGINAL,
        Name::SRC,
    ] {
        let source = text::strip(dom.value(id, name));
        if is_image_file(source) {
            if name == Name::SRC && is_placeholder(source) {
                placeholder = Some(Rc::from(source));
                continue;
            }
            return Some(source.into());
        }
    }
    let name = |attribute: &crate::dom::Attribute| dom.names.text(attribute.name);
    let is_set = |name: &str| name.contains("srcset");
    let list = dom.attributes(id);
    let lazy = list
        .iter()
        .filter(|item| name(item).starts_with("data-src") && !is_set(name(item)));
    if let Some(found) = lazy
        .map(|item| &item.value)
        .find(|value| is_image_file(value))
    {
        return Some(found.clone());
    }
    let known = [Name::DATA_SRCSET, Name::SRCSET];
    let others = list
        .iter()
        .filter(|item| is_set(name(item)) && !known.contains(&item.name))
        .map(|item| &*item.value);
    let mut urls = known
        .iter()
        .map(|name| dom.value(id, *name))
        .chain(others)
        .flat_map(text::words)
        .map(|url| url.trim_end_matches(','));
    urls.find(|url| is_image_file(url))
        .map(Rc::from)
        .or(placeholder)
}

impl Run<'_> {
    /// `handle_image`: a new element with the source and the texts of an image.
    pub fn handle_image(&mut self, id: Id) -> Option<Id> {
        let mut link = source(&self.dom, id)?;
        if !link.starts_with("http") {
            if let Some(url) = &self.options.url {
                link = self
                    .call::<String>("urljoin", (url, &*link))
                    .unwrap_or_default()
                    .into();
            } else if let Some(rest) = link.strip_prefix("//") {
                link = ["http://", rest].concat().into();
            }
        }
        let image = self.dom.create(self.dom.tag(id));
        self.dom.set(image, Name::SRC, link);
        for name in [Name::ALT, Name::TITLE] {
            if let Some(value) = self
                .dom
                .get(id, name)
                .filter(|value| !value.is_empty())
                .cloned()
            {
                self.dom.set(image, name, value);
            }
        }
        self.dom.edit(image).tail = self.dom.node(id).tail.clone();
        Some(image)
    }

    /// Give an image the attributes that `handle_image` finds.
    pub fn refine_image(&mut self, id: Id) -> bool {
        let image = self.handle_image(id);
        if let Some(image) = image {
            self.dom.share_attributes(id, image);
        }
        image.is_some()
    }
}
