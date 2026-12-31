//! Part aggregation and Python `Field`/`File` construction for `FormParser`.

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString};

use crate::event::{Event, Name, QueryEvent, Trailer};
use crate::options::{parse_options_bytes, trim_space_tab};
use crate::parser::Refs;
use crate::stop::{Found, Stop};

/// One slice of raw data belonging to a multipart part.
pub enum PartChunk {
    Slice(usize, usize),
    Partial(Trailer, usize, usize),
}

/// Pre-validated metadata and data slices for one multipart part.
pub struct PartSpec {
    pub field_name: Vec<u8>,
    pub file_name: Option<Vec<u8>>,
    pub content_type: Option<Vec<u8>>,
    pub chunks: Vec<PartChunk>,
    pub data_len: usize,
}

/// One completed querystring field in a single chunk.
pub struct FinishedQueryField {
    pub name: (usize, usize),
    pub data: Option<(usize, usize)>,
}

#[derive(Default)]
struct PartAcc {
    parts: Vec<PartSpec>,
    headers: Vec<(Vec<u8>, Vec<u8>)>,
    hname: Vec<u8>,
    hval: Vec<u8>,
    current: Option<PartSpec>,
}

/// Groups Phase 1 multipart events into validated `PartSpec` entries.
pub fn collect_multipart_parts(
    data: &[u8],
    boundary: &[u8],
    events: &[Event],
) -> Found<Vec<PartSpec>> {
    let mut acc = PartAcc::default();
    for &event in events {
        acc.step(data, boundary, event)?;
    }
    if acc.current.is_some() {
        return Err(Stop::NotMine);
    }
    Ok(acc.parts)
}

impl PartAcc {
    fn step(&mut self, data: &[u8], boundary: &[u8], event: Event) -> Found<()> {
        match event {
            Event::Notify(Name::PartBegin) => {
                self.headers.clear();
                self.hname.clear();
                self.hval.clear();
                self.current = None;
            }
            Event::Slice {
                name: Name::HeaderField,
                start,
                end,
            } if start < end => {
                self.hname
                    .extend_from_slice(data.get(start..end).ok_or(Stop::NotMine)?);
            }
            Event::Slice {
                name: Name::HeaderValue,
                start,
                end,
            } if start < end => {
                self.hval
                    .extend_from_slice(data.get(start..end).ok_or(Stop::NotMine)?);
            }
            Event::Notify(Name::HeaderEnd) => self.finish_header(),
            Event::Notify(Name::HeadersFinished) => {
                self.current = Some(build_part_spec(&self.headers)?);
            }
            Event::Slice {
                name: Name::PartData,
                start,
                end,
            } if start < end => {
                push_chunk(
                    self.current.as_mut().ok_or(Stop::NotMine)?,
                    PartChunk::Slice(start, end),
                    end - start,
                )?;
            }
            Event::Partial {
                trailer,
                start,
                end,
            } if start < end => {
                let max_end = boundary.len() + usize::from(!matches!(trailer, Trailer::None));
                if end > max_end {
                    return Err(Stop::NotMine);
                }
                push_chunk(
                    self.current.as_mut().ok_or(Stop::NotMine)?,
                    PartChunk::Partial(trailer, start, end),
                    end - start,
                )?;
            }
            Event::Notify(Name::PartEnd) => {
                self.parts.push(self.current.take().ok_or(Stop::NotMine)?);
            }
            Event::Lookback { .. } => return Err(Stop::NotMine),
            _ => {}
        }
        Ok(())
    }

    fn finish_header(&mut self) {
        let key = self.hname.to_ascii_lowercase();
        let val = trim_space_tab(&self.hval).to_vec();
        self.hname.clear();
        self.hval.clear();
        self.headers.push((key, val));
    }
}

fn push_chunk(part: &mut PartSpec, chunk: PartChunk, len: usize) -> Found<()> {
    part.data_len = part.data_len.checked_add(len).ok_or(Stop::NotMine)?;
    part.chunks.push(chunk);
    Ok(())
}

