//! Line-break and word-spacing check matching `_text_extraction.crlf_space_check`.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt, PyList, PyString, PyTuple};

use crate::stop::{Found, Stop};
use crate::text::crlf_eval::{Decision, LineSpan, Metrics, evaluate, py_max_num, py_min_num};
use crate::text::matrix::{Num, extract_matrix, mult_nums, orient_nums};

/// Return type matching `(text, output, cm_prev, tm_prev, line_span)`.
pub type CrlfResult<'py> = (
    Bound<'py, PyString>,
    Bound<'py, PyString>,
    Bound<'py, PyList>,
    Bound<'py, PyList>,
    (i32, Bound<'py, PyAny>, Bound<'py, PyAny>),
);

type SpanOut<'py> = (i32, Bound<'py, PyAny>, Bound<'py, PyAny>);

struct TextPair<'py, 'a> {
    text_py: &'a Bound<'py, PyString>,
    output_py: &'a Bound<'py, PyString>,
    last_char: Option<char>,
}

/// The last character, read without converting the whole text.
fn last_char(text: &Bound<'_, PyString>) -> Found<Option<char>> {
    let Some(at) = text.len()?.checked_sub(1) else {
        return Ok(None);
    };
    let last = text.get_item(at)?;
    Ok(Some(last.extract().map_err(|_| Stop::NotMine)?))
}

fn check_orientation(orientations: &Bound<'_, PyAny>, target: i32) -> Found<()> {
    let tuple = orientations
        .cast_exact::<PyTuple>()
        .map_err(|_| Stop::NotMine)?;
    let mut found = false;
    for item in tuple.iter() {
        if !item.is_exact_instance_of::<PyInt>() {
            return Err(Stop::NotMine);
        }
        let val = item.extract::<i64>().map_err(|_| Stop::NotMine)?;
        if val == i64::from(target) {
            found = true;
        }
    }
    found.then_some(()).ok_or(Stop::NotMine)
}

fn parse_line_span(obj: &Bound<'_, PyAny>, expected_axis: i32) -> Found<Option<LineSpan>> {
    if obj.is_none() {
        return Ok(None);
    }
    let tuple = obj.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    if tuple.len() < 3 {
        return Err(Stop::NotMine);
    }
    let idx_obj = tuple.get_item(0)?;
    if !idx_obj.is_exact_instance_of::<PyInt>() {
        return Err(Stop::NotMine);
    }
    let idx = idx_obj.extract::<i64>().map_err(|_| Stop::NotMine)?;
    if idx != i64::from(expected_axis) {
        return Ok(Some(LineSpan {
            axis_index: -1,
            bounds: None,
        }));
    }
    let lower = Num::from_py(&tuple.get_item(1)?)?;
    let upper = Num::from_py(&tuple.get_item(2)?)?;
    Ok(Some(LineSpan {
        axis_index: expected_axis,
        bounds: Some((lower, upper)),
    }))
}

fn extract_pair<'py>(obj: &Bound<'py, PyAny>) -> Found<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    let tuple = obj.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    if tuple.len() < 2 {
        return Err(Stop::NotMine);
    }
    Ok((tuple.get_item(0)?, tuple.get_item(1)?))
}

fn extract_metrics(obj: &Bound<'_, PyAny>) -> Found<Metrics> {
    let tuple = obj.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    if tuple.len() != 4 {
        return Err(Stop::NotMine);
    }
    Ok(Metrics {
        font_size: Num::from_py(&tuple.get_item(0)?)?,
        str_widths: Num::from_py(&tuple.get_item(1)?)?,
        spacewidth: Num::from_py(&tuple.get_item(2)?)?,
        str_height: Num::from_py(&tuple.get_item(3)?)?,
    })
}

