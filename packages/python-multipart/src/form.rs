//! Fast whole-body path for `FormParser.write`.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::cells::{FormCodes, MultipartCells, QueryCells};
use crate::event::{MultipartState, QueryEvent, QueryState, run_detached};
use crate::machine::run_multipart;
use crate::parser::{
    Refs, check_no_overrides, exceeds_limit, read_exact_i64, read_multipart_parser,
    read_query_parser, write_multipart_parser, write_query_parser,
};
use crate::parts::{
    FinishedQueryField, PartSpec, build_query_field, collect_multipart_parts, collect_query_fields,
    emit_multipart_part,
};
use crate::query::run_querystring;
use crate::stop::{Found, Stop};

/// Executes the fast path for `FormParser.write(data)` on fresh whole-body writes.
pub fn run_form(
    me: &Bound<'_, PyAny>,
    data: &Bound<'_, PyAny>,
    refs: &Refs,
    codes: &FormCodes,
) -> Found<usize> {
    let py = me.py();
    if !me.get_type().is(&refs.form_parser) {
        return Err(Stop::NotMine);
    }
    check_no_overrides(me, &["write"])?;
    let data = data.cast_exact::<PyBytes>().map_err(|_| Stop::NotMine)?;
    let data_len = data.as_bytes().len();
    let bytes_received = read_exact_i64(&me.getattr(pyo3::intern!(py, "bytes_received"))?)?;
    let len_i64 = i64::try_from(data_len).map_err(|_| Stop::NotMine)?;
    let next_received = bytes_received.checked_add(len_i64).ok_or(Stop::NotMine)?;
    let parser = me.getattr(pyo3::intern!(py, "parser"))?;
    if read_exact_i64(&parser.getattr(pyo3::intern!(py, "_current_size"))?)? != 0 {
        return Err(Stop::NotMine);
    }
    let max_size = parser.getattr(pyo3::intern!(py, "max_size"))?;
    if exceeds_limit(py, data_len, &max_size)? {
        return Err(Stop::NotMine);
    }
    if parser.get_type().is(&refs.multipart_parser) {
        run_form_multipart(me, &parser, data, next_received, refs, codes)
    } else if parser.get_type().is(&refs.querystring_parser) {
        run_form_querystring(me, &parser, data, next_received, refs, codes)
    } else {
        Err(Stop::NotMine)
    }
}

fn run_form_multipart(
    me: &Bound<'_, PyAny>,
    parser: &Bound<'_, PyAny>,
    data: &Bound<'_, PyBytes>,
    next_received: i64,
    refs: &Refs,
    codes: &FormCodes,
) -> Found<usize> {
    let py = me.py();
    let (input, boundary, marks_dict) = read_multipart_parser(parser, refs, &["write"])?;
    if input.state != MultipartState::Start
        || input.index != 0
        || input.flags != 0
        || !marks_dict.is_empty()
    {
        return Err(Stop::NotMine);
    }
    let callbacks = parser.getattr(pyo3::intern!(py, "callbacks"))?;
    let cells = codes.extract_multipart_cells(me, &callbacks, refs)?;
    let raw = data.as_bytes();
    let b_raw = boundary.as_bytes();
    let out = run_detached(py, raw.len(), || run_multipart(raw, b_raw, input))?;
    if out.state != MultipartState::End {
        return Err(Stop::NotMine);
    }
    let parts = collect_multipart_parts(raw, b_raw, &out.events)?;
    check_multipart_limits(py, &parts, &cells)?;
    me.setattr(pyo3::intern!(py, "bytes_received"), next_received)?;
    for part in &parts {
        emit_multipart_part(
            me,
            refs,
            raw,
            b_raw,
            part,
            (&cells.on_field, &cells.on_file),
        )?;
    }
    let on_end = me.getattr(pyo3::intern!(py, "on_end"))?;
    if !on_end.is_none() {
        on_end.call0()?;
    }
    write_multipart_parser(parser, refs, &out)?;
    parser.setattr(pyo3::intern!(py, "_current_size"), raw.len())?;
    Ok(raw.len())
}

