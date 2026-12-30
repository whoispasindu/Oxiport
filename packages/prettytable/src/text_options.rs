//! Reads plain-text rendering configuration from `PrettyTable` and `options`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyString};

use crate::options::{
    MAX_WIDTH, as_table_dict, read_aligns, read_bool, read_hrule, read_nonempty_opt_str,
    read_padding, read_selected, read_usize, read_valigns, read_vrule, req,
};
use crate::stop::{Found, Stop};
use crate::text;
use crate::types::{BorderChars, Classes, HeaderStyle, Junctions, TextConfig};

/// Integer value of `TableStyle.MARKDOWN`.
const MARKDOWN_STYLE: i64 = 13;

/// Reads all options and table settings required to render a plain-text table.
pub fn read_text_config(
    dict: &Bound<'_, PyDict>,
    options: &Bound<'_, PyDict>,
    field_names: Vec<String>,
    classes: &Classes,
) -> Found<TextConfig> {
    let py = dict.py();
    let fields_opt = req(options, pyo3::intern!(py, "fields"))?;
    let selected = read_selected(&field_names, &fields_opt, true)?;
    let (lpad, rpad) = read_padding(options)?;
    let (options_title, effective_title) = read_titles(dict, options)?;
    let chars = read_border_chars(dict, options)?;
    let min_w_key = pyo3::intern!(py, "_min_width");
    let max_w_key = pyo3::intern!(py, "_max_width");
    Ok(TextConfig {
        align: read_aligns(dict, &field_names, classes)?,
        valign: read_valigns(dict, &field_names, classes)?,
        none_fmt: read_none_fmt(dict, &field_names, classes)?,
        min_width: read_col_widths(dict, min_w_key, &field_names, classes)?,
        max_width: read_col_widths(dict, max_w_key, &field_names, classes)?,
        field_names,
        selected,
        header: read_bool(&req(options, pyo3::intern!(py, "header"))?)?,
        use_header_width: read_bool(&req(options, pyo3::intern!(py, "use_header_width"))?)?,
        header_style: read_header_style(&req(dict, pyo3::intern!(py, "_header_style"))?)?,
        border: read_bool(&req(options, pyo3::intern!(py, "border"))?)?,
        preserve_internal_border: read_bool(&req(
            options,
            pyo3::intern!(py, "preserve_internal_border"),
        )?)?,
        hrules: read_hrule(&req(options, pyo3::intern!(py, "hrules"))?, classes)?,
        vrules: read_vrule(&req(options, pyo3::intern!(py, "vrules"))?, classes)?,
        lpad,
        rpad,
        min_table_width: read_opt_width(&req(dict, pyo3::intern!(py, "_min_table_width"))?)?,
        max_table_width: read_opt_width(&req(dict, pyo3::intern!(py, "_max_table_width"))?)?,
        options_title,
        effective_title,
        is_markdown: read_is_markdown(&req(dict, pyo3::intern!(py, "_style"))?, classes)?,
        orgmode: read_orgmode(dict)?,
        break_on_hyphens: read_bool(&req(options, pyo3::intern!(py, "break_on_hyphens"))?)?,
        chars,
    })
}

fn read_border_chars(dict: &Bound<'_, PyDict>, options: &Bound<'_, PyDict>) -> Found<BorderChars> {
    let py = dict.py();
    let self_junc = text::read_owned(&req(dict, pyo3::intern!(py, "_junction_char"))?)?;
    Ok(BorderChars {
        opt_vertical: text::read_owned(&req(options, pyo3::intern!(py, "vertical_char"))?)?,
        self_vertical: text::read_owned(&req(dict, pyo3::intern!(py, "_vertical_char"))?)?,
        horizontal: text::read_owned(&req(options, pyo3::intern!(py, "horizontal_char"))?)?,
        header_horizontal: read_nonempty_opt_str(&req(
            options,
            pyo3::intern!(py, "header_horizontal_char"),
        )?)?,
        self_horizontal_align: read_nonempty_opt_str(&req(
            dict,
            pyo3::intern!(py, "_horizontal_align_char"),
        )?)?,
        self_left_junction: read_junc_fallback(dict, "_left_junction_char", &self_junc)?,
        self_right_junction: read_junc_fallback(dict, "_right_junction_char", &self_junc)?,
        mid: read_junctions(
            options,
            "left_junction_char",
            "junction_char",
            "right_junction_char",
        )?,
        top: read_junctions(
            options,
            "top_left_junction_char",
            "top_junction_char",
            "top_right_junction_char",
        )?,
        bottom: read_junctions(
            options,
            "bottom_left_junction_char",
            "bottom_junction_char",
            "bottom_right_junction_char",
        )?,
    })
}

