//! Header-based Markdown splitting matching `MarkdownHeaderTextSplitter`.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::markdown::{Printable, SIGNALS, read_bool, read_str};
use crate::merge::LONG;
use crate::space;
use crate::stop::{Found, Stop, Watch};
use crate::text;

struct HeadersConfig {
    headers: Vec<(String, Option<String>)>,
    return_each_line: bool,
    strip_headers: bool,
}

#[derive(Clone, Default)]
struct Metadata {
    entries: Vec<(String, String)>,
}

impl Metadata {
    fn set(&mut self, key: String, value: String) {
        if let Some(entry) = self.entries.iter_mut().find(|(k, _)| k == &key) {
            entry.1 = value;
        } else {
            self.entries.push((key, value));
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == key) {
            self.entries.remove(pos);
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

impl PartialEq for Metadata {
    fn eq(&self, other: &Self) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .all(|(k, v)| other.entries.iter().any(|(ok, ov)| ok == k && ov == v))
    }
}

struct HeaderEntry {
    level: usize,
    name: String,
}

struct LineChunk {
    content: String,
    metadata: Metadata,
}

fn read_pair(item: &Bound<'_, PyAny>) -> Found<(String, Option<String>)> {
    let (first, second) = if let Ok(tuple) = item.cast_exact::<PyTuple>() {
        if tuple.len() != 2 {
            return Err(Stop::NotMine);
        }
        (tuple.get_item(0)?, tuple.get_item(1)?)
    } else if let Ok(list) = item.cast_exact::<PyList>() {
        if list.len() != 2 {
            return Err(Stop::NotMine);
        }
        (list.get_item(0)?, list.get_item(1)?)
    } else {
        return Err(Stop::NotMine);
    };
    let sep = read_str(&first)?;
    let name = if second.is_none() {
        None
    } else {
        Some(read_str(&second)?)
    };
    Ok((sep, name))
}

fn read_config(me: &Bound<'_, PyAny>) -> Found<HeadersConfig> {
    let py = me.py();
    let Ok(custom_obj) = me.getattr(pyo3::intern!(py, "custom_header_patterns")) else {
        return Err(Stop::NotMine);
    };
    if !custom_obj
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::NotMine)?
        .is_empty()
    {
        return Err(Stop::NotMine);
    }
    let Ok(headers_obj) = me.getattr(pyo3::intern!(py, "headers_to_split_on")) else {
        return Err(Stop::NotMine);
    };
    let headers_list = headers_obj
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    let mut headers = Vec::with_capacity(headers_list.len());
    for item in headers_list.iter() {
        headers.push(read_pair(&item)?);
    }
    Ok(HeadersConfig {
        headers,
        return_each_line: read_bool(me, pyo3::intern!(py, "return_each_line"))?,
        strip_headers: read_bool(me, pyo3::intern!(py, "strip_headers"))?,
    })
}

/// Implements `MarkdownHeaderTextSplitter.split_text` returning `(content, metadata)` pairs.
pub fn split_headers<'py>(
    me: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = me.py();
    let text_str = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let config = read_config(me)?;
    let chunks = if text_str.len()? >= LONG {
        let owned = text::read_owned(text_str)?;
        let printable = Printable::build(py, &owned)?;
        py.detach(move || run_headers(&owned, &config, &printable))?
    } else {
        let cow = text::read(text_str)?;
        let printable = Printable::build(py, &cow)?;
        run_headers(&cow, &config, &printable)?
    };
    let out = PyList::empty(py);
    for (index, chunk) in chunks.into_iter().enumerate() {
        if index.is_multiple_of(SIGNALS) && index > 0 {
            py.check_signals()?;
        }
        let dict = PyDict::new(py);
        for (key, value) in chunk.metadata.entries {
            dict.set_item(PyString::new(py, &key), PyString::new(py, &value))?;
        }
        out.append((PyString::new(py, &chunk.content), dict))?;
    }
    Ok(out)
}

fn strip_and_filter<'a>(line: &'a str, printable: &Printable) -> Cow<'a, str> {
    let stripped = space::strip(line);
    if stripped.chars().all(|ch| printable.is_printable(ch)) {
        Cow::Borrowed(stripped)
    } else {
        Cow::Owned(
            stripped
                .chars()
                .filter(|&ch| printable.is_printable(ch))
                .collect(),
        )
    }
}

