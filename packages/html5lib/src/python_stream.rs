//! Checks of the tokenizer and input stream objects.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString, PyTuple};

use crate::python::{check_allowed_keys, get_exact_bool, is_bound_method};
use crate::saved::Saved;
use crate::stop::{Found, Stop};
use crate::token::Content;

/// Checks the tokenizer object and its stream.
pub fn check_tokenizer<'py>(
    saved: &Saved,
    parser_obj: &Bound<'py, PyAny>,
    tok_obj: &Bound<'py, PyAny>,
) -> Found<(Content, Bound<'py, PyAny>, Bound<'py, PyAny>, bool)> {
    let py = tok_obj.py();
    if !tok_obj.get_type().is(&saved.tokenizer_class) {
        return Err(Stop::NotMine);
    }
    let tdict_any = tok_obj.getattr(pyo3::intern!(py, "__dict__"))?;
    let tdict = tdict_any.cast::<PyDict>().map_err(|_| Stop::NotMine)?;
    check_allowed_keys(tdict, TOKENIZER_KEYS)?;
    let tparser = tdict
        .get_item(pyo3::intern!(py, "parser"))?
        .ok_or(Stop::NotMine)?;
    if !tparser.is(parser_obj)
        || get_exact_bool(tdict, pyo3::intern!(py, "escapeFlag"))?
        || get_exact_bool(tdict, pyo3::intern!(py, "escape"))?
        || !tdict
            .get_item(pyo3::intern!(py, "currentToken"))?
            .ok_or(Stop::NotMine)?
            .is_none()
    {
        return Err(Stop::NotMine);
    }
    let last_four_any = tdict
        .get_item(pyo3::intern!(py, "lastFourChars"))?
        .ok_or(Stop::NotMine)?;
    if !last_four_any
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?
        .is_empty()
    {
        return Err(Stop::NotMine);
    }
    let state = tdict
        .get_item(pyo3::intern!(py, "state"))?
        .ok_or(Stop::NotMine)?;
    let content = match_tokenizer_state(py, saved, tok_obj, &state)?;
    let stream_obj = tdict
        .get_item(pyo3::intern!(py, "stream"))?
        .ok_or(Stop::NotMine)?;
    let (orig_char_encoding, tentative) = check_stream(saved, &stream_obj)?;
    Ok((content, stream_obj, orig_char_encoding, tentative))
}

fn match_tokenizer_state(
    py: Python<'_>,
    saved: &Saved,
    tok_obj: &Bound<'_, PyAny>,
    state: &Bound<'_, PyAny>,
) -> Found<Content> {
    if is_bound_method(py, state, tok_obj, &saved.data_state) {
        Ok(Content::Data)
    } else if is_bound_method(py, state, tok_obj, &saved.rcdata_state) {
        Ok(Content::Rcdata)
    } else if is_bound_method(py, state, tok_obj, &saved.rawtext_state) {
        Ok(Content::Rawtext)
    } else if is_bound_method(py, state, tok_obj, &saved.script_state) {
        Ok(Content::Script)
    } else if is_bound_method(py, state, tok_obj, &saved.plaintext_state) {
        Ok(Content::Plaintext)
    } else {
        Err(Stop::NotMine)
    }
}

fn check_stream<'py>(
    saved: &Saved,
    stream_obj: &Bound<'py, PyAny>,
) -> Found<(Bound<'py, PyAny>, bool)> {
    let py = stream_obj.py();
    let kind = stream_obj.get_type();
    let is_binary = if kind.is(&saved.unicode_stream) {
        false
    } else if kind.is(&saved.binary_stream) {
        true
    } else {
        return Err(Stop::NotMine);
    };
    let sdict_any = stream_obj.getattr(pyo3::intern!(py, "__dict__"))?;
    let sdict = sdict_any.cast::<PyDict>().map_err(|_| Stop::NotMine)?;
    check_allowed_keys(
        sdict,
        if is_binary {
            BINARY_STREAM_KEYS
        } else {
            UNICODE_STREAM_KEYS
        },
    )?;
    let report = sdict
        .get_item(pyo3::intern!(py, "reportCharacterErrors"))?
        .ok_or(Stop::NotMine)?;
    if !is_bound_method(py, &report, stream_obj, &saved.char_errors_ucs4) {
        return Err(Stop::NotMine);
    }
    check_stream_fresh(sdict)?;
    let char_enc = sdict
        .get_item(pyo3::intern!(py, "charEncoding"))?
        .ok_or(Stop::NotMine)?;
    let tup = char_enc
        .cast_exact::<PyTuple>()
        .map_err(|_| Stop::NotMine)?;
    if tup.len() != 2 {
        return Err(Stop::NotMine);
    }
    let conf_any = tup.get_item(1)?;
    let conf = conf_any
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    let tentative = match conf.to_cow().map_err(|_| Stop::NotMine)?.as_ref() {
        "certain" => false,
        "tentative" => true,
        _ => return Err(Stop::NotMine),
    };
    Ok((char_enc, tentative))
}

fn check_stream_fresh(sdict: &Bound<'_, PyDict>) -> Found<()> {
    let py = sdict.py();
    let chunk_any = sdict
        .get_item(pyo3::intern!(py, "chunk"))?
        .ok_or(Stop::NotMine)?;
    let chunk = chunk_any
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?;
    if !chunk.to_cow().map_err(|_| Stop::NotMine)?.is_empty() {
        return Err(Stop::NotMine);
    }
    for key in ["chunkSize", "chunkOffset", "prevNumLines", "prevNumCols"] {
        let val = sdict
            .get_item(PyString::intern(py, key))?
            .ok_or(Stop::NotMine)?;
        if val
            .cast_exact::<PyInt>()
            .ok()
            .and_then(|n| n.extract::<i64>().ok())
            != Some(0)
        {
            return Err(Stop::NotMine);
        }
    }
    let errors_any = sdict
        .get_item(pyo3::intern!(py, "errors"))?
        .ok_or(Stop::NotMine)?;
    if !errors_any
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?
        .is_empty()
    {
        return Err(Stop::NotMine);
    }
    if !sdict
        .get_item(pyo3::intern!(py, "_bufferedCharacter"))?
        .ok_or(Stop::NotMine)?
        .is_none()
    {
        return Err(Stop::NotMine);
    }
    Ok(())
}

const TOKENIZER_KEYS: &[&str] = &[
    "stream",
    "parser",
    "escapeFlag",
    "lastFourChars",
    "state",
    "escape",
    "currentToken",
    "tokenQueue",
];

const UNICODE_STREAM_KEYS: &[&str] = &[
    "reportCharacterErrors",
    "newLines",
    "charEncoding",
    "dataStream",
    "chunk",
    "chunkSize",
    "chunkOffset",
    "errors",
    "prevNumLines",
    "prevNumCols",
    "_bufferedCharacter",
];

const BINARY_STREAM_KEYS: &[&str] = &[
    "reportCharacterErrors",
    "newLines",
    "charEncoding",
    "dataStream",
    "chunk",
    "chunkSize",
    "chunkOffset",
    "errors",
    "prevNumLines",
    "prevNumCols",
    "_bufferedCharacter",
    "rawStream",
    "numBytesMeta",
    "numBytesChardet",
    "override_encoding",
    "transport_encoding",
    "same_origin_parent_encoding",
    "likely_encoding",
    "default_encoding",
];