fn read_none_fmt(
    dict: &Bound<'_, PyDict>,
    field_names: &[String],
    classes: &Classes,
) -> Found<Vec<Option<String>>> {
    let py = dict.py();
    let none_dict = as_table_dict(&req(dict, pyo3::intern!(py, "_none_format"))?, classes)?;
    let mut out = Vec::with_capacity(field_names.len());
    for field in field_names {
        let entry = match none_dict.get_item(PyString::new(py, field))? {
            Some(val) if !val.is_none() => Some(text::read_owned(&val)?),
            _ => None,
        };
        out.push(entry);
    }
    Ok(out)
}

fn read_col_widths(
    dict: &Bound<'_, PyDict>,
    attr: &Bound<'_, PyString>,
    field_names: &[String],
    classes: &Classes,
) -> Found<Vec<Option<usize>>> {
    let py = dict.py();
    let width_dict = as_table_dict(&req(dict, attr)?, classes)?;
    let mut out = Vec::with_capacity(field_names.len());
    for field in field_names {
        let entry = match width_dict.get_item(PyString::new(py, field))? {
            Some(val) => Some(read_usize(&val, MAX_WIDTH)?),
            None => None,
        };
        out.push(entry);
    }
    Ok(out)
}

fn read_opt_width(value: &Bound<'_, PyAny>) -> Found<Option<usize>> {
    if value.is_none() {
        return Ok(None);
    }
    let w = read_usize(value, MAX_WIDTH)?;
    Ok((w > 0).then_some(w))
}

fn read_titles(
    dict: &Bound<'_, PyDict>,
    options: &Bound<'_, PyDict>,
) -> Found<(Option<String>, Option<String>)> {
    let py = dict.py();
    let opt_title = read_nonempty_opt_str(&req(options, pyo3::intern!(py, "title"))?)?;
    let self_title = read_nonempty_opt_str(&req(dict, pyo3::intern!(py, "_title"))?)?;
    let effective = opt_title.clone().or(self_title);
    Ok((opt_title, effective))
}

fn read_junc_fallback(dict: &Bound<'_, PyDict>, attr: &str, fallback: &str) -> Found<String> {
    let val = req(dict, &PyString::intern(dict.py(), attr))?;
    match read_nonempty_opt_str(&val)? {
        Some(s) => Ok(s),
        None => Ok(fallback.to_owned()),
    }
}

fn read_junctions(
    options: &Bound<'_, PyDict>,
    left: &str,
    mid: &str,
    right: &str,
) -> Found<Junctions> {
    let py = options.py();
    Ok(Junctions {
        left: text::read_owned(&req(options, &PyString::intern(py, left))?)?,
        mid: text::read_owned(&req(options, &PyString::intern(py, mid))?)?,
        right: text::read_owned(&req(options, &PyString::intern(py, right))?)?,
    })
}

fn read_header_style(value: &Bound<'_, PyAny>) -> Found<HeaderStyle> {
    if value.is_none() {
        return Ok(HeaderStyle::None);
    }
    let s = value.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    match &*text::read(s)? {
        "cap" => Ok(HeaderStyle::Cap),
        "title" => Ok(HeaderStyle::Title),
        "upper" => Ok(HeaderStyle::Upper),
        "lower" => Ok(HeaderStyle::Lower),
        _ => Err(Stop::NotMine),
    }
}

fn read_is_markdown(value: &Bound<'_, PyAny>, classes: &Classes) -> Found<bool> {
    if value.is_none() {
        return Ok(false);
    }
    if !value.is_exact_instance_of::<PyInt>() && !value.get_type().is(&classes.table_style) {
        return Err(Stop::NotMine);
    }
    Ok(value.extract::<i64>().map_err(|_| Stop::NotMine)? == MARKDOWN_STYLE)
}

fn read_orgmode(dict: &Bound<'_, PyDict>) -> Found<bool> {
    match dict.get_item(pyo3::intern!(dict.py(), "orgmode"))? {
        None => Ok(false),
        Some(val) => read_bool(&val),
    }
}
