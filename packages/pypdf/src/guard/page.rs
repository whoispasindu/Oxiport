//! Definitions used when extracting text directly from a page.

use super::{Modules, Names, groups::dict_of};
use pyo3::prelude::*;

pub fn group(m: &Modules<'_>) -> PyResult<Vec<Names>> {
    let e = &m.extractor;
    let ds = &m.generic_data_structures;
    let mut names = vec![
        Names::new(
            &m.page,
            &["TextExtraction", "ContentStream", "NameObject", "Font"],
        )?,
        Names::new(
            e,
            &[
                "TextExtraction",
                "_FontState",
                "_PendingMove",
                "_get_number_operand",
                "Font",
                "FontDescriptor",
                "ArrayObject",
                "NameObject",
                "FloatObject",
                "NumberObject",
                "encoding_dict_from_named_encoding",
                "mult",
                "orient",
                "get_display_str",
                "measure_shown_string",
                "crlf_space_check",
                "OrientationNotFoundError",
            ],
        )?,
        Names::new(
            &m.text_extraction,
            &[
                "ContentStream",
                "TextStringObject",
                "measure_shown_string",
                "get_display_str",
                "crlf_space_check",
                "_get_content_stream_for_text",
            ],
        )?,
        Names::new(
            &dict_of(ds, "ContentStream")?,
            &[
                "__init__",
                "get_data",
                "operations",
                "_parse_content_stream",
            ],
        )?,
    ];
    for class in [
        "TextExtraction",
        "_FontState",
        "_PendingMove",
        "Font",
        "FontDescriptor",
    ] {
        names.push(Names::class(e, class)?);
    }
    Ok(names)
}
