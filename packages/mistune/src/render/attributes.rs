//! Attributes of HTML tags.

use crate::text::{escape_into, safe_into};
use crate::token::{Link, Title};

/// Adds an attribute, `HTMLRenderer.render_attrs`.
pub fn attribute(made: &mut String, name: &str, value: &str) {
    made.push(' ');
    made.push_str(name);
    made.push_str("=\"");
    safe_into(made, value);
    made.push('"');
}

/// Adds the title of a link if it has one.
pub fn title(made: &mut String, link: &Link) {
    if let Title::Some(title) = &link.title
        && !title.is_empty()
    {
        attribute(made, "title", title);
    }
}

/// Adds the start of an abbreviation.
pub fn abbreviation(made: &mut String, title: &str) {
    if title.is_empty() {
        made.push_str("<abbr>");
        return;
    }
    made.push_str("<abbr title=\"");
    escape_into(made, title);
    made.push_str("\">");
}
