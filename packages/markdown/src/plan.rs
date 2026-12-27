//! What a `Markdown` object is set up to do, as far as Rust knows how to do it.

use std::collections::HashSet;
use std::sync::Arc;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3::{PyTraverseError, PyVisit};

use crate::blocks::Rule;
use crate::chars;
use crate::convert::{self, Memory};
use crate::fence::FenceSettings;
use crate::footnotes::NoteSettings;
use crate::inline::Pattern;
use crate::post::PostStep;
use crate::steps::TocSettings;

/// The preprocessors that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PreStep {
    Normalize,
    Html { is_extra: bool },
    Fences,
}

/// The treeprocessors that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreeStep {
    Inline,
    Prettify,
    Unescape,
    Attributes,
    Notes,
    Reorder,
    Duplicates,
    Abbreviations,
    Toc,
    Highlight,
}

/// One part of a conversion. A step that Rust does not know is `Unknown`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Pre(PreStep),
    Blocks,
    Tree(TreeStep),
    Serialize,
    Post(PostStep),
    Unknown,
}

/// The Python functions that some steps need.
#[derive(Debug)]
pub struct Callbacks {
    pub slug: Option<Py<PyAny>>,
    pub highlight: Option<Py<PyAny>>,
    pub fence: Option<Py<PyAny>>,
}

/// All steps and their settings.
#[derive(Debug)]
#[pyclass(frozen, module = "oxiport_markdown._core")]
pub struct Plan {
    pub steps: Vec<Step>,
    pub rules: Vec<Rule>,
    pub patterns: Vec<Pattern>,
    pub delimiters: Vec<(u8, bool)>,
    pub tab: usize,
    pub is_xhtml: bool,
    pub is_stripped: bool,
    pub root: String,
    pub escaped: Vec<char>,
    pub block_tags: Arc<HashSet<String>>,
    pub notes: NoteSettings,
    pub toc: TocSettings,
    pub fences: FenceSettings,
    pub callbacks: Callbacks,
}

impl Plan {
    /// The postprocessors, if Rust knows them all.
    pub fn post(&self) -> Vec<PostStep> {
        let known = |step: &Step| {
            if let Step::Post(step) = step {
                Some(*step)
            } else {
                None
            }
        };
        self.steps.iter().filter_map(known).collect()
    }
}

#[pymethods]
impl Plan {
    #[new]
    fn new(settings: &Bound<'_, PyDict>) -> PyResult<Self> {
        let names: Vec<String> = get(settings, "steps")?;
        let rules: Vec<String> = get(settings, "rules")?;
        let patterns: Vec<String> = get(settings, "patterns")?;
        let part = |name: &str| {
            let found: Bound<'_, PyDict> = get(settings, name)?;
            for value in found.values() {
                if let Ok(text) = value.extract::<String>() {
                    chars::prepare(settings.py(), &text)?;
                }
            }
            Ok::<_, PyErr>(found)
        };
        Ok(Self {
            steps: names.iter().map(|name| step(name)).collect(),
            rules: rules
                .iter()
                .map(|name| rule(name))
                .collect::<PyResult<_>>()?,
            patterns: patterns
                .iter()
                .map(|name| pattern(name))
                .collect::<PyResult<_>>()?,
            delimiters: get(settings, "delimiters")?,
            tab: get(settings, "tab")?,
            is_xhtml: get(settings, "is_xhtml")?,
            is_stripped: get(settings, "is_stripped")?,
            root: get(settings, "root")?,
            escaped: get(settings, "escaped")?,
            block_tags: Arc::new(get(settings, "block_tags")?),
            notes: notes(&part("notes")?)?,
            toc: toc(&part("toc")?)?,
            fences: fences(&part("fences")?)?,
            callbacks: Callbacks {
                slug: get(settings, "slug")?,
                highlight: get(settings, "highlight")?,
                fence: get(settings, "fence")?,
            },
        })
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        let Callbacks {
            slug,
            highlight,
            fence,
        } = &self.callbacks;
        [slug, highlight, fence]
            .into_iter()
            .try_for_each(|function| visit.call(function))
    }

    /// Runs the steps from a position on, up to the first that Rust does not know.
    ///
    /// Gives the number of the step that the original code has to do if Rust can not do it.
    fn run<'py>(&self, py: Python<'py>, text: &str, memory: Memory) -> PyResult<Bound<'py, PyAny>> {
        convert::run_plan(self, py, text, memory)
    }
}

fn get<'py, T: FromPyObjectOwned<'py>>(settings: &Bound<'py, PyDict>, name: &str) -> PyResult<T> {
    let value = settings
        .get_item(name)?
        .ok_or_else(|| PyValueError::new_err(name.to_owned()))?;
    value.extract().map_err(Into::into)
}

/// The value of a setting, or nothing where the extension is not in use.
fn get_or<'py, T: FromPyObjectOwned<'py> + Default>(
    settings: &Bound<'py, PyDict>,
    name: &str,
) -> PyResult<T> {
    if settings.contains(name)? {
        get(settings, name)
    } else {
        Ok(T::default())
    }
}

