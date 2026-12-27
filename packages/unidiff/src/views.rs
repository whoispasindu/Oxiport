//! Counts and source or target lines of Python objects.

use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyString};

use crate::objects::{Classes, exact_list};
use crate::stop::{Found, Stop, Watch};

pub use crate::render::render;

pub fn attr<'py>(me: &Bound<'py, PyAny>, name: &Bound<'py, PyString>) -> Found<Bound<'py, PyAny>> {
    me.getattr(name).map_err(|_| Stop::NotMine)
}

pub fn string(value: Bound<'_, PyAny>) -> Found<Bound<'_, PyString>> {
    value.cast_into_exact().map_err(|_| Stop::NotMine)
}

pub fn int(value: &Bound<'_, PyAny>) -> Found<i64> {
    if !value.is_exact_instance_of::<PyInt>() {
        return Err(Stop::NotMine);
    }
    value.extract().map_err(|_| Stop::NotMine)
}

pub fn kind<'py>(classes: &Classes, line: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
    if !line.get_type().is(&classes.line) {
        return Err(Stop::NotMine);
    }
    attr(line, pyo3::intern!(line.py(), "line_type"))
}

pub fn kind_text<'a>(
    classes: &Classes,
    value: &'a Bound<'_, PyAny>,
) -> Found<std::borrow::Cow<'a, str>> {
    let [added, removed, context, marker, empty] = &classes.kinds;
    let text = if value.is(added) {
        "+"
    } else if value.is(removed) {
        "-"
    } else if value.is(context) {
        " "
    } else if value.is(marker) {
        "\\"
    } else if value.is(empty) {
        ""
    } else {
        return value
            .cast_exact::<PyString>()
            .map_err(|_| Stop::NotMine)?
            .to_cow()
            .map_err(|_| Stop::NotMine);
    };
    Ok(std::borrow::Cow::Borrowed(text))
}

fn stock_side(hunk: &Bound<'_, PyAny>, name: &str) -> Found<()> {
    if hunk
        .getattr(pyo3::intern!(hunk.py(), "__dict__"))?
        .contains(name)?
    {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn hunk_count(
    classes: &Classes,
    hunk: &Bound<'_, PyAny>,
    added: bool,
    watch: &mut Watch,
) -> Found<i64> {
    let py = hunk.py();
    let lines = exact_list(hunk, &classes.hunk)?;
    let cached = attr(
        hunk,
        if added {
            pyo3::intern!(py, "_added")
        } else {
            pyo3::intern!(py, "_removed")
        },
    )?;
    if !cached.is_none() {
        return int(&cached);
    }
    let [plus, minus, ..] = &classes.kinds;
    let needle = if added { plus } else { minus };
    let mut total = 0;
    for line in lines.iter() {
        watch.step()?;
        let kind = kind(classes, &line)?;
        if kind.is(needle) {
            total += 1;
        } else if !classes.kinds.iter().any(|usual| kind.is(usual)) {
            let text = kind_text(classes, &kind)?;
            total += i64::from(text == if added { "+" } else { "-" });
        }
    }
    Ok(total)
}

fn file_count(
    classes: &Classes,
    file: &Bound<'_, PyAny>,
    added: bool,
    watch: &mut Watch,
) -> Found<i64> {
    let mut total = 0_i64;
    for hunk in exact_list(file, &classes.file)?.iter() {
        watch.step()?;
        total = total
            .checked_add(hunk_count(classes, &hunk, added, watch)?)
            .ok_or(Stop::NotMine)?;
    }
    Ok(total)
}

pub fn count(classes: &Classes, me: &Bound<'_, PyAny>, added: bool) -> Found<i64> {
    let mut watch = Watch::default();
    let class = me.get_type();
    if class.is(&classes.hunk) {
        return hunk_count(classes, me, added, &mut watch);
    }
    if class.is(&classes.file) {
        return file_count(classes, me, added, &mut watch);
    }
    let mut total = 0_i64;
    for file in exact_list(me, &classes.patch)?.iter() {
        watch.step()?;
        total = total
            .checked_add(file_count(classes, &file, added, &mut watch)?)
            .ok_or(Stop::NotMine)?;
    }
    Ok(total)
}

pub fn side<'py>(
    classes: &Classes,
    hunk: &Bound<'py, PyAny>,
    target: bool,
) -> Found<Bound<'py, PyList>> {
    let lines = exact_list(hunk, &classes.hunk)?;
    let py = hunk.py();
    let result = PyList::empty(py);
    let wanted = if target { "+" } else { "-" };
    stock_side(
        hunk,
        if target {
            "target_lines"
        } else {
            "source_lines"
        },
    )?;
    let mut watch = Watch::default();
    for line in lines.iter() {
        watch.step()?;
        let kind = kind(classes, &line)?;
        let text = kind_text(classes, &kind)?;
        if text == " " || text == wanted {
            result.append(crate::render::line(&line, &text)?)?;
        }
    }
    Ok(result)
}

pub fn valid(classes: &Classes, hunk: &Bound<'_, PyAny>) -> Found<bool> {
    let lines = exact_list(hunk, &classes.hunk)?;
    let py = hunk.py();
    stock_side(hunk, "source_lines")?;
    stock_side(hunk, "target_lines")?;
    let mut source = 0_i64;
    let mut target = 0_i64;
    let mut watch = Watch::default();
    for line in lines.iter() {
        watch.step()?;
        let kind = kind(classes, &line)?;
        match kind_text(classes, &kind)?.as_ref() {
            " " => {
                source += 1;
                target += 1;
            }
            "+" => target += 1,
            "-" => source += 1,
            _ => continue,
        }
        crate::render::value(&line)?;
    }
    Ok(
        source == int(&attr(hunk, pyo3::intern!(py, "source_length"))?)?
            && target == int(&attr(hunk, pyo3::intern!(py, "target_length"))?)?,
    )
}