fn finish_text<'py>(
    py: Python<'py>,
    pair: &TextPair<'py, '_>,
    dec: &Decision,
    met: &Metrics,
    span: Option<&LineSpan>,
    has_visitor: bool,
) -> Found<(Bound<'py, PyString>, Bound<'py, PyString>, SpanOut<'py>)> {
    if dec.distance > dec.threshold {
        let (new_text, new_output) = if pair.last_char.is_some_and(|c| c != '\n') {
            if has_visitor {
                return Err(Stop::NotMine);
            }
            let line = pair.text_py.add(intern!(py, "\n"))?;
            let combined = pair.output_py.add(line)?;
            (
                PyString::new(py, ""),
                combined.cast_into().map_err(|_| Stop::NotMine)?,
            )
        } else {
            (pair.text_py.clone(), pair.output_py.clone())
        };
        let ax = dec.axis.into_py(py);
        return Ok((new_text, new_output, (dec.axis_index, ax.clone(), ax)));
    }
    let moved_other = dec.moved_height.abs() > dec.threshold;
    let gap = met.spacewidth.add(met.str_widths)?.as_exact_f64()? * dec.scales.prev_x;
    let wants_space = moved_other || dec.moved_width >= gap;
    let new_text = if wants_space && pair.last_char.is_some_and(|c| c != ' ') {
        let spaced = pair.text_py.add(intern!(py, " "))?;
        spaced.cast_into().map_err(|_| Stop::NotMine)?
    } else {
        pair.text_py.clone()
    };
    let keep_span = pair.last_char.is_some_and(|c| c != '\n');
    let out_span = match span {
        Some(LineSpan {
            axis_index,
            bounds: Some((lo, hi)),
        }) if keep_span && *axis_index == dec.axis_index => {
            let new_lo = py_min_num(*lo, dec.axis)?.into_py(py);
            let new_hi = py_max_num(*hi, dec.axis)?.into_py(py);
            (dec.axis_index, new_lo, new_hi)
        }
        _ => {
            let ax = dec.axis.into_py(py);
            (dec.axis_index, ax.clone(), ax)
        }
    };
    Ok((new_text, pair.output_py.clone(), out_span))
}

/// Fast path for `_text_extraction.crlf_space_check`.
pub fn crlf_space_check<'py>(
    texts: &Bound<'py, PyAny>,
    matrices: &Bound<'py, PyAny>,
    orientations: &Bound<'py, PyAny>,
    metrics: &Bound<'py, PyAny>,
    line_span: &Bound<'py, PyAny>,
    has_visitor: &Bound<'py, PyAny>,
) -> Found<CrlfResult<'py>> {
    let py = texts.py();
    let (text_obj, output_obj) = extract_pair(texts)?;
    let text_py = text_obj
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    let output_py = output_obj
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    let vis_bool = has_visitor
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?;
    let has_vis = vis_bool.is_true();
    let mat_tuple = matrices
        .cast_exact::<PyTuple>()
        .map_err(|_| Stop::NotMine)?;
    if mat_tuple.len() != 3 {
        return Err(Stop::NotMine);
    }
    let (cm_prev_obj, tm_prev_obj) = extract_pair(&mat_tuple.get_item(0)?)?;
    let (cm_mat_obj, tm_mat_obj) = extract_pair(&mat_tuple.get_item(1)?)?;
    extract_pair(&mat_tuple.get_item(2)?)?;
    let cm_mat_list = cm_mat_obj
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    let tm_mat_list = tm_mat_obj
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    let m_prev = mult_nums(
        &extract_matrix(&tm_prev_obj)?,
        &extract_matrix(&cm_prev_obj)?,
    )?;
    let m = mult_nums(&extract_matrix(&tm_mat_obj)?, &extract_matrix(&cm_mat_obj)?)?;
    let orientation = orient_nums(&m);
    check_orientation(orientations, orientation)?;
    let axis_index = match orientation {
        0 | 180 => 5,
        _ => 4,
    };
    let span = parse_line_span(line_span, axis_index)?;
    let met = extract_metrics(metrics)?;
    let dec = evaluate(&m_prev, &m, orientation, &met, span.as_ref())?;
    let last_char = last_char(text_py)?.map_or_else(|| last_char(output_py), |c| Ok(Some(c)))?;
    let pair = TextPair {
        text_py,
        output_py,
        last_char,
    };
    let (out_text, out_output, out_span) =
        finish_text(py, &pair, &dec, &met, span.as_ref(), has_vis)?;
    let new_cm = cm_mat_list.get_slice(0, cm_mat_list.len());
    let new_tm = tm_mat_list.get_slice(0, tm_mat_list.len());
    Ok((out_text, out_output, new_cm, new_tm, out_span))
}
