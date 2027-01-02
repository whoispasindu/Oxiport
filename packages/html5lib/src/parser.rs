//! HTML5 parser state and main token loop.

use std::collections::VecDeque;

use pyo3::prelude::*;

use crate::entities::Entities;
use crate::input::Input;
use crate::mode::{Phase, reset_insertion_mode};
use crate::names::{Namespace, eq_ascii_lower, is_mathml_text_integration_point};
use crate::phases;
use crate::quirks::CompatMode;
use crate::stop::{Found, Stop, Watch};
use crate::tag::{OwnedDetail, StartTag};
use crate::token::{Content, Doctype, ParseError, Token};
use crate::tokenizer::Tokenizer;
use crate::tree::{NodeId, Tree};

/// One parse error with its stream position.
#[derive(Debug, Clone)]
pub struct RecordedError {
    pub pos: (usize, usize),
    pub code: &'static str,
    pub detail: OwnedDetail,
}

/// Python callback used when `<meta>` changes a tentative stream encoding.
pub struct EncodingHook<'a> {
    pub stream: &'a Py<PyAny>,
    pub change_fn: &'a Py<PyAny>,
}

/// Initial settings extracted from the Python `HTMLParser`.
#[derive(Debug, Clone)]
pub struct ParserConfig {
    pub default_namespace: Namespace,
    pub strict: bool,
    pub scripting: bool,
    pub inner_html: Option<String>,
    pub initial_phase: Phase,
    pub initial_content: Content,
    pub drop_newline: bool,
    pub tentative_encoding: bool,
    pub has_html_root: bool,
}

/// Completed parse state returned to Python.
#[derive(Debug)]
pub struct ParseResult {
    pub tree: Tree,
    pub errors: Vec<RecordedError>,
    pub compat_mode: CompatMode,
    pub frameset_ok: bool,
    pub first_start_tag: bool,
    pub phase: Phase,
    pub original_phase: Option<Phase>,
    pub drop_newline: bool,
    pub table_text_original_phase: Option<Phase>,
}

/// Mutable state of one HTML5 parse.
pub struct Parser<'a> {
    pub tokenizer: Tokenizer<'a>,
    pub tree: Tree,
    pub errors: Vec<RecordedError>,
    pub strict: bool,
    pub scripting: bool,
    pub inner_html: Option<String>,
    pub compat_mode: CompatMode,
    pub frameset_ok: bool,
    pub first_start_tag: bool,
    pub phase: Phase,
    pub original_phase: Option<Phase>,
    pub drop_newline: bool,
    pub table_text_original_phase: Option<Phase>,
    pub table_text_buf: String,
    pub tentative_encoding: bool,
    encoding_hook: Option<EncodingHook<'a>>,
    watch: Watch,
    queue: VecDeque<Token<'a>>,
}

impl<'a> Parser<'a> {
    /// Creates a new parser ready to run `mainLoop`.
    pub fn new(
        input: &'a Input,
        entities: &'a Entities,
        config: ParserConfig,
        encoding_hook: Option<EncodingHook<'a>>,
    ) -> Self {
        let mut tokenizer = Tokenizer::new(input, entities);
        if config.initial_content != Content::Data {
            tokenizer.set_content(config.initial_content);
        }
        let mut tree = Tree::new(config.default_namespace);
        if config.has_html_root {
            tree.insert_root("html");
        }
        Self {
            tokenizer,
            tree,
            errors: Vec::new(),
            strict: config.strict,
            scripting: config.scripting,
            inner_html: config.inner_html,
            compat_mode: CompatMode::NoQuirks,
            frameset_ok: true,
            first_start_tag: false,
            phase: config.initial_phase,
            original_phase: None,
            drop_newline: config.drop_newline,
            table_text_original_phase: None,
            table_text_buf: String::new(),
            tentative_encoding: config.tentative_encoding,
            encoding_hook,
            watch: Watch::default(),
            queue: VecDeque::new(),
        }
    }

