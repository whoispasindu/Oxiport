//! Writes CSS, as `serializer.py` and the methods in `ast.py` do.

use std::borrow::Cow;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyList, PyString, PyTuple};

use crate::library::Job;
use crate::nodes::Class;
use crate::stop::{Found, Stop, Watch};

/// How many blocks may be inside each other.
const DEEPEST: usize = 100;

type Any<'py> = Bound<'py, PyAny>;

/// `serialize`.
pub fn nodes<'py>(job: &Job<'_, 'py>, nodes: &Any<'py>) -> Found<String> {
    let mut writer = Writer::new(job);
    writer.nodes(nodes, 0)?;
    Ok(writer.out)
}

/// `Node.serialize`.
pub fn node<'py>(job: &Job<'_, 'py>, node: &Any<'py>) -> Found<String> {
    let mut writer = Writer::new(job);
    writer.node(node, job.class_of(node)?, 0)?;
    Ok(writer.out)
}

/// `serialize_identifier`.
pub fn identifier(value: &Any<'_>) -> Found<String> {
    let mut out = String::new();
    push_identifier(&mut out, &plain(value)?)?;
    Ok(out)
}

/// The representation of a string token.
pub fn escape_string(value: &str, is_closed: bool) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' | '\\' => out.extend(['\\', character]),
            _ => push_line_end_or(&mut out, character, |out| out.push(character)),
        }
    }
    if is_closed {
        out.push('"');
    }
    out
}

/// The representation of an address.
pub fn escape_url(value: &str, is_closed: bool) -> String {
    let mut out = String::with_capacity(value.len() + 5);
    out.push_str("url(");
    for character in value.chars() {
        match character {
            '\'' | '"' | '\\' | ' ' | '(' | ')' => out.extend(['\\', character]),
            '\t' => out.push_str("\\9 "),
            _ => push_line_end_or(&mut out, character, |out| out.push(character)),
        }
    }
    if is_closed {
        out.push(')');
    }
    out
}

fn push_line_end_or(out: &mut String, character: char, other: impl FnOnce(&mut String)) {
    match character {
        '\n' => out.push_str("\\A "),
        '\r' => out.push_str("\\D "),
        '\x0c' => out.push_str("\\C "),
        _ => other(out),
    }
}

/// `serialize_name`.
fn push_name(out: &mut String, value: &str) {
    for character in value.chars() {
        if !character.is_ascii()
            || character.is_ascii_alphanumeric()
            || matches!(character, '-' | '_')
        {
            out.push(character);
        } else {
            push_line_end_or(out, character, |out| out.extend(['\\', character]));
        }
    }
}

fn push_identifier(out: &mut String, value: &str) -> Found<()> {
    if value == "-" {
        out.push_str("\\-");
        return Ok(());
    }
    if let Some(rest) = value.strip_prefix("--") {
        out.push_str("--");
        push_name(out, rest);
        return Ok(());
    }
    let rest = value.strip_prefix('-').unwrap_or(value);
    if rest.len() < value.len() {
        out.push('-');
    }
    let first = rest.chars().next().ok_or(Stop::NotMine)?;
    if first.is_ascii_digit() {
        out.extend(['\\', '3', first, ' ']);
        push_name(out, rest.get(1..).unwrap_or_default());
    } else {
        push_name(out, rest);
    }
    Ok(())
}

/// Whether `BAD_PAIRS` has a pair of types.
fn is_bad_pair(first: &str, second: &str) -> bool {
    let is_name = matches!(second, "ident" | "function" | "url");
    let is_number = matches!(second, "number" | "percentage" | "dimension");
    match first {
        "ident" | "at-keyword" | "hash" | "dimension" => {
            is_name
                || is_number
                || matches!(second, "unicode-range" | "-" | "-->")
                || (first == "ident" && second == "() block")
        }
        "#" | "-" | "number" => is_name || is_number || second == "unicode-range",
        "@" => is_name || matches!(second, "unicode-range" | "-"),
        "unicode-range" => is_number || matches!(second, "ident" | "function" | "?"),
        "." | "+" => is_number,
        "|" => matches!(second, "=" | "|"),
        "$" | "*" | "^" | "~" => second == "=",
        "/" => second == "*",
        _ => false,
    }
}

/// What `_serialize_to` compares: the type of a node, or the value of a literal.
enum Kind<'py> {
    Named(&'static str),
    Literal(Bound<'py, PyString>),
}

impl Kind<'_> {
    fn name(&self) -> Found<Cow<'_, str>> {
        match self {
            Self::Named(name) => Ok(Cow::Borrowed(name)),
            Self::Literal(value) => Ok(value.to_cow()?),
        }
    }
}

struct Writer<'j, 'l, 'py> {
    job: &'j Job<'l, 'py>,
    out: String,
    watch: Watch,
}

