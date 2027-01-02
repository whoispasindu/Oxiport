//! HTML5 element sets, namespaces, and foreign name adjustments.

use std::borrow::Cow;

/// The HTML namespace URI.
pub const NS_HTML: &str = "http://www.w3.org/1999/xhtml";
/// The MathML namespace URI.
pub const NS_MATHML: &str = "http://www.w3.org/1998/Math/MathML";
/// The SVG namespace URI.
pub const NS_SVG: &str = "http://www.w3.org/2000/svg";

/// The namespace of a node in the ElementTree builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Namespace {
    None,
    Html,
    MathMl,
    Svg,
}

impl Namespace {
    /// Returns the namespace URI string, or `None` when unnamespaced.
    pub fn uri(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Html => Some(NS_HTML),
            Self::MathMl => Some(NS_MATHML),
            Self::Svg => Some(NS_SVG),
        }
    }

    /// Returns the namespace used in `nameTuple` (`None` counts as HTML).
    pub fn effective(self) -> Self {
        match self {
            Self::None => Self::Html,
            other => other,
        }
    }

    /// Returns the URI string used in `nameTuple`.
    pub fn effective_uri(self) -> &'static str {
        match self {
            Self::None | Self::Html => NS_HTML,
            Self::MathMl => NS_MATHML,
            Self::Svg => NS_SVG,
        }
    }
}

/// Whether `c` is an HTML space character.
pub fn is_space_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{000C}' | ' ' | '\r')
}

/// Whether `text` contains at least one non-space character.
pub fn has_non_space(text: &str) -> bool {
    text.chars().any(|c| !is_space_char(c))
}

/// Lowercases ASCII uppercase letters only, matching `translate(asciiUpper2Lower)`.
pub fn ascii_lower(text: &str) -> Cow<'_, str> {
    if text.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(text.to_ascii_lowercase())
    } else {
        Cow::Borrowed(text)
    }
}

/// Compares `text` (with ASCII A-Z lowered) to an already-lowercase string.
pub fn eq_ascii_lower(text: &str, lower: &str) -> bool {
    text.len() == lower.len()
        && text
            .bytes()
            .zip(lower.bytes())
            .all(|(a, b)| a.to_ascii_lowercase() == b)
}

/// Whether `(ns, name)` is in `constants.scopingElements`.
pub fn is_scoping(ns: Namespace, name: &str) -> bool {
    match ns.effective() {
        Namespace::Html => matches!(
            name,
            "applet" | "caption" | "html" | "marquee" | "object" | "table" | "td" | "th"
        ),
        Namespace::MathMl => matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml"),
        Namespace::Svg => matches!(name, "foreignObject" | "desc" | "title"),
        Namespace::None => false,
    }
}

/// Whether `(ns, name)` is in `constants.specialElements`.
pub fn is_special(ns: Namespace, name: &str) -> bool {
    match ns.effective() {
        Namespace::Html => matches!(
            name,
            "address"
                | "applet"
                | "area"
                | "article"
                | "aside"
                | "base"
                | "basefont"
                | "bgsound"
                | "blockquote"
                | "body"
                | "br"
                | "button"
                | "caption"
                | "center"
                | "col"
                | "colgroup"
                | "command"
                | "dd"
                | "details"
                | "dir"
                | "div"
                | "dl"
                | "dt"
                | "embed"
                | "fieldset"
                | "figure"
                | "footer"
                | "form"
                | "frame"
                | "frameset"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "head"
                | "header"
                | "hr"
                | "html"
                | "iframe"
                | "image"
                | "img"
                | "input"
                | "isindex"
                | "li"
                | "link"
                | "listing"
                | "marquee"
                | "menu"
                | "meta"
                | "nav"
                | "noembed"
                | "noframes"
                | "noscript"
                | "object"
                | "ol"
                | "p"
                | "param"
                | "plaintext"
                | "pre"
                | "script"
                | "section"
                | "select"
                | "style"
                | "table"
                | "tbody"
                | "td"
                | "textarea"
                | "tfoot"
                | "th"
                | "thead"
                | "title"
                | "tr"
                | "ul"
                | "wbr"
                | "xmp"
        ),
        Namespace::Svg => name == "foreignObject",
        Namespace::MathMl | Namespace::None => false,
    }
}

/// Whether `name` is an HTML heading tag (`h1` through `h6`).
pub fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Whether `name` is in `constants.tableInsertModeElements`.
pub fn is_table_insert_mode(name: &str) -> bool {
    matches!(name, "table" | "tbody" | "tfoot" | "thead" | "tr")
}

/// Whether `name` is closed by `generateImpliedEndTags`.
pub fn is_implied_end_tag(name: &str) -> bool {
    matches!(
        name,
        "dd" | "dt" | "li" | "option" | "optgroup" | "p" | "rp" | "rt"
    )
}

/// Whether `(ns, name)` is in `constants.mathmlTextIntegrationPointElements`.
pub fn is_mathml_text_integration_point(ns: Namespace, name: &str) -> bool {
    ns == Namespace::MathMl && matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext")
}

/// Whether `name` is in `InForeignContentPhase.breakoutElements`.
pub fn is_breakout_element(name: &str) -> bool {
    matches!(
        name,
        "b" | "big"
            | "blockquote"
            | "body"
            | "br"
            | "center"
            | "code"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "em"
            | "embed"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "head"
            | "hr"
            | "i"
            | "img"
            | "li"
            | "listing"
            | "menu"
            | "meta"
            | "nobr"
            | "ol"
            | "p"
            | "pre"
            | "ruby"
            | "s"
            | "small"
            | "span"
            | "strong"
            | "strike"
            | "sub"
            | "sup"
            | "table"
            | "tt"
            | "u"
            | "ul"
            | "var"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adjust::{
        adjust_foreign_attribute, adjust_mathml_attribute, adjust_svg_attribute,
        adjust_svg_tag_name,
    };

    #[test]
    fn namespace_and_adjustments() {
        assert_eq!(Namespace::None.effective(), Namespace::Html);
        assert_eq!(Namespace::None.uri(), None);
        assert_eq!(Namespace::Html.uri(), Some(NS_HTML));
        assert!(is_scoping(Namespace::None, "table"));
        assert!(is_special(Namespace::Svg, "foreignObject"));
        assert!(!is_special(Namespace::MathMl, "mi"));
        assert_eq!(adjust_svg_tag_name("clippath"), Some("clipPath"));
        assert_eq!(adjust_svg_attribute("viewbox"), Some("viewBox"));
        assert_eq!(
            adjust_mathml_attribute("definitionurl"),
            Some("definitionURL")
        );
        assert_eq!(
            adjust_foreign_attribute("xlink:href"),
            Some("{http://www.w3.org/1999/xlink}href")
        );
        assert!(eq_ascii_lower("Text/HTML", "text/html"));
        assert!(!eq_ascii_lower("text/xml", "text/html"));
    }
}