fn build_part_spec(headers: &[(Vec<u8>, Vec<u8>)]) -> Found<PartSpec> {
    let find = |name: &[u8]| {
        headers
            .iter()
            .rev()
            .find(|(k, _)| k.as_slice() == name)
            .map(|(_, v)| v.as_slice())
    };
    let disp = find(b"content-disposition").ok_or(Stop::NotMine)?;
    let (_, opts) = parse_options_bytes(disp);
    let field_name = opts
        .iter()
        .rev()
        .find(|(k, _)| k.as_slice() == b"name")
        .map(|(_, v)| v.clone())
        .ok_or(Stop::NotMine)?;
    let file_name = opts
        .iter()
        .rev()
        .find(|(k, _)| k.as_slice() == b"filename")
        .map(|(_, v)| v.clone());
    let content_type = find(b"content-type").map(<[u8]>::to_vec);
    let cte = find(b"content-transfer-encoding").unwrap_or(b"7bit");
    if !matches!(
        cte.to_ascii_lowercase().as_slice(),
        b"7bit" | b"8bit" | b"binary"
    ) {
        return Err(Stop::NotMine);
    }
    Ok(PartSpec {
        field_name,
        file_name,
        content_type,
        chunks: Vec::new(),
        data_len: 0,
    })
}

/// Splits querystring events into finished fields and the trailing unfinished field.
pub fn collect_query_fields(
    events: &[QueryEvent],
) -> Found<(Vec<FinishedQueryField>, &[QueryEvent], usize)> {
    let mut finished = Vec::new();
    let mut cur_start: Option<usize> = None;
    let mut cur_name: Option<(usize, usize)> = None;
    let mut cur_data: Option<(usize, usize)> = None;
    for (idx, &ev) in events.iter().enumerate() {
        match ev {
            QueryEvent::FieldStart if cur_start.is_none() => {
                cur_start = Some(idx);
                cur_name = None;
                cur_data = None;
            }
            QueryEvent::FieldName(s, e) if cur_name.is_none() => cur_name = Some((s, e)),
            QueryEvent::FieldData(s, e) if cur_data.is_none() => cur_data = Some((s, e)),
            QueryEvent::FieldEnd if cur_start.is_some() => {
                finished.push(FinishedQueryField {
                    name: cur_name.unwrap_or((0, 0)),
                    data: cur_data,
                });
                cur_start = None;
                cur_name = None;
                cur_data = None;
            }
            _ => return Err(Stop::NotMine),
        }
    }
    if let Some(start_idx) = cur_start {
        let tail = events.get(start_idx..).ok_or(Stop::NotMine)?;
        let n_len = cur_name.map_or(0, |(s, e)| e - s);
        let d_len = cur_data.map_or(0, |(s, e)| e - s);
        Ok((
            finished,
            tail,
            n_len.checked_add(d_len).ok_or(Stop::NotMine)?,
        ))
    } else {
        Ok((finished, &[], 0))
    }
}

/// Instantiates a `Field` or `File` for `part` and invokes its callback if truthy.
pub fn emit_multipart_part(
    me: &Bound<'_, PyAny>,
    refs: &Refs,
    raw: &[u8],
    boundary: &[u8],
    part: &PartSpec,
    callbacks: (&Bound<'_, PyAny>, &Bound<'_, PyAny>),
) -> PyResult<()> {
    let py = me.py();
    let (on_field, on_file) = callbacks;
    let content_type = part.content_type.as_deref().map(|b| decode_latin1(py, b));
    if let Some(file_name) = &part.file_name {
        let kwargs = PyDict::new(py);
        kwargs.set_item(
            pyo3::intern!(py, "config"),
            me.getattr(pyo3::intern!(py, "config"))?,
        )?;
        kwargs.set_item(pyo3::intern!(py, "content_type"), content_type)?;
        let file = refs.file.bind(py).call(
            (
                PyBytes::new(py, file_name),
                PyBytes::new(py, &part.field_name),
            ),
            Some(&kwargs),
        )?;
        for chunk in &part.chunks {
            let bytes = chunk_to_pybytes(py, chunk, raw, boundary);
            file.call_method1(pyo3::intern!(py, "write"), (bytes,))?;
        }
        file.call_method0(pyo3::intern!(py, "finalize"))?;
        if on_file.is_truthy()? {
            on_file.call1((&file,))?;
        }
    } else {
        let field = build_multipart_field(py, refs, part, content_type, raw, boundary)?;
        if on_field.is_truthy()? {
            on_field.call1((&field,))?;
        }
    }
    Ok(())
}

