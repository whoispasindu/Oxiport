//! Inspects `FormParser.__init__` inner code objects and validates closure cells.

use pyo3::exceptions::PyRuntimeError;
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};

use crate::parser::{Refs, read_exact_i64};
use crate::stop::{Found, Stop};

/// Saved inner code objects and free-variable indices from `FormParser.__init__`.
#[derive(Debug)]
pub struct FormCodes {
    mp_codes: [Py<PyAny>; 7],
    qs_codes: [Py<PyAny>; 4],
    on_end_codes: Vec<Py<PyAny>>,
    mp_idx: [usize; 9],
    qs_idx: [usize; 9],
}

/// Validated closure values for a fresh multipart `FormParser`.
pub struct MultipartCells<'py> {
    pub max_fields: Bound<'py, PyAny>,
    pub max_field_size: Bound<'py, PyAny>,
    pub on_field: Bound<'py, PyAny>,
    pub on_file: Bound<'py, PyAny>,
}

/// Validated closure values and callbacks for a fresh querystring `FormParser`.
pub struct QueryCells<'py> {
    pub field_count_cell: Bound<'py, PyAny>,
    pub max_fields: Bound<'py, PyAny>,
    pub max_field_size: Bound<'py, PyAny>,
    pub on_field: Bound<'py, PyAny>,
    pub on_field_start: Bound<'py, PyAny>,
    pub on_field_name: Bound<'py, PyAny>,
    pub on_field_data: Bound<'py, PyAny>,
}

impl FormCodes {
    pub fn new(module: &Bound<'_, PyAny>, refs: &Refs) -> PyResult<Self> {
        let (by_name, on_end_codes) = collect_inner_codes(module, refs)?;
        let mp = [
            find_code(&by_name, "on_part_begin")?,
            find_code(&by_name, "on_part_data")?,
            find_code(&by_name, "on_part_end")?,
            find_code(&by_name, "on_header_field")?,
            find_code(&by_name, "on_header_value")?,
            find_code(&by_name, "on_header_end")?,
            find_code(&by_name, "on_headers_finished")?,
        ];
        let qs = [
            find_code(&by_name, "on_field_start")?,
            find_code(&by_name, "on_field_name")?,
            find_code(&by_name, "on_field_data")?,
            find_code(&by_name, "on_field_end")?,
        ];
        let mp_idx = mp_indices(&mp)?;
        let qs_idx = qs_indices(&qs)?;
        Ok(Self {
            mp_codes: mp.map(Bound::unbind),
            qs_codes: qs.map(Bound::unbind),
            on_end_codes,
            mp_idx,
            qs_idx,
        })
    }