impl<'j, 'l, 'py> Writer<'j, 'l, 'py> {
    fn new(job: &'j Job<'l, 'py>) -> Self {
        Self {
            job,
            out: String::new(),
            watch: Watch::default(),
        }
    }

    /// `_serialize_to`.
    fn nodes(&mut self, nodes: &Any<'py>, depth: usize) -> Found<()> {
        if depth > DEEPEST {
            return Err(Stop::NotMine);
        }
        if let Ok(list) = nodes.cast_exact::<PyList>() {
            self.all(list.iter(), depth)
        } else if let Ok(tuple) = nodes.cast_exact::<PyTuple>() {
            self.all(tuple.iter(), depth)
        } else {
            Err(Stop::NotMine)
        }
    }

    fn all(&mut self, nodes: impl Iterator<Item = Any<'py>>, depth: usize) -> Found<()> {
        let mut previous = Kind::Named("");
        for node in nodes {
            self.watch.step()?;
            let class = self.job.class_of(&node)?;
            let kind = match class {
                Class::Literal => Kind::Literal(text(&node, intern!(self.job.py, "value"))?),
                _ => Kind::Named(class.kind()),
            };
            self.separate(&previous.name()?, &kind.name()?, &node)?;
            match &kind {
                Kind::Literal(value) => self.out.push_str(&value.to_cow()?),
                Kind::Named(_) => self.node(&node, class, depth)?,
            }
            if kind.name()? == "declaration" {
                self.out.push(';');
            }
            previous = kind;
        }
        Ok(())
    }

    /// Writes what keeps two nodes apart, if they would be something else together.
    fn separate(&mut self, first: &str, second: &str, node: &Any<'py>) -> Found<()> {
        if is_bad_pair(first, second) {
            self.out.push_str("/**/");
        } else if first == "\\" {
            let is_new_line = second == "whitespace"
                && text(node, intern!(self.job.py, "value"))?
                    .to_cow()?
                    .starts_with('\n');
            if !is_new_line {
                self.out.push('\n');
            }
        }
        Ok(())
    }

    fn push(&mut self, node: &Any<'py>, name: &Bound<'py, PyString>) -> Found<()> {
        self.out.push_str(&text(node, name)?.to_cow()?);
        Ok(())
    }

    fn identifier(&mut self, node: &Any<'py>, name: &Bound<'py, PyString>) -> Found<()> {
        push_identifier(&mut self.out, &text(node, name)?.to_cow()?)
    }

    fn block(
        &mut self,
        node: &Any<'py>,
        name: &Bound<'py, PyString>,
        depth: usize,
        ends: [char; 2],
    ) -> Found<()> {
        let [start, end] = ends;
        self.out.push(start);
        self.nodes(&get(node, name)?, depth + 1)?;
        self.out.push(end);
        Ok(())
    }

    /// The method `_serialize_to` of a node.
    fn node(&mut self, node: &Any<'py>, class: Class, depth: usize) -> Found<()> {
        let py = self.job.py;
        let content = intern!(py, "content");
        match class {
            Class::Space | Class::Literal => self.push(node, intern!(py, "value")),
            Class::Ident => self.identifier(node, intern!(py, "value")),
            Class::Number | Class::Text | Class::Url => {
                self.push(node, intern!(py, "representation"))
            }
            Class::Percentage => {
                self.push(node, intern!(py, "representation"))?;
                self.out.push('%');
                Ok(())
            }
            Class::Dimension => self.dimension(node),
            Class::Function => self.function(node, depth),
            Class::Curly => self.block(node, content, depth, ['{', '}']),
            Class::Round => self.block(node, content, depth, ['(', ')']),
            Class::Square => self.block(node, content, depth, ['[', ']']),
            Class::Hash => self.hash(node),
            Class::AtKeyword => {
                self.out.push('@');
                self.identifier(node, intern!(py, "value"))
            }
            Class::Comment => {
                self.out.push_str("/*");
                self.push(node, intern!(py, "value"))?;
                self.out.push_str("*/");
                Ok(())
            }
            Class::Range => self.range(node),
            Class::Error => self.error(node),
            Class::Declaration => self.declaration(node, depth),
            Class::Rule => {
                self.nodes(&get(node, intern!(py, "prelude"))?, depth + 1)?;
                self.block(node, content, depth, ['{', '}'])
            }
            Class::AtRule => self.at_rule(node, depth),
        }
    }

    fn dimension(&mut self, node: &Any<'py>) -> Found<()> {
        self.push(node, intern!(self.job.py, "representation"))?;
        let unit = text(node, intern!(self.job.py, "unit"))?;
        let unit = unit.to_cow()?;
        match unit.strip_prefix(['e', 'E']) {
            Some(rest) if rest.is_empty() || rest.starts_with('-') => {
                self.out.push_str("\\65 ");
                push_name(&mut self.out, rest);
                Ok(())
            }
            _ => push_identifier(&mut self.out, &unit),
        }
    }

