//! Tag and attribute names as small numbers.

use std::collections::HashMap;
use std::sync::LazyLock;

/// A tag or attribute name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(pub u32);

macro_rules! names {
    ($($id:ident = $text:literal),* $(,)?) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u32)]
        enum Index { $($id),* }

        impl Name {
            $(#[doc = $text] pub const $id: Name = Name(Index::$id as u32);)*
        }

        const KNOWN: &[&str] = &[$($text),*];
    };
}

names! {
    A = "a", ABBR = "abbr", ACRONYM = "acronym", ADDRESS = "address", APPLET = "applet", AREA = "area",
    ARTICLE = "article", ASIDE = "aside", AUDIO = "audio", B = "b", BDI = "bdi", BDO = "bdo", BIG = "big",
    BLINK = "blink", BLOCKQUOTE = "blockquote", BODY = "body", BR = "br", BUTTON = "button", CANVAS = "canvas",
    CAPTION = "caption", CELL = "cell", CENTER = "center", CITE = "cite", CODE = "code", COL = "col",
    COLGROUP = "colgroup", DATA = "data", DATALIST = "datalist", DD = "dd", DEL = "del", DETAILS = "details",
    DFN = "dfn", DIALOG = "dialog", DIR = "dir", DIV = "div", DL = "dl", DONE = "done", DT = "dt", EM = "em",
    EMBED = "embed", FENCEDFRAME = "fencedframe", FIELDSET = "fieldset", FIGCAPTION = "figcaption",
    FIGURE = "figure", FONT = "font", FOOTER = "footer", FORM = "form", FRAME = "frame", FRAMESET = "frameset",
    GRAPHIC = "graphic", H1 = "h1", H2 = "h2", H3 = "h3", H4 = "h4", H5 = "h5", H6 = "h6", HEAD = "head",
    HEADER = "header", HGROUP = "hgroup", HI = "hi", HR = "hr", HTML = "html", I = "i", IFRAME = "iframe",
    IMG = "img", INPUT = "input", INS = "ins", ITEM = "item", KBD = "kbd", LABEL = "label", LB = "lb",
    LEGEND = "legend", LI = "li", LINK = "link", LIST = "list", MAIN = "main", MAP = "map", MARK = "mark",
    MARQUEE = "marquee", MATH = "math", MENU = "menu", MENUITEM = "menuitem", META = "meta", NAV = "nav",
    NOBR = "nobr", NOEMBED = "noembed", NOFRAMES = "noframes", NOINDEX = "noindex", NOSCRIPT = "noscript",
    OBJECT = "object", OL = "ol", OPTGROUP = "optgroup", OPTION = "option", OUTPUT = "output", P = "p",
    PARAM = "param", PICTURE = "picture", PRE = "pre", PROGRESS = "progress", Q = "q", QUOTE = "quote",
    REF = "ref", ROW = "row", RP = "rp", RT = "rt", RTC = "rtc", RUBY = "ruby", S = "s", SAMP = "samp",
    SCRIPT = "script", SECTION = "section", SELECT = "select", SMALL = "small", SOURCE = "source", SPAN = "span",
    STRIKE = "strike", STRONG = "strong", STYLE = "style", SUB = "sub", SUMMARY = "summary", SUP = "sup",
    SVG = "svg", TABLE = "table", TBODY = "tbody", TD = "td", TEMPLATE = "template", TEXTAREA = "textarea",
    TFOOT = "tfoot", TH = "th", THEAD = "thead", TIME = "time", TR = "tr", TRACK = "track", TT = "tt", U = "u",
    UL = "ul", USE = "use", VAR = "var", VIDEO = "video", WBR = "wbr", ANNOTATION = "annotation", AB = "ab",
    CLASS = "class", ID = "id", ROLE = "role", REND = "rend", TARGET = "target", SRC = "src", ALT = "alt",
    TITLE = "title", HREF = "href", LANG = "lang", TYPE = "type", WIDTH = "width", HEIGHT = "height",
    ITEMPROP = "itemprop", COLSPAN = "colspan", ROWSPAN = "rowspan", DEFERRED = "deferred",
    ENCODING = "encoding", ALTTEXT = "alttext", DISPLAY = "display", SRCSET = "srcset",
    DATA_SRC = "data-src", DATA_LAZY_SRC = "data-lazy-src", DATA_ORIGINAL = "data-original",
    DATA_SRCSET = "data-srcset", DATA_COMPONENT = "data-component", ARIA_HIDDEN = "aria-hidden",
    DATA_LP = "data-lp-replacement-content", SHADOWROOT = "shadowroot", SHADOWROOTMODE = "shadowrootmode",
    DATA_PRELOADED = "data-preloaded",
}

fn is_plain(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && name != "xmlns"
}

static INDEX: LazyLock<HashMap<&str, Name>> = LazyLock::new(|| {
    KNOWN
        .iter()
        .zip(0..)
        .map(|(text, number)| (*text, Name(number)))
        .collect()
});

/// The names that a document uses.
#[derive(Default)]
pub struct Names {
    texts: Vec<(Box<str>, bool)>,
    index: HashMap<Box<str>, Name>,
}

impl Names {
    /// The number of a name.
    pub fn get(&mut self, text: &str) -> Name {
        if let Some(name) = INDEX.get(text).or_else(|| self.index.get(text)) {
            return *name;
        }
        let name = Name((KNOWN.len() + self.texts.len()) as u32);
        self.texts.push((text.into(), is_plain(text)));
        self.index.insert(text.into(), name);
        name
    }

    fn own(&self, name: Name) -> Option<&(Box<str>, bool)> {
        self.texts.get((name.0 as usize).checked_sub(KNOWN.len())?)
    }

    /// The text of a name.
    pub fn text(&self, name: Name) -> &str {
        KNOWN
            .get(name.0 as usize)
            .copied()
            .or_else(|| self.own(name).map(|(text, _)| &**text))
            .unwrap_or("")
    }

    /// Whether the name means the same in HTML and XML.
    pub fn is_plain(&self, name: Name) -> bool {
        self.own(name).is_none_or(|(_, is_plain)| *is_plain)
    }
}

/// A fixed set of known names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Set([u64; 4]);

impl Set {
    /// Collect names.
    pub const fn of(names: &[Name]) -> Self {
        let mut bits = [0; 4];
        let mut i = 0;
        while i < names.len() {
            bits[(names[i].0 / 64) as usize] |= 1 << (names[i].0 % 64);
            i += 1;
        }
        Set(bits)
    }

    /// Whether the name belongs to the set.
    pub fn has(&self, name: Name) -> bool {
        self.0
            .get((name.0 / 64) as usize)
            .is_some_and(|bits| bits >> (name.0 % 64) & 1 == 1)
    }

    /// Both sets together.
    pub const fn with(self, other: Set) -> Self {
        let (a, b) = (self.0, other.0);
        Set([a[0] | b[0], a[1] | b[1], a[2] | b[2], a[3] | b[3]])
    }

    /// This set without the names of another.
    pub const fn without(self, other: Set) -> Self {
        let (a, b) = (self.0, other.0);
        Set([a[0] & !b[0], a[1] & !b[1], a[2] & !b[2], a[3] & !b[3]])
    }
}