fn build_multipart_field<'py>(
    py: Python<'py>,
    refs: &Refs,
    part: &PartSpec,
    content_type: Option<Bound<'py, PyString>>,
    raw: &[u8],
    boundary: &[u8],
) -> PyResult<Bound<'py, PyAny>> {
    let field = refs.allocate.bind(py).call1((&refs.field,))?;
    field.setattr(
        pyo3::intern!(py, "_name"),
        PyBytes::new(py, &part.field_name),
    )?;
    let py_chunks: Vec<Bound<'py, PyBytes>> = part
        .chunks
        .iter()
        .map(|chunk| chunk_to_pybytes(py, chunk, raw, boundary))
        .collect();
    let cache = match py_chunks.as_slice() {
        [] => PyBytes::new(py, b""),
        [single] => single.clone(),
        many => {
            let total: usize = many.iter().map(|b| b.as_bytes().len()).sum();
            let mut joined = Vec::with_capacity(total);
            for item in many {
                joined.extend_from_slice(item.as_bytes());
            }
            PyBytes::new(py, &joined)
        }
    };
    field.setattr(pyo3::intern!(py, "_value"), PyList::new(py, &py_chunks)?)?;
    field.setattr(pyo3::intern!(py, "_content_type"), content_type)?;
    field.setattr(pyo3::intern!(py, "_cache"), cache)?;
    Ok(field)
}

/// Builds a finalized `Field` for a completed querystring entry.
pub fn build_query_field<'py>(
    py: Python<'py>,
    refs: &Refs,
    raw: &[u8],
    spec: &FinishedQueryField,
) -> PyResult<Bound<'py, PyAny>> {
    let field = refs.allocate.bind(py).call1((&refs.field,))?;
    let name_bytes = raw.get(spec.name.0..spec.name.1).unwrap_or_default();
    field.setattr(pyo3::intern!(py, "_name"), PyBytes::new(py, name_bytes))?;
    if let Some((s, e)) = spec.data {
        let val = PyBytes::new(py, raw.get(s..e).unwrap_or_default());
        field.setattr(pyo3::intern!(py, "_value"), PyList::new(py, [&val])?)?;
        field.setattr(pyo3::intern!(py, "_content_type"), py.None())?;
        field.setattr(pyo3::intern!(py, "_cache"), val)?;
    } else {
        field.setattr(pyo3::intern!(py, "_value"), PyList::empty(py))?;
        field.setattr(pyo3::intern!(py, "_content_type"), py.None())?;
        field.setattr(pyo3::intern!(py, "_cache"), py.None())?;
    }
    Ok(field)
}

fn chunk_to_pybytes<'py>(
    py: Python<'py>,
    chunk: &PartChunk,
    raw: &[u8],
    boundary: &[u8],
) -> Bound<'py, PyBytes> {
    match *chunk {
        PartChunk::Slice(s, e) => PyBytes::new(py, raw.get(s..e).unwrap_or_default()),
        PartChunk::Partial(trailer, s, e) => match trailer {
            Trailer::None => PyBytes::new(py, boundary.get(s..e).unwrap_or_default()),
            Trailer::Cr | Trailer::Hyphen => {
                let mut buf = Vec::with_capacity(boundary.len() + 1);
                buf.extend_from_slice(boundary);
                buf.push(if matches!(trailer, Trailer::Cr) {
                    b'\r'
                } else {
                    b'-'
                });
                PyBytes::new(py, buf.get(s..e).unwrap_or_default())
            }
        },
    }
}

fn decode_latin1<'py>(py: Python<'py>, bytes: &[u8]) -> Bound<'py, PyString> {
    if bytes.is_ascii()
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        return PyString::new(py, text);
    }
    let text: String = bytes.iter().map(|&b| char::from(b)).collect();
    PyString::new(py, &text)
}
