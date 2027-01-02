//! Watched `Names` group for the content stream parser.

use pyo3::prelude::*;

use crate::guard::groups::{Modules, dict_of};
use crate::guard::names::Names;

fn content_stream_names(ds: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            ds,
            &[
                "_CONTENT_STREAM_SIMPLE_TOKEN",
                "IndirectPattern",
                "DictionaryObject",
                "NullObject",
                "BooleanObject",
                "IndirectObject",
                "BytesIO",
                "skip_over_comment",
                "skip_over_comments",
                "ContentStream",
                "ArrayObject",
                "FloatObject",
                "NumberObject",
                "NameObject",
                "ByteStringObject",
                "TextStringObject",
                "StreamParsingBudget",
                "get_configuration",
                "WHITESPACES",
                "read_non_whitespace",
                "read_until_regex",
                "read_object",
                "read_string_from_stream",
                "read_hex_string_from_stream",
            ],
        )?,
        Names::new(
            &dict_of(ds, "ContentStream")?,
            &["_OPERATOR_LENGTH_LIMIT", "_check_limits"],
        )?,
        Names::new(
            &dict_of(ds, "ArrayObject")?,
            &["read_from_stream", "_check_limits"],
        )?,
    ])
}

fn content_base_names(base: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            base,
            &[
                "PdfObject",
                "FloatObject",
                "NumberObject",
                "NameObject",
                "ByteStringObject",
                "TextStringObject",
                "BooleanObject",
                "NullObject",
                "IndirectObject",
                "read_until_regex",
                "encode_pdfdocencoding",
                "_pdfdoc_encoding_rev",
            ],
        )?,
        Names::new(&dict_of(base, "PdfObject")?, &[])?,
        Names::new(&dict_of(base, "FloatObject")?, &["__new__"])?,
        Names::new(
            &dict_of(base, "NumberObject")?,
            &[
                "__new__",
                "NumberPattern",
                "_LENGTH_LIMIT",
                "read_from_stream",
            ],
        )?,
        Names::new(
            &dict_of(base, "NameObject")?,
            &[
                "delimiter_pattern",
                "prefix",
                "_LENGTH_LIMIT",
                "CHARSETS",
                "unnumber",
                "renumber_table",
                "read_from_stream",
            ],
        )?,
        Names::new(&dict_of(base, "ByteStringObject")?, &[])?,
        Names::new(&dict_of(base, "TextStringObject")?, &["__new__"])?,
    ])
}

/// Watched names for `ContentStream._parse_content_stream`.
pub fn content_group(modules: &Modules<'_>) -> PyResult<Vec<Names>> {
    let mut group = content_stream_names(&modules.generic_data_structures)?;
    group.extend(content_base_names(&modules.generic_base)?);
    group.push(Names::new(
        &modules.generic_utils,
        &[
            "read_string_from_stream",
            "read_hex_string_from_stream",
            "create_string_object",
            "_create_unicode_string_object",
            "decode_pdfdocencoding",
            "_PDFDOC_DECODE_MAP",
            "__ESCAPE_DICT__",
            "__BACKSLASH_CODE__",
            "_HEX_DIGITS_AND_WHITESPACES",
            "_HEX_STRING_CHUNK_SIZE",
            "WHITESPACES_AS_BYTES",
            "ByteStringObject",
            "TextStringObject",
            "binascii",
        ],
    )?);
    group.push(Names::new(
        &modules.utils,
        &[
            "WHITESPACES",
            "WHITESPACES_AS_BYTES",
            "_READ_UNTIL_REGEX_FIRST_CHUNK_SIZE",
            "_READ_UNTIL_REGEX_MAXIMUM_CHUNK_SIZE",
            "read_non_whitespace",
            "read_until_regex",
        ],
    )?);
    for class in [
        "NullObject",
        "BooleanObject",
        "IndirectObject",
        "StreamParsingBudget",
    ] {
        group.push(Names::class(&modules.generic_data_structures, class)?);
    }
    group.push(Names::new(
        &dict_of(&modules.generic_data_structures, "DictionaryObject")?,
        &["read_from_stream", "_read_stream_data", "__setitem__"],
    )?);
    Ok(group)
}
