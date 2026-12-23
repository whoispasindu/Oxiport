//! The parts of Markdown that work on plain text: escapes, emphasis and code.

use crate::text;

const SPECIAL: [char; 7] = ['*', '_', '`', '~', '[', ']', '<'];

/// How `<hi>` elements are marked.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// `**`.
    Bold,
    /// `*`.
    Italic,
    /// A code span.
    Code,
    /// An HTML tag.
    Tag(&'static str),
    /// Not at all.
    Plain,
}

impl Marker {
    /// The marker of a `rend` value.
    pub fn of(rend: &str) -> Self {
        match rend {
            "#b" => Marker::Bold,
            "#i" => Marker::Italic,
            "#t" => Marker::Code,
            "#u" => Marker::Tag("u"),
            "#sup" => Marker::Tag("sup"),
            "#sub" => Marker::Tag("sub"),
            _ => Marker::Plain,
        }
    }

    /// A bit for the markers of `HI_FORMATTING`.
    pub fn bit(self) -> u8 {
        match self {
            Marker::Bold => 1,
            Marker::Italic => 2,
            Marker::Code => 4,
            _ => 0,
        }
    }

    /// Whether two neighbours with this marker become one.
    pub fn is_mergeable(self) -> bool {
        self.bit() != 0 || self == Marker::Tag("u")
    }

    /// Mark a text.
    pub fn wrap(self, text: String) -> String {
        match self {
            Marker::Bold => wrap(&text, "**", "**"),
            Marker::Italic => wrap(&text, "*", "*"),
            Marker::Code => code_span(&text),
            Marker::Tag(tag) => wrap(&text, &format!("<{tag}>"), &format!("</{tag}>")),
            Marker::Plain => text,
        }
    }
}

/// `_md_wrap`.
pub fn wrap(source: &str, open: &str, close: &str) -> String {
    let stripped = text::strip(source);
    if stripped.is_empty() {
        return source.to_owned();
    }
    let start = source.len() - text::lstrip(source).len();
    let (before, rest) = source.split_at(start);
    let after = &rest[stripped.len()..];
    [before, open, stripped, close, after].concat()
}

/// `_code_fence`.
fn fence(source: &str, minimum: usize) -> String {
    let (mut len, mut run) = (minimum, 0);
    for c in source.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        if run >= len {
            len = run + 1;
        }
    }
    "`".repeat(len)
}

/// `_md_code`.
pub fn code_span(source: &str) -> String {
    let stripped = text::strip(source);
    let mut fence = fence(stripped, 1);
    let mut close = fence.clone();
    if stripped.starts_with('`') || stripped.ends_with('`') {
        fence.push(' ');
        close.insert(0, ' ');
    }
    wrap(source, &fence, &close)
}

/// A fenced code block.
pub fn code_block(source: &str, language: &str) -> String {
    let fence = fence(source, 3);
    [&fence, language, "\n", source, "\n", &fence, "\n"].concat()
}

/// `_escape_inline_specials`, nothing if the text stays as it is.
pub fn escape(source: &str) -> Option<String> {
    if !source.contains(SPECIAL) {
        return None;
    }
    let mut out = String::with_capacity(source.len() + 16);
    let mut slashes = 0;
    for c in source.chars() {
        if SPECIAL.contains(&c) {
            out.extend(std::iter::repeat_n('\\', slashes + 1));
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        out.push(c);
    }
    Some(out)
}

fn ends_marker(rest: &str) -> bool {
    rest.is_empty() || rest == "\n" || rest.starts_with([' ', '\t'])
}

/// Where `_escape_block_start` puts a backslash.
pub fn block_start(source: &str) -> Option<usize> {
    let marker = source.trim_start_matches(' ');
    let indent = source.len() - marker.len();
    let first = marker.chars().next()?;
    let place = match first {
        '>' => 0,
        '-' | '+' if ends_marker(&marker[1..]) => 0,
        '#' => {
            let rest = marker.trim_start_matches('#');
            if marker.len() - rest.len() > 6 || !ends_marker(rest) {
                return None;
            }
            0
        }
        first if text::is_decimal(first) => {
            let rest = marker.trim_start_matches(text::is_decimal);
            let digits = &marker[..marker.len() - rest.len()];
            let after = rest.strip_prefix(['.', ')'])?;
            if text::len(digits) > 9 || !ends_marker(after) {
                return None;
            }
            digits.len()
        }
        _ => return None,
    };
    (indent <= 3).then_some(indent + place)
}
