//! What one `Markdown` object does.

use std::str::FromStr;
use std::sync::atomic::{AtomicU16, Ordering};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::blocks::Rule;
use crate::convert::PythonSide;
use crate::inline::InlineRule;
use crate::render::Found;
use crate::token::NAMES;

/// `core.DEFAULT_MAX_NESTED_LEVEL`.
pub const DEFAULT_LEVEL: usize = 20;

/// What happens to the tokens between parsing and rendering.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hook {
    TaskLists,
    Toc { min: i64, max: i64 },
}

/// What a conversion makes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    Html,
    Tokens,
    /// Tokens for a renderer that is written in Python.
    Unrendered,
}

/// Who renders a kind of token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Maker {
    Rust,
    /// A method of the renderer.
    Method,
    /// Whatever `BaseRenderer._get_method` finds.
    Registered,
}

/// Lists of rules that the original would have made a pattern for. It keeps those even if a rule changes later.
#[derive(Clone, Copy, Debug)]
pub enum Used {
    Quote,
    List,
    DeepQuote,
    DeepList,
    DeepSpoiler,
    QuoteStart,
    QuoteBreak,
    Setext,
    Inline,
    InlineText,
    Blocks,
}

/// The rules and options of a `Markdown` object.
#[pyclass(frozen, module = "oxiport_mistune._core")]
#[derive(Debug)]
pub struct Plan {
    pub rules: Vec<Rule>,
    pub quote_rules: Vec<Rule>,
    pub list_rules: Vec<Rule>,
    pub max_block_level: usize,
    pub has_spoiler: bool,
    /// The bytes that end plain text.
    pub triggers: Vec<bool>,
    /// The inline rules that can begin with a byte.
    pub inline_by_first: Vec<Vec<InlineRule>>,
    pub max_inline_level: usize,
    pub has_emphasis: bool,
    pub has_abbreviations: bool,
    pub hooks: Vec<Hook>,
    /// How often the footnotes are added.
    pub notes: usize,
    pub output: Output,
    pub makers: Vec<Maker>,
    /// One bit for each of `Used`.
    used: AtomicU16,
}

/// The rules of a block parser, those for quotes and lists, the most levels and whether there are spoilers.
#[derive(FromPyObject)]
struct Blocks(Vec<String>, Vec<String>, Vec<String>, usize, bool);

#[pymethods]
impl Plan {
    #[new]
    fn new(
        blocks: Blocks,
        inline: (Vec<String>, usize, bool),
        hooks: Vec<Option<(i64, i64)>>,
        notes: usize,
        output: &str,
        makers: (Vec<String>, Vec<String>),
    ) -> PyResult<Self> {
        let Blocks(rules, quote_rules, list_rules, max_block_level, has_spoiler) = blocks;
        let (inline_rules, max_inline_level, has_abbreviations) = inline;
        let inline_rules: Vec<InlineRule> = parse_all(&inline_rules)?;
        let hooks = hooks.into_iter().map(|toc| match toc {
            Some((min, max)) => Hook::Toc { min, max },
            None => Hook::TaskLists,
        });
        let (methods, registered) = makers;
        let maker = |name: &&str| {
            let has = |names: &[String]| names.iter().any(|each| each == name);
            match (has(&methods), has(&registered)) {
                (true, _) => Maker::Method,
                (_, true) => Maker::Registered,
                _ => Maker::Rust,
            }
        };
        Ok(Self {
            rules: parse_all(&rules)?,
            quote_rules: parse_all(&quote_rules)?,
            list_rules: parse_all(&list_rules)?,
            max_block_level,
            has_spoiler,
            triggers: (0..=u8::MAX)
                .map(|byte| inline_rules.iter().any(|rule| rule.is_trigger(byte)))
                .collect(),
            inline_by_first: (0..=u8::MAX)
                .map(|byte| by_first(&inline_rules, byte))
                .collect(),
            max_inline_level,
            has_emphasis: inline_rules.contains(&InlineRule::Emphasis),
            has_abbreviations,
            hooks: hooks.collect(),
            notes,
            output: match output {
                "html" => Output::Html,
                "tokens" => Output::Tokens,
                _ => Output::Unrendered,
            },
            makers: NAMES.iter().map(maker).collect(),
            used: AtomicU16::new(0),
        })
    }

    /// The numbers of the lists of rules that were in use.
    fn used(&self) -> Vec<u8> {
        let used = self.used.load(Ordering::Relaxed);
        (0..16).filter(|bit| used >> bit & 1 == 1).collect()
    }