fn notes(settings: &Bound<'_, PyDict>) -> PyResult<NoteSettings> {
    Ok(NoteSettings {
        marker: get_or(settings, "marker")?,
        separator: get_or(settings, "separator")?,
        backlink_text: get_or(settings, "backlink_text")?,
        backlink_title: get_or(settings, "backlink_title")?,
        superscript: get_or(settings, "superscript")?,
        prefix: None,
        is_definition_order: get_or(settings, "is_definition_order")?,
    })
}

fn toc(settings: &Bound<'_, PyDict>) -> PyResult<TocSettings> {
    Ok(TocSettings {
        marker: get_or(settings, "marker")?,
        title: get_or(settings, "title")?,
        title_class: get_or(settings, "title_class")?,
        toc_class: get_or(settings, "toc_class")?,
        anchor_class: get_or(settings, "anchor_class")?,
        permalink: get_or(settings, "permalink")?,
        permalink_class: get_or(settings, "permalink_class")?,
        permalink_title: get_or(settings, "permalink_title")?,
        is_permalink_first: get_or(settings, "is_permalink_first")?,
        base_level: get_or(settings, "base_level")?,
        top: get_or(settings, "top")?,
        bottom: get_or(settings, "bottom")?,
        has_prettify: get_or(settings, "has_prettify")?,
    })
}

fn fences(settings: &Bound<'_, PyDict>) -> PyResult<FenceSettings> {
    Ok(FenceSettings {
        prefix: get_or(settings, "prefix")?,
        has_attributes: get_or(settings, "has_attributes")?,
        is_highlighted: get_or(settings, "is_highlighted")?,
    })
}

fn step(name: &str) -> Step {
    match name {
        "normalize" => Step::Pre(PreStep::Normalize),
        "html" => Step::Pre(PreStep::Html { is_extra: false }),
        "html_extra" => Step::Pre(PreStep::Html { is_extra: true }),
        "fences" => Step::Pre(PreStep::Fences),
        "blocks" => Step::Blocks,
        "inline" => Step::Tree(TreeStep::Inline),
        "prettify" => Step::Tree(TreeStep::Prettify),
        "unescape" => Step::Tree(TreeStep::Unescape),
        "attributes" => Step::Tree(TreeStep::Attributes),
        "notes" => Step::Tree(TreeStep::Notes),
        "reorder" => Step::Tree(TreeStep::Reorder),
        "duplicates" => Step::Tree(TreeStep::Duplicates),
        "abbreviations" => Step::Tree(TreeStep::Abbreviations),
        "toc" => Step::Tree(TreeStep::Toc),
        "highlight" => Step::Tree(TreeStep::Highlight),
        "serialize" => Step::Serialize,
        "raw_html" => Step::Post(PostStep::RawHtml),
        "ampersand" => Step::Post(PostStep::Ampersand),
        "post_notes" => Step::Post(PostStep::Footnotes),
        _ => Step::Unknown,
    }
}

fn rule(name: &str) -> PyResult<Rule> {
    Ok(match name {
        "empty" => Rule::Empty,
        "indent" => Rule::Indent {
            is_definition: false,
        },
        "definition_indent" => Rule::Indent {
            is_definition: true,
        },
        "code" => Rule::Code,
        "hash_header" => Rule::HashHeader,
        "setext_header" => Rule::SetextHeader,
        "line" => Rule::Line,
        "ordered" => Rule::List {
            is_ordered: true,
            is_sane: false,
        },
        "unordered" => Rule::List {
            is_ordered: false,
            is_sane: false,
        },
        "sane_ordered" => Rule::List {
            is_ordered: true,
            is_sane: true,
        },
        "sane_unordered" => Rule::List {
            is_ordered: false,
            is_sane: true,
        },
        "quote" => Rule::Quote,
        "reference" => Rule::Reference { has_notes: false },
        "note_reference" => Rule::Reference { has_notes: true },
        "paragraph" => Rule::Paragraph,
        "table" => Rule::Table { has_align: false },
        "table_align" => Rule::Table { has_align: true },
        "definition" => Rule::Definition,
        "admonition" => Rule::Admonition,
        "footnote" => Rule::Footnote,
        "abbreviation" => Rule::Abbreviation,
        "html" => Rule::Html,
        _ => return Err(PyValueError::new_err(name.to_owned())),
    })
}

fn pattern(name: &str) -> PyResult<Pattern> {
    Ok(match name {
        "backtick" => Pattern::Backtick,
        "escape" => Pattern::Escape,
        "reference" => Pattern::Reference {
            is_short: false,
            is_image: false,
        },
        "link" => Pattern::Link { is_image: false },
        "image_link" => Pattern::Link { is_image: true },
        "image_reference" => Pattern::Reference {
            is_short: false,
            is_image: true,
        },
        "short_reference" => Pattern::Reference {
            is_short: true,
            is_image: false,
        },
        "short_image_reference" => Pattern::Reference {
            is_short: true,
            is_image: true,
        },
        "autolink" => Pattern::Autolink,
        "automail" => Pattern::Automail,
        "line_break" => Pattern::LineBreak,
        "html" => Pattern::Html,
        "entity" => Pattern::Entity,
        "emphasis" => Pattern::Emphasis,
        "footnote" => Pattern::Footnote,
        "newline" => Pattern::Newline,
        _ => return Err(PyValueError::new_err(name.to_owned())),
    })
}
