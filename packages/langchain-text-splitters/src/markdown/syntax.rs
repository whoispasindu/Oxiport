//! Syntax-based Markdown splitting matching `ExperimentalMarkdownSyntaxTextSplitter`.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::markdown::{SIGNALS, read_bool, read_str};
use crate::merge::LONG;
use crate::space::{self, SplitLines};
use crate::stop::{Found, Stop, Watch};
use crate::text;

const HASHES: [&str; 6] = ["#", "##", "###", "####", "#####", "######"];

/// Return type of `split_syntax`: `(chunks, header_stack)`.
pub type SyntaxResult<'py> = (Bound<'py, PyList>, Bound<'py, PyList>);

struct SyntaxConfig {
    headers: HashMap<String, Option<String>>,
    strip_headers: bool,
}

/// The headers that a line is under, with their levels.
type Stack = Vec<(usize, String)>;

struct SyntaxChunk {
    content: String,
    code: Option<String>,
    headers: Vec<(String, String)>,
}

fn read_config(me: &Bound<'_, PyAny>) -> Found<SyntaxConfig> {
    let py = me.py();
    let Ok(headers_obj) = me.getattr(pyo3::intern!(py, "splittable_headers")) else {
        return Err(Stop::NotMine);
    };
    let dict = headers_obj
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?;
    let mut headers = HashMap::with_capacity(dict.len());
    for (k, v) in dict.iter() {
        let key = read_str(&k)?;
        let value = if v.is_none() {
            None
        } else {
            Some(read_str(&v)?)
        };
        headers.insert(key, value);
    }
    Ok(SyntaxConfig {
        headers,
        strip_headers: read_bool(me, pyo3::intern!(py, "strip_headers"))?,
    })
}

/// Implements the main loop of `ExperimentalMarkdownSyntaxTextSplitter.split_text`.
pub fn split_syntax<'py>(
    me: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
) -> Found<SyntaxResult<'py>> {
    let py = me.py();
    let text_str = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let config = read_config(me)?;
    let (chunks, stack) = if text_str.len()? >= LONG {
        let owned = text::read_owned(text_str)?;
        py.detach(move || run_syntax(&owned, &config))?
    } else {
        let cow = text::read(text_str)?;
        run_syntax(&cow, &config)?
    };
    build_result(py, chunks, stack)
}

fn build_result<'py>(
    py: Python<'py>,
    chunks: Vec<SyntaxChunk>,
    stack: Stack,
) -> Found<SyntaxResult<'py>> {
    let chunks_out = PyList::empty(py);
    let code_key = pyo3::intern!(py, "Code");
    for (index, chunk) in chunks.into_iter().enumerate() {
        if index.is_multiple_of(SIGNALS) && index > 0 {
            py.check_signals()?;
        }
        let dict = PyDict::new(py);
        if let Some(lang) = chunk.code {
            dict.set_item(code_key, PyString::new(py, &lang))?;
        }
        for (key, value) in chunk.headers {
            dict.set_item(PyString::new(py, &key), PyString::new(py, &value))?;
        }
        chunks_out.append((PyString::new(py, &chunk.content), dict))?;
    }
    let stack_out = PyList::empty(py);
    for (depth, title) in stack {
        stack_out.append((depth, PyString::new(py, &title)))?;
    }
    Ok((chunks_out, stack_out))
}

fn until_newline(text: &str) -> &str {
    match text.find('\n') {
        Some(pos) => text.get(..pos).unwrap_or(text),
        None => text,
    }
}

fn match_header<'a>(
    line: &'a str,
    headers: &HashMap<String, Option<String>>,
) -> Option<(usize, &'a str)> {
    let count = line.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&count) {
        return None;
    }
    let tag = line.get(..count)?;
    if !headers.contains_key(tag) {
        return None;
    }
    let rest = line.get(count..)?.strip_prefix(' ')?;
    Some((count, until_newline(rest)))
}

fn match_code(line: &str) -> Option<&str> {
    if let Some(rest) = line.strip_prefix("```") {
        return Some(until_newline(rest));
    }
    if let Some(rest) = line.strip_prefix("~~~") {
        return Some(until_newline(rest));
    }
    None
}

fn match_horz(line: &str) -> bool {
    for marker in *b"*-_" {
        let count = line.bytes().take_while(|&b| b == marker).count();
        if count >= 3 && line.as_bytes().get(count) == Some(&b'\n') {
            return true;
        }
    }
    false
}

fn resolve_header_stack(stack: &mut Stack, depth: usize, title: &str) {
    if let Some(pos) = stack.iter().position(|(d, _)| *d >= depth) {
        stack.truncate(pos);
    }
    stack.push((depth, title.to_owned()));
}

fn resolve_code_chunk(
    current_line: &str,
    lines: &mut SplitLines<'_>,
    watch: &mut Watch,
) -> Found<String> {
    let mut chunk = current_line.to_owned();
    for raw_line in lines.by_ref() {
        watch.step()?;
        chunk.push_str(raw_line);
        if match_code(raw_line).is_some() {
            return Ok(chunk);
        }
    }
    Ok(String::new())
}

fn header_key(headers: &HashMap<String, Option<String>>, depth: usize) -> Option<&str> {
    let tag = HASHES.get(depth.checked_sub(1)?)?;
    headers.get(*tag)?.as_deref()
}

fn complete_chunk(
    content: &mut String,
    code: Option<String>,
    stack: &[(usize, String)],
    headers: &HashMap<String, Option<String>>,
    chunks: &mut Vec<SyntaxChunk>,
) {
    let text = std::mem::take(content);
    if text.is_empty() || space::is_all_space(&text) {
        return;
    }
    let mut meta_headers = Vec::new();
    for (depth, value) in stack {
        if let Some(key) = header_key(headers, *depth) {
            meta_headers.push((key.to_owned(), value.clone()));
        }
    }
    chunks.push(SyntaxChunk {
        content: text,
        code,
        headers: meta_headers,
    });
}

fn run_syntax(text: &str, config: &SyntaxConfig) -> Found<(Vec<SyntaxChunk>, Stack)> {
    let mut watch = Watch::default();
    let mut lines = space::splitlines_keepends(text);
    let mut chunks = Vec::new();
    let mut content = String::new();
    let mut stack = Vec::new();

    while let Some(raw_line) = lines.next() {
        watch.step()?;
        if let Some((depth, title)) = match_header(raw_line, &config.headers) {
            complete_chunk(&mut content, None, &stack, &config.headers, &mut chunks);
            if !config.strip_headers {
                content.push_str(raw_line);
            }
            resolve_header_stack(&mut stack, depth, title);
        } else if let Some(lang) = match_code(raw_line) {
            complete_chunk(&mut content, None, &stack, &config.headers, &mut chunks);
            content = resolve_code_chunk(raw_line, &mut lines, &mut watch)?;
            complete_chunk(
                &mut content,
                Some(lang.to_owned()),
                &stack,
                &config.headers,
                &mut chunks,
            );
        } else if match_horz(raw_line) {
            complete_chunk(&mut content, None, &stack, &config.headers, &mut chunks);
        } else {
            content.push_str(raw_line);
        }
    }
    complete_chunk(&mut content, None, &stack, &config.headers, &mut chunks);
    Ok((chunks, stack))
}