    pub fn extract_multipart_cells<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        callbacks: &Bound<'py, PyAny>,
        refs: &Refs,
    ) -> Found<MultipartCells<'py>> {
        let dict = callbacks
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?;
        if dict.len() != 8 {
            return Err(Stop::NotMine);
        }
        let [pb, pd, pe, hf, hv, he, hfin] = &self.mp_codes;
        let _ = check_fn(dict, "on_part_begin", pb, refs)?;
        let c_data = check_fn(dict, "on_part_data", pd, refs)?;
        let c_end = check_fn(dict, "on_part_end", pe, refs)?;
        let c_hf = check_fn(dict, "on_header_field", hf, refs)?;
        let c_hv = check_fn(dict, "on_header_value", hv, refs)?;
        let _ = check_fn(dict, "on_header_end", he, refs)?;
        let c_hfin = check_fn(dict, "on_headers_finished", hfin, refs)?;
        let c_on_end = check_on_end_fn(dict, &self.on_end_codes, refs)?;
        let [fc, mf, mfs, i_me, dmfs, ofld, ofil, hn, hv_i] = self.mp_idx;
        if !cell_contents(&c_on_end, 0)?.is(me) || !cell_contents(&c_hfin, i_me)?.is(me) {
            return Err(Stop::NotMine);
        }
        if read_exact_i64(&cell_contents(&c_hfin, fc)?)? != 0
            || !cell_item(&c_hfin, mfs)?.is(&cell_item(&c_data, dmfs)?)
        {
            return Err(Stop::NotMine);
        }
        check_empty_list(&cell_contents(&c_hf, hn)?)?;
        check_empty_list(&cell_contents(&c_hv, hv_i)?)?;
        Ok(MultipartCells {
            max_fields: cell_contents(&c_hfin, mf)?,
            max_field_size: cell_contents(&c_hfin, mfs)?,
            on_field: cell_contents(&c_end, ofld)?,
            on_file: cell_contents(&c_end, ofil)?,
        })
    }

    pub fn extract_query_cells<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        callbacks: &Bound<'py, PyAny>,
        refs: &Refs,
    ) -> Found<QueryCells<'py>> {
        let py = me.py();
        let dict = callbacks
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?;
        if dict.len() != 5 {
            return Err(Stop::NotMine);
        }
        let [fs, fnm, fda, fen] = &self.qs_codes;
        let (fn_start, c_start) = check_fn_with(dict, "on_field_start", fs, refs)?;
        let (fn_name, c_name) = check_fn_with(dict, "on_field_name", fnm, refs)?;
        let (fn_data, c_data) = check_fn_with(dict, "on_field_data", fda, refs)?;
        let c_end = check_fn(dict, "on_field_end", fen, refs)?;
        let c_on_end = check_on_end_fn(dict, &self.on_end_codes, refs)?;
        let [fc, mf, nmfs, nbuf, dmfs, df, ef, ebuf, ofld] = self.qs_idx;
        if !cell_contents(&c_on_end, 0)?.is(me) {
            return Err(Stop::NotMine);
        }
        let field_count_cell = cell_item(&c_start, fc)?;
        let count_val = field_count_cell
            .getattr(pyo3::intern!(py, "cell_contents"))
            .map_err(|_| Stop::NotMine)?;
        if read_exact_i64(&count_val)? != 0
            || !cell_item(&c_name, nmfs)?.is(&cell_item(&c_data, dmfs)?)
            || !cell_item(&c_data, df)?.is(&cell_item(&c_end, ef)?)
            || !cell_item(&c_name, nbuf)?.is(&cell_item(&c_end, ebuf)?)
            || !cell_contents(&c_end, ef)?.is_none()
        {
            return Err(Stop::NotMine);
        }
        check_empty_list(&cell_contents(&c_end, ebuf)?)?;
        Ok(QueryCells {
            field_count_cell,
            max_fields: cell_contents(&c_start, mf)?,
            max_field_size: cell_contents(&c_name, nmfs)?,
            on_field: cell_contents(&c_end, ofld)?,
            on_field_start: fn_start,
            on_field_name: fn_name,
            on_field_data: fn_data,
        })
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for code in self
            .mp_codes
            .iter()
            .chain(&self.qs_codes)
            .chain(&self.on_end_codes)
        {
            visit.call(code)?;
        }
        Ok(())
    }
}

fn mp_indices(mp: &[Bound<'_, PyAny>; 7]) -> PyResult<[usize; 9]> {
    let [_, pd, pe, hf, hv, _, hfin] = mp;
    Ok([
        freevar_index(hfin, "field_count")?,
        freevar_index(hfin, "max_fields")?,
        freevar_index(hfin, "max_field_size")?,
        freevar_index(hfin, "self")?,
        freevar_index(pd, "max_field_size")?,
        freevar_index(pe, "on_field")?,
        freevar_index(pe, "on_file")?,
        freevar_index(hf, "header_name")?,
        freevar_index(hv, "header_value")?,
    ])
}

fn qs_indices(qs: &[Bound<'_, PyAny>; 4]) -> PyResult<[usize; 9]> {
    let [fs, fnm, fda, fen] = qs;
    Ok([
        freevar_index(fs, "field_count")?,
        freevar_index(fs, "max_fields")?,
        freevar_index(fnm, "max_field_size")?,
        freevar_index(fnm, "name_buffer")?,
        freevar_index(fda, "max_field_size")?,
        freevar_index(fda, "f")?,
        freevar_index(fen, "f")?,
        freevar_index(fen, "name_buffer")?,
        freevar_index(fen, "on_field")?,
    ])
}

type NamedCodes<'py> = Vec<(String, Bound<'py, PyAny>)>;

fn collect_inner_codes<'py>(
    module: &Bound<'py, PyAny>,
    refs: &Refs,
) -> PyResult<(NamedCodes<'py>, Vec<Py<PyAny>>)> {
    let init_code = module
        .getattr("FormParser")?
        .getattr("__init__")?
        .getattr("__code__")?;
    let consts = init_code.getattr("co_consts")?.cast_into::<PyTuple>()?;
    let mut by_name = Vec::new();
    let mut on_end = Vec::new();
    for item in consts.iter() {
        if !item.get_type().is(&refs.code_type) {
            continue;
        }
        let name = item
            .getattr("co_name")?
            .cast_into::<PyString>()?
            .to_cow()?
            .into_owned();
        if name == "_on_end" {
            let fvs = item.getattr("co_freevars")?.cast_into::<PyTuple>()?;
            if fvs.len() == 1
                && fvs
                    .get_item(0)?
                    .cast::<PyString>()
                    .is_ok_and(|s| s.to_cow().is_ok_and(|c| c.as_ref() == "self"))
            {
                on_end.push(item.unbind());
            }
        } else {
            by_name.push((name, item));
        }
    }
    Ok((by_name, on_end))
}