    /// Runs the main token loop and EOF handling.
    pub fn run(mut self) -> Found<ParseResult> {
        loop {
            self.watch.step()?;
            let foreign = self.is_foreign_node();
            self.queue.clear();
            if !self.tokenizer.step(foreign, &mut self.queue)? {
                break;
            }
            while let Some(token) = self.queue.pop_front() {
                self.process_token(token)?;
            }
        }
        let mut seen = Vec::new();
        loop {
            seen.push(self.phase);
            if !phases::dispatch_eof(&mut self)? {
                break;
            }
            if seen.contains(&self.phase) {
                return Err(Stop::NotMine);
            }
        }
        Ok(ParseResult {
            tree: self.tree,
            errors: self.errors,
            compat_mode: self.compat_mode,
            frameset_ok: self.frameset_ok,
            first_start_tag: self.first_start_tag,
            phase: self.phase,
            original_phase: self.original_phase,
            drop_newline: self.drop_newline,
            table_text_original_phase: self.table_text_original_phase,
        })
    }

    /// Inserts the element of `tag` with its attributes.
    pub fn insert_tag(&mut self, tag: &mut StartTag<'a>) -> Found<NodeId> {
        let attrs = tag.take_owned_attrs();
        self.tree.insert_element(&tag.name, tag.namespace, attrs)
    }

    fn is_foreign_node(&self) -> bool {
        self.tree
            .open_elements
            .last()
            .and_then(|&id| self.tree.node(id).ok())
            .is_some_and(|node| node.namespace != self.tree.default_namespace)
    }

    fn process_token(&mut self, token: Token<'a>) -> Found<()> {
        match token {
            Token::Error(ParseError { code, detail }) => {
                self.parse_error(code, OwnedDetail::from_detail(detail))
            }
            Token::Characters(data) => {
                loop {
                    let phase = self.active_phase_for_text()?;
                    if !phases::dispatch_chars(self, phase, &data)? {
                        break;
                    }
                }
                Ok(())
            }
            Token::Space(data) => {
                loop {
                    let phase = self.active_phase_for_text()?;
                    if !phases::dispatch_space(self, phase, &data)? {
                        break;
                    }
                }
                Ok(())
            }
            Token::Start(tag) => {
                let mut start = StartTag::from_tag(tag);
                loop {
                    let phase = self.active_phase_for_start(&start.name)?;
                    if !phases::dispatch_start(self, phase, &mut start)? {
                        break;
                    }
                }
                if start.self_closing && !start.acked {
                    self.parse_error(
                        "non-void-element-with-trailing-solidus",
                        OwnedDetail::Name(start.name.into_owned()),
                    )?;
                }
                Ok(())
            }
            Token::End(tag) => {
                let name = tag.name;
                loop {
                    let phase = self.active_phase_for_other()?;
                    if !phases::dispatch_end(self, phase, &name)? {
                        break;
                    }
                }
                Ok(())
            }
            Token::Comment(data) => {
                loop {
                    let phase = self.active_phase_for_other()?;
                    if !phases::dispatch_comment(self, phase, &data)? {
                        break;
                    }
                }
                Ok(())
            }
            Token::Doctype(doctype) => {
                loop {
                    let phase = self.active_phase_for_other()?;
                    if !phases::dispatch_doctype(self, phase, &doctype)? {
                        break;
                    }
                }
                Ok(())
            }
        }
    }

    fn active_phase_for_other(&self) -> Found<Phase> {
        let Some(&cur) = self.tree.open_elements.last() else {
            return Ok(self.phase);
        };
        if self.tree.node(cur)?.namespace == self.tree.default_namespace {
            Ok(self.phase)
        } else {
            Ok(Phase::InForeignContent)
        }
    }

    fn active_phase_for_text(&self) -> Found<Phase> {
        let Some(&cur) = self.tree.open_elements.last() else {
            return Ok(self.phase);
        };
        let node = self.tree.node(cur)?;
        if node.namespace == self.tree.default_namespace
            || is_mathml_text_integration_point(node.namespace, &node.name)
            || self.is_html_integration_point(cur)?
        {
            Ok(self.phase)
        } else {
            Ok(Phase::InForeignContent)
        }
    }

