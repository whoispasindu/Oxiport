//! The pieces of a document.

/// Types of tokens. Their names are in `NAMES`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Emphasis,
    Strong,
    Link,
    Image,
    CodeSpan,
    LineBreak,
    SoftBreak,
    InlineHtml,
    Paragraph,
    Heading,
    BlankLine,
    ThematicBreak,
    BlockText,
    BlockCode,
    BlockQuote,
    BlockHtml,
    List,
    ListItem,
    Strikethrough,
    Mark,
    Insert,
    Superscript,
    Subscript,
    FootnoteRef,
    Footnotes,
    FootnoteItem,
    Table,
    TableHead,
    TableBody,
    TableRow,
    TableCell,
    DefList,
    DefListHead,
    DefListItem,
    Abbr,
    BlockMath,
    InlineMath,
    Ruby,
    BlockSpoiler,
    InlineSpoiler,
    TaskListItem,
}

/// The names of all kinds, in the same order.
pub const NAMES: [&str; 42] = [
    "text",
    "emphasis",
    "strong",
    "link",
    "image",
    "codespan",
    "linebreak",
    "softbreak",
    "inline_html",
    "paragraph",
    "heading",
    "blank_line",
    "thematic_break",
    "block_text",
    "block_code",
    "block_quote",
    "block_html",
    "list",
    "list_item",
    "strikethrough",
    "mark",
    "insert",
    "superscript",
    "subscript",
    "footnote_ref",
    "footnotes",
    "footnote_item",
    "table",
    "table_head",
    "table_body",
    "table_row",
    "table_cell",
    "def_list",
    "def_list_head",
    "def_list_item",
    "abbr",
    "block_math",
    "inline_math",
    "ruby",
    "block_spoiler",
    "inline_spoiler",
    "task_list_item",
];

/// The title of a link. References always say something about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Title {
    Missing,
    None,
    Some(String),
}

/// Where a link or an image points to.
#[derive(Clone, Debug)]
pub struct Link {
    pub url: String,
    pub title: Title,
    /// The key and the label of a reference.
    pub label: Option<(String, String)>,
}

/// What a list knows apart from its items.
#[derive(Clone, Debug)]
pub struct List {
    pub is_tight: bool,
    pub bullet: char,
    pub depth: usize,
    pub is_ordered: bool,
    pub start: Option<u64>,
}

/// The alignment of a table cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Center,
    Left,
    Right,
}

impl Align {
    pub fn name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// The attributes of a token.
#[derive(Clone, Debug)]
pub enum Attrs {
    None,
    Newlines(usize),
    /// The fence and the language of a code block. Indented code has no fence.
    Code {
        fence: Option<(char, usize)>,
        info: Option<String>,
    },
    Heading {
        level: usize,
        is_setext: bool,
        id: Option<String>,
    },
    List(Box<List>),
    Link(Box<Link>),
    Cell {
        align: Option<Align>,
        is_head: bool,
    },
    Index(usize),
    Note {
        key: String,
        index: usize,
    },
    Checked(bool),
    Title(String),
    Ruby(String),
}

/// What is inside a token. `Text` turns into children when the inline parser has seen it.
#[derive(Clone, Debug)]
pub enum Body {
    None,
    Raw(String),
    Text(String),
    Children(Vec<Token>),
}

/// One piece of a document.
#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub body: Body,
    pub attrs: Attrs,
}

impl Token {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            body: Body::None,
            attrs: Attrs::None,
        }
    }

    pub fn raw(kind: Kind, raw: impl Into<String>) -> Self {
        Self {
            body: Body::Raw(raw.into()),
            ..Self::new(kind)
        }
    }

    pub fn text(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            body: Body::Text(text.into()),
            ..Self::new(kind)
        }
    }

    pub fn parent(kind: Kind, children: Vec<Self>) -> Self {
        Self {
            body: Body::Children(children),
            ..Self::new(kind)
        }
    }

    pub fn with(self, attrs: Attrs) -> Self {
        Self { attrs, ..self }
    }
}