fn check_multipart_limits(
    py: Python<'_>,
    parts: &[PartSpec],
    cells: &MultipartCells<'_>,
) -> Found<()> {
    let mut field_count = 0usize;
    for part in parts {
        if part.file_name.is_none() {
            field_count += 1;
            if exceeds_limit(py, field_count, &cells.max_fields)? {
                return Err(Stop::NotMine);
            }
            let size = part
                .field_name
                .len()
                .checked_add(part.data_len)
                .ok_or(Stop::NotMine)?;
            if exceeds_limit(py, size, &cells.max_field_size)? {
                return Err(Stop::NotMine);
            }
        }
    }
    Ok(())
}

fn run_form_querystring(
    me: &Bound<'_, PyAny>,
    parser: &Bound<'_, PyAny>,
    data: &Bound<'_, PyBytes>,
    next_received: i64,
    refs: &Refs,
    codes: &FormCodes,
) -> Found<usize> {
    let py = me.py();
    let (state, found_sep, strict) = read_query_parser(parser, refs, &["write"])?;
    if state != QueryState::BeforeField || found_sep {
        return Err(Stop::NotMine);
    }
    let callbacks = parser.getattr(pyo3::intern!(py, "callbacks"))?;
    let cells = codes.extract_query_cells(me, &callbacks, refs)?;
    let raw = data.as_bytes();
    let out = run_detached(py, raw.len(), || {
        run_querystring(raw, state, found_sep, strict)
    })?;
    let (finished, tail, tail_size) = collect_query_fields(&out.events)?;
    check_query_limits(py, &finished, !tail.is_empty(), tail_size, &cells)?;
    me.setattr(pyo3::intern!(py, "bytes_received"), next_received)?;
    for field in &finished {
        let py_field = build_query_field(py, refs, raw, field)?;
        if cells.on_field.is_truthy()? {
            cells.on_field.call1((&py_field,))?;
        }
    }
    cells
        .field_count_cell
        .setattr(pyo3::intern!(py, "cell_contents"), finished.len())?;
    replay_query_tail(&cells, data, tail)?;
    write_query_parser(parser, refs, out.state, out.found_sep)?;
    parser.setattr(pyo3::intern!(py, "_current_size"), raw.len())?;
    Ok(raw.len())
}

fn check_query_limits(
    py: Python<'_>,
    finished: &[FinishedQueryField],
    has_tail: bool,
    tail_size: usize,
    cells: &QueryCells<'_>,
) -> Found<()> {
    let total_fields = finished.len() + usize::from(has_tail);
    if total_fields > 0 && exceeds_limit(py, total_fields, &cells.max_fields)? {
        return Err(Stop::NotMine);
    }
    for field in finished {
        let name_len = field.name.1 - field.name.0;
        let data_len = field.data.map_or(0, |(s, e)| e - s);
        let size = name_len.checked_add(data_len).ok_or(Stop::NotMine)?;
        if exceeds_limit(py, size, &cells.max_field_size)? {
            return Err(Stop::NotMine);
        }
    }
    if has_tail && exceeds_limit(py, tail_size, &cells.max_field_size)? {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn replay_query_tail(
    cells: &QueryCells<'_>,
    data: &Bound<'_, PyBytes>,
    tail: &[QueryEvent],
) -> PyResult<()> {
    for &ev in tail {
        match ev {
            QueryEvent::FieldStart => {
                cells.on_field_start.call0()?;
            }
            QueryEvent::FieldName(s, e) => {
                cells.on_field_name.call1((data, s, e))?;
            }
            QueryEvent::FieldData(s, e) => {
                cells.on_field_data.call1((data, s, e))?;
            }
            QueryEvent::FieldEnd => {}
        }
    }
    Ok(())
}