fn find_code<'py>(
    by_name: &[(String, Bound<'py, PyAny>)],
    target: &str,
) -> PyResult<Bound<'py, PyAny>> {
    by_name
        .iter()
        .find(|(n, _)| n == target)
        .map(|(_, c)| c.clone())
        .ok_or_else(|| PyRuntimeError::new_err(format!("missing inner code {target}")))
}

fn freevar_index(code: &Bound<'_, PyAny>, name: &str) -> PyResult<usize> {
    let fvs = code.getattr("co_freevars")?.cast_into::<PyTuple>()?;
    for (idx, item) in fvs.iter().enumerate() {
        if item.cast::<PyString>()?.to_cow()?.as_ref() == name {
            return Ok(idx);
        }
    }
    Err(PyRuntimeError::new_err(format!("missing freevar {name}")))
}

fn check_fn<'py>(
    dict: &Bound<'py, PyDict>,
    key: &str,
    expected_code: &Py<PyAny>,
    refs: &Refs,
) -> Found<Bound<'py, PyTuple>> {
    Ok(check_fn_with(dict, key, expected_code, refs)?.1)
}

fn check_fn_with<'py>(
    dict: &Bound<'py, PyDict>,
    key: &str,
    expected_code: &Py<PyAny>,
    refs: &Refs,
) -> Found<(Bound<'py, PyAny>, Bound<'py, PyTuple>)> {
    let py = dict.py();
    let func = dict
        .get_item(PyString::intern(py, key))?
        .ok_or(Stop::NotMine)?;
    if !func.get_type().is(&refs.function_type)
        || !func
            .getattr(pyo3::intern!(py, "__code__"))?
            .is(expected_code)
        || !func
            .getattr(pyo3::intern!(py, "__globals__"))?
            .is(&refs.module_dict)
    {
        return Err(Stop::NotMine);
    }
    let closure = func
        .getattr(pyo3::intern!(py, "__closure__"))?
        .cast_into_exact::<PyTuple>()
        .map_err(|_| Stop::NotMine)?;
    Ok((func, closure))
}

fn check_on_end_fn<'py>(
    dict: &Bound<'py, PyDict>,
    codes: &[Py<PyAny>],
    refs: &Refs,
) -> Found<Bound<'py, PyTuple>> {
    let py = dict.py();
    let func = dict
        .get_item(pyo3::intern!(py, "on_end"))?
        .ok_or(Stop::NotMine)?;
    if !func.get_type().is(&refs.function_type)
        || !func
            .getattr(pyo3::intern!(py, "__globals__"))?
            .is(&refs.module_dict)
        || !codes.iter().any(|saved| {
            func.getattr(pyo3::intern!(py, "__code__"))
                .is_ok_and(|c| c.is(saved))
        })
    {
        return Err(Stop::NotMine);
    }
    func.getattr(pyo3::intern!(py, "__closure__"))?
        .cast_into_exact::<PyTuple>()
        .map_err(|_| Stop::NotMine)
}

fn cell_item<'py>(closure: &Bound<'py, PyTuple>, idx: usize) -> Found<Bound<'py, PyAny>> {
    closure.get_item(idx).map_err(|_| Stop::NotMine)
}

fn cell_contents<'py>(closure: &Bound<'py, PyTuple>, idx: usize) -> Found<Bound<'py, PyAny>> {
    cell_item(closure, idx)?
        .getattr(pyo3::intern!(closure.py(), "cell_contents"))
        .map_err(|_| Stop::NotMine)
}

fn check_empty_list(obj: &Bound<'_, PyAny>) -> Found<()> {
    if !obj
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?
        .is_empty()
    {
        return Err(Stop::NotMine);
    }
    Ok(())
}