fn flush_content(content: &mut Vec<String>, metadata: &Metadata, out: &mut Vec<LineChunk>) {
    if !content.is_empty() {
        out.push(LineChunk {
            content: content.join("\n"),
            metadata: metadata.clone(),
        });
        content.clear();
    }
}

fn update_code_block(stripped: &str, in_code_block: &mut bool, opening_fence: &mut &str) {
    if !*in_code_block {
        if stripped.starts_with("```") && stripped.matches("```").count() == 1 {
            *in_code_block = true;
            *opening_fence = "```";
        } else if stripped.starts_with("~~~") {
            *in_code_block = true;
            *opening_fence = "~~~";
        }
    } else if stripped.starts_with(*opening_fence) {
        *in_code_block = false;
        *opening_fence = "";
    }
}

fn match_header(
    stripped: &str,
    headers: &[(String, Option<String>)],
    header_stack: &mut Vec<HeaderEntry>,
    initial_metadata: &mut Metadata,
) -> bool {
    for (sep, name) in headers {
        let Some(after) = stripped.strip_prefix(sep.as_str()) else {
            continue;
        };
        if !after.is_empty() && !after.starts_with(' ') {
            continue;
        }
        if let Some(name) = name {
            let level = sep.bytes().filter(|&b| b == b'#').count();
            while let Some(top) = header_stack.last()
                && top.level >= level
            {
                if let Some(popped) = header_stack.pop() {
                    initial_metadata.remove(&popped.name);
                }
            }
            header_stack.push(HeaderEntry {
                level,
                name: name.clone(),
            });
            initial_metadata.set(name.clone(), space::strip(after).to_owned());
        }
        return true;
    }
    false
}

fn run_headers(text: &str, config: &HeadersConfig, printable: &Printable) -> Found<Vec<LineChunk>> {
    let (mut watch, mut lines_out, mut current_content) =
        (Watch::default(), Vec::new(), Vec::new());
    let (mut current_metadata, mut initial_metadata) = (Metadata::default(), Metadata::default());
    let (mut header_stack, mut in_code_block, mut opening_fence) = (Vec::new(), false, "");

    for line in text.split('\n') {
        watch.step()?;
        let stripped = strip_and_filter(line, printable);
        update_code_block(&stripped, &mut in_code_block, &mut opening_fence);
        if in_code_block {
            current_content.push(stripped.into_owned());
            continue;
        }
        if match_header(
            &stripped,
            &config.headers,
            &mut header_stack,
            &mut initial_metadata,
        ) {
            flush_content(&mut current_content, &current_metadata, &mut lines_out);
            if !config.strip_headers {
                current_content.push(stripped.into_owned());
            }
        } else if !stripped.is_empty() {
            current_content.push(stripped.into_owned());
        } else {
            flush_content(&mut current_content, &current_metadata, &mut lines_out);
        }
        current_metadata = initial_metadata.clone();
    }
    flush_content(&mut current_content, &current_metadata, &mut lines_out);
    if config.return_each_line {
        Ok(lines_out)
    } else {
        aggregate(lines_out, config.strip_headers, &mut watch)
    }
}

fn aggregate(
    lines: Vec<LineChunk>,
    strip_headers: bool,
    watch: &mut Watch,
) -> Found<Vec<LineChunk>> {
    let mut out: Vec<LineChunk> = Vec::new();
    for line in lines {
        watch.step()?;
        if let Some(last) = out.last_mut() {
            if last.metadata == line.metadata {
                last.content.push_str("  \n");
                last.content.push_str(&line.content);
                continue;
            }
            if last.metadata.len() < line.metadata.len() {
                let last_line = last.content.rsplit('\n').next().unwrap_or("");
                let Some(&first) = last_line.as_bytes().first() else {
                    return Err(Stop::NotMine);
                };
                if first == b'#' && !strip_headers {
                    last.content.push_str("  \n");
                    last.content.push_str(&line.content);
                    last.metadata = line.metadata;
                    continue;
                }
            }
        }
        out.push(line);
    }
    Ok(out)
}