    /// Convert a text.
    ///
    /// Gives nothing if the original code has to do it. Otherwise gives the result, what the state has to look like
    /// if there are references to add to, and where to go on if a function has changed the object.
    fn run<'py>(
        &self,
        py: Python<'py>,
        text: &Bound<'py, PyString>,
        references: Option<Bound<'py, PyDict>>,
        found: Option<Found>,
        renderer: Option<PythonSide<'py>>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.run_text(py, text, references, found, renderer)
    }
}

impl Plan {
    pub fn mark(&self, used: Used) {
        let bit = 1 << used as u8;
        if self.used.load(Ordering::Relaxed) & bit == 0 {
            self.used.fetch_or(bit, Ordering::Relaxed);
        }
    }
}

fn by_first(rules: &[InlineRule], byte: u8) -> Vec<InlineRule> {
    let rules = rules.iter().copied();
    rules.filter(|rule| rule.starts_with(byte)).collect()
}

fn parse_all<R: FromStr<Err = PyErr>>(names: &[String]) -> PyResult<Vec<R>> {
    names.iter().map(|name| name.parse()).collect()
}

impl FromStr for Rule {
    type Err = PyErr;

    fn from_str(name: &str) -> PyResult<Self> {
        Ok(match name {
            "blank_line" => Self::BlankLine,
            "atx_heading" => Self::AtxHeading,
            "setex_heading" => Self::SetextHeading,
            "fenced_code" => Self::FencedCode,
            "indent_code" => Self::IndentCode,
            "thematic_break" => Self::ThematicBreak,
            "ref_link" => Self::RefLink,
            "block_quote" => Self::BlockQuote,
            "list" => Self::List,
            "block_html" => Self::BlockHtml,
            "raw_html" => Self::RawHtml,
            "table" => Self::Table,
            "nptable" => Self::NpTable,
            "def_list" => Self::DefList,
            "ref_footnote" => Self::RefFootnote,
            "ref_abbr" => Self::RefAbbr,
            "block_math" => Self::BlockMath,
            _ => return Err(PyValueError::new_err("unknown rule")),
        })
    }
}

impl FromStr for InlineRule {
    type Err = PyErr;

    fn from_str(name: &str) -> PyResult<Self> {
        Ok(match name {
            "escape" => Self::Escape,
            "codespan" => Self::CodeSpan,
            "emphasis" => Self::Emphasis,
            "link" => Self::Link,
            "link_close" => Self::LinkClose,
            "auto_link" => Self::AutoLink,
            "auto_email" => Self::AutoEmail,
            "inline_html" => Self::InlineHtml,
            "linebreak" => Self::LineBreak,
            "hard_linebreak" => Self::HardLineBreak,
            "softbreak" => Self::SoftBreak,
            "url_link" => Self::UrlLink,
            "strikethrough" => Self::Strikethrough,
            "mark" => Self::Mark,
            "insert" => Self::Insert,
            "superscript" => Self::Superscript,
            "subscript" => Self::Subscript,
            "footnote" => Self::Footnote,
            "inline_math" => Self::InlineMath,
            "ruby" => Self::Ruby,
            "inline_spoiler" => Self::InlineSpoiler,
            _ => return Err(PyValueError::new_err("unknown rule")),
        })
    }
}

impl InlineRule {
    /// Whether plain text ends at a byte because of this rule, `_KNOWN_RULE_START_CHARS`.
    fn is_trigger(self, byte: u8) -> bool {
        match self {
            Self::LineBreak | Self::HardLineBreak | Self::SoftBreak => byte == b'\n',
            _ => self.starts_with(byte),
        }
    }

    /// Whether a match can begin with a byte.
    fn starts_with(self, byte: u8) -> bool {
        let known: &[u8] = match self {
            Self::Escape => b"\\",
            Self::CodeSpan => b"`",
            Self::Emphasis => b"*_",
            Self::Link => b"![",
            Self::LinkClose => b"]",
            Self::AutoLink | Self::AutoEmail | Self::InlineHtml => b"<",
            Self::LineBreak => b"\\ ",
            Self::HardLineBreak | Self::SoftBreak => b" \n",
            Self::UrlLink => b"h",
            Self::Strikethrough | Self::Subscript => b"~",
            Self::Mark => b"=",
            Self::Insert | Self::Superscript => b"^",
            Self::Footnote | Self::Ruby => b"[",
            Self::InlineMath => b"$",
            Self::InlineSpoiler => b">",
        };
        known.contains(&byte)
    }
}