    fn active_phase_for_start(&self, name: &str) -> Found<Phase> {
        let Some(&cur) = self.tree.open_elements.last() else {
            return Ok(self.phase);
        };
        let node = self.tree.node(cur)?;
        if node.namespace == self.tree.default_namespace
            || (is_mathml_text_integration_point(node.namespace, &node.name)
                && !matches!(name, "mglyph" | "malignmark"))
            || (node.namespace == Namespace::MathMl
                && node.name == "annotation-xml"
                && name == "svg")
            || self.is_html_integration_point(cur)?
        {
            Ok(self.phase)
        } else {
            Ok(Phase::InForeignContent)
        }
    }

    /// Mirrors `HTMLParser.isHTMLIntegrationPoint`.
    pub fn is_html_integration_point(&self, id: NodeId) -> Found<bool> {
        let node = self.tree.node(id)?;
        if node.name == "annotation-xml" && node.namespace == Namespace::MathMl {
            Ok(node.attr("encoding").is_some_and(|v| {
                eq_ascii_lower(v, "text/html") || eq_ascii_lower(v, "application/xhtml+xml")
            }))
        } else {
            Ok(node.namespace == Namespace::Svg
                && matches!(node.name.as_str(), "foreignObject" | "desc" | "title"))
        }
    }

    /// Mirrors `bool(self.parser.innerHTML)`.
    pub fn inner_html_truthy(&self) -> bool {
        self.inner_html.as_deref().is_some_and(|s| !s.is_empty())
    }

    /// Records a parse error, declining immediately in strict mode.
    pub fn parse_error(&mut self, code: &'static str, detail: OwnedDetail) -> Found<()> {
        if self.strict {
            return Err(Stop::NotMine);
        }
        let pos = self.tokenizer.position();
        self.errors.push(RecordedError { pos, code, detail });
        Ok(())
    }

    /// Records `XXX-undefined-error` with empty datavars.
    pub fn parse_error_default(&mut self) -> Found<()> {
        self.parse_error("XXX-undefined-error", OwnedDetail::None)
    }

    /// Mirrors `HTMLParser.resetInsertionMode`.
    pub fn reset_insertion_mode(&mut self) -> Found<()> {
        self.phase = reset_insertion_mode(&self.tree, self.inner_html.as_deref())?;
        Ok(())
    }

    /// Mirrors `HTMLParser.parseRCDataRawtext`.
    pub fn parse_rcdata_rawtext(&mut self, tag: &mut StartTag<'a>, content: Content) -> Found<()> {
        let attrs = tag.take_owned_attrs();
        self.tree.insert_element(&tag.name, tag.namespace, attrs)?;
        self.tokenizer.set_content(content);
        self.original_phase = Some(self.phase);
        self.phase = Phase::Text;
        Ok(())
    }

    /// Mirrors `Phase.startTagHtml`.
    pub fn start_tag_html(&mut self, tag: &mut StartTag<'a>) -> Found<bool> {
        if !self.first_start_tag && tag.name == "html" {
            self.parse_error("non-html-root", OwnedDetail::None)?;
        }
        let root = *self.tree.open_elements.first().ok_or(Stop::NotMine)?;
        let node = self.tree.node_mut(root)?;
        for (attr, value) in &tag.attributes {
            node.set_attr_if_absent(attr.clone().into_owned(), value.clone().into_owned());
        }
        self.first_start_tag = false;
        Ok(false)
    }

    /// Calls `_input.change_encoding` while the stream encoding is tentative.
    pub fn change_encoding(&mut self, charset: Option<&str>, content: Option<&str>) -> Found<()> {
        if !self.tentative_encoding {
            return Ok(());
        }
        let Some(hook) = &self.encoding_hook else {
            return Ok(());
        };
        let still_tentative = Python::attach(|py| -> PyResult<bool> {
            let result = hook
                .change_fn
                .bind(py)
                .call1((hook.stream, charset, content))?;
            result.is_truthy()
        })?;
        self.tentative_encoding = still_tentative;
        Ok(())
    }
}

/// Inserts a `Doctype` token into the tree.
pub fn insert_doctype(tree: &mut Tree, doctype: &Doctype<'_>) -> Found<()> {
    tree.insert_doctype(
        doctype.name.clone().into_owned(),
        doctype.public_id.as_ref().map(|s| s.clone().into_owned()),
        doctype.system_id.as_ref().map(|s| s.clone().into_owned()),
    )
}
