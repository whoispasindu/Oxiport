//! Renders the current contents of hunks and patches.

use std::fmt::Write;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyString};

use crate::objects::{Classes, exact_list};
use crate::stop::{Found, Stop, Watch};
use crate::views::{attr, int, kind, kind_text, string};

pub fn value<'py>(line: &Bound<'py, PyAny>) -> Found<Bound<'py, PyString>> {
    let value = string(attr(line, pyo3::intern!(line.py(), "value"))?)?;
    value.to_cow().map_err(|_| Stop::NotMine)?;
    Ok(value)
}

pub fn line<'py>(line: &Bound<'py, PyAny>, kind: &str) -> Found<Bound<'py, PyString>> {
    let py = line.py();
    let value = string(attr(line, pyo3::intern!(py, "value"))?)?;
    let text = value.to_cow().map_err(|_| Stop::NotMine)?;
    if text.is_empty() || kind.is_empty() {
        return Err(Stop::NotMine);
    }
    let mut out = String::with_capacity(kind.len().saturating_add(text.len()));
    out.push_str(kind);
    out.push_str(&text);
    Ok(PyString::new(py, &out))
}

fn hunk_text(
    classes: &Classes,
    hunk: &Bound<'_, PyAny>,
    out: &mut String,
    watch: &mut Watch,
) -> Found<()> {
    let py = hunk.py();
    let lines = exact_list(hunk, &classes.hunk)?;
    let src = int(&attr(hunk, pyo3::intern!(py, "source_start"))?)?;
    let src_len = int(&attr(hunk, pyo3::intern!(py, "source_length"))?)?;
    let dst = int(&attr(hunk, pyo3::intern!(py, "target_start"))?)?;
    let dst_len = int(&attr(hunk, pyo3::intern!(py, "target_length"))?)?;
    let section = string(attr(hunk, pyo3::intern!(py, "section_header"))?)?;
    let section = section.to_cow().map_err(|_| Stop::NotMine)?;
    write!(out, "@@ -{src},{src_len} +{dst},{dst_len} @@").map_err(|_| Stop::NotMine)?;
    if !section.is_empty() {
        out.push(' ');
        out.push_str(&section);
    }
    out.push('\n');
    for line in lines.iter() {
        watch.step()?;
        let kind = kind(classes, &line)?;
        let value = string(attr(&line, pyo3::intern!(py, "value"))?)?;
        out.push_str(&kind_text(classes, &kind)?);
        out.push_str(&value.to_cow().map_err(|_| Stop::NotMine)?);
    }
    Ok(())
}

fn filename(
    file: &Bound<'_, PyAny>,
    out: &mut String,
    prefix: &str,
    path: &Bound<'_, PyString>,
    stamp: &Bound<'_, PyString>,
) -> Found<()> {
    let name = string(attr(file, path)?)?;
    let stamp = attr(file, stamp)?;
    out.push_str(prefix);
    out.push_str(&name.to_cow().map_err(|_| Stop::NotMine)?);
    if !stamp.is_none() {
        let stamp = string(stamp)?;
        let value = stamp.to_cow().map_err(|_| Stop::NotMine)?;
        if !value.is_empty() {
            out.push('\t');
            out.push_str(&value);
        }
    }
    out.push('\n');
    Ok(())
}

fn file_text<'py>(
    classes: &Classes,
    file: &Bound<'py, PyAny>,
    out: &mut String,
    watch: &mut Watch,
) -> Found<Option<Bound<'py, PyString>>> {
    let py = file.py();
    let hunks = exact_list(file, &classes.file)?;
    let info = attr(file, pyo3::intern!(py, "patch_info"))?;
    let binary = attr(file, pyo3::intern!(py, "is_binary_file"))?;
    let binary = binary.cast_exact::<PyBool>().map_err(|_| Stop::NotMine)?;
    if !info.is_none() {
        let lines = exact_list(&info, &classes.info)?;
        if hunks.is_empty() && lines.len() == 1 {
            let text = string(lines.get_item(0)?)?;
            text.to_cow().map_err(|_| Stop::NotMine)?;
            return Ok(Some(text));
        }
        for line in lines.iter() {
            watch.step()?;
            let line = string(line)?;
            out.push_str(&line.to_cow().map_err(|_| Stop::NotMine)?);
        }
    }
    if !binary.is_true() && !hunks.is_empty() {
        filename(
            file,
            out,
            "--- ",
            pyo3::intern!(py, "source_file"),
            pyo3::intern!(py, "source_timestamp"),
        )?;
        filename(
            file,
            out,
            "+++ ",
            pyo3::intern!(py, "target_file"),
            pyo3::intern!(py, "target_timestamp"),
        )?;
    }
    for hunk in hunks.iter() {
        watch.step()?;
        hunk_text(classes, &hunk, out, watch)?;
    }
    Ok(None)
}

pub fn render<'py>(classes: &Classes, me: &Bound<'py, PyAny>) -> Found<Bound<'py, PyString>> {
    let mut text = String::new();
    let mut watch = Watch::default();
    let class = me.get_type();
    if class.is(&classes.hunk) {
        hunk_text(classes, me, &mut text, &mut watch)?;
    } else if class.is(&classes.file) {
        if let Some(single) = file_text(classes, me, &mut text, &mut watch)? {
            return Ok(single);
        }
    } else {
        let files = exact_list(me, &classes.patch)?;
        for file in files.iter() {
            watch.step()?;
            if let Some(single) = file_text(classes, &file, &mut text, &mut watch)? {
                if files.len() == 1 {
                    return Ok(single);
                }
                text.push_str(&single.to_cow().map_err(|_| Stop::NotMine)?);
            }
        }
    }
    Ok(PyString::new(me.py(), &text))
}