    fn hash(&mut self, node: &Any<'py>) -> Found<()> {
        self.out.push('#');
        let value = text(node, intern!(self.job.py, "value"))?;
        let value = value.to_cow()?;
        if flag(&get(node, intern!(self.job.py, "is_identifier"))?)? {
            push_identifier(&mut self.out, &value)
        } else {
            push_name(&mut self.out, &value);
            Ok(())
        }
    }

    fn range(&mut self, node: &Any<'py>) -> Found<()> {
        let start = number(&get(node, intern!(self.job.py, "start"))?)?;
        let end = number(&get(node, intern!(self.job.py, "end"))?)?;
        self.out.push_str(&format!("U+{start:X}"));
        if start != end {
            self.out.push_str(&format!("-{end:X}"));
        }
        Ok(())
    }

    fn error(&mut self, node: &Any<'py>) -> Found<()> {
        let kind = text(node, intern!(self.job.py, "kind"))?;
        let kind = kind.to_cow()?;
        self.out.push_str(match &*kind {
            "bad-string" => "\"[bad string]\n",
            "bad-url" => "url([bad url])",
            own @ (")" | "]" | "}") => own,
            "eof-in-string" | "eof-in-url" => "",
            _ => return Err(Stop::NotMine),
        });
        Ok(())
    }

    fn declaration(&mut self, node: &Any<'py>, depth: usize) -> Found<()> {
        let py = self.job.py;
        self.identifier(node, intern!(py, "name"))?;
        self.out.push(':');
        self.nodes(&get(node, intern!(py, "value"))?, depth + 1)?;
        if flag(&get(node, intern!(py, "important"))?)? {
            self.out.push_str("!important");
        }
        Ok(())
    }

    fn at_rule(&mut self, node: &Any<'py>, depth: usize) -> Found<()> {
        let py = self.job.py;
        self.out.push('@');
        self.identifier(node, intern!(py, "at_keyword"))?;
        self.nodes(&get(node, intern!(py, "prelude"))?, depth + 1)?;
        if get(node, intern!(py, "content"))?.is_none() {
            self.out.push(';');
            return Ok(());
        }
        self.block(node, intern!(py, "content"), depth, ['{', '}'])
    }

    fn function(&mut self, node: &Any<'py>, depth: usize) -> Found<()> {
        self.identifier(node, intern!(self.job.py, "name"))?;
        self.out.push('(');
        self.nodes(&get(node, intern!(self.job.py, "arguments"))?, depth + 1)?;
        if !self.ends_in_string(node)? {
            self.out.push(')');
        }
        Ok(())
    }

    /// Whether the text ended in a string inside the last argument, so that there is no closing bracket.
    fn ends_in_string(&self, node: &Any<'py>) -> Found<bool> {
        let mut function = node.clone();
        while self.job.class_of(&function)? == Class::Function {
            let arguments = get(&function, intern!(self.job.py, "arguments"))?;
            let count = arguments.len()?;
            if count == 0 {
                return Ok(false);
            }
            let last = arguments.get_item(count - 1)?;
            if self.job.class_of(&last)? == Class::Error {
                let kind = text(&last, intern!(self.job.py, "kind"))?;
                return Ok(kind.to_cow()? == "eof-in-string");
            }
            function = last;
        }
        Ok(false)
    }
}

/// An attribute. If there is none, the original code shows what happens.
fn get<'py>(node: &Any<'py>, name: &Bound<'py, PyString>) -> Found<Any<'py>> {
    node.getattr(name).map_err(|_| Stop::NotMine)
}

/// An attribute that has to be ordinary text.
pub fn text<'py>(node: &Any<'py>, name: &Bound<'py, PyString>) -> Found<Bound<'py, PyString>> {
    let value = get(node, name)?;
    plain(&value)?;
    value.cast_into().map_err(|_| Stop::NotMine)
}

/// Ordinary text without halves of surrogate pairs.
fn plain<'v>(value: &'v Any<'_>) -> Found<Cow<'v, str>> {
    let value = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    value.to_cow().map_err(|_| Stop::NotMine)
}

/// An attribute or an argument that has to be `True` or `False`.
pub fn flag(value: &Any<'_>) -> Found<bool> {
    let value = value.cast_exact::<PyBool>().map_err(|_| Stop::NotMine)?;
    Ok(value.is_true())
}

fn number(value: &Any<'_>) -> Found<u32> {
    let value = value.cast_exact::<PyInt>().map_err(|_| Stop::NotMine)?;
    value.extract().map_err(|_| Stop::NotMine)
}
