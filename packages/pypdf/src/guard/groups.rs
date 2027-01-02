//! Builds the watched `Names` groups for filter, scanner and text fast paths.

use pyo3::prelude::*;

use crate::guard::names::Names;

/// Module globals dictionaries passed from `_fast.py` during startup.
pub struct Modules<'py> {
    pub reader: Bound<'py, PyAny>,
    pub cmap: Bound<'py, PyAny>,
    pub page: Bound<'py, PyAny>,
    pub extractor: Bound<'py, PyAny>,
    pub filters: Bound<'py, PyAny>,
    pub codecs: Bound<'py, PyAny>,
    pub predictors: Bound<'py, PyAny>,
    pub utils: Bound<'py, PyAny>,
    pub generic_utils: Bound<'py, PyAny>,
    pub generic_base: Bound<'py, PyAny>,
    pub generic_data_structures: Bound<'py, PyAny>,
    pub text_extraction: Bound<'py, PyAny>,
}

impl<'py> Modules<'py> {
    /// Extracts the expected module dictionaries from the startup mapping.
    pub fn from_mapping(mapping: &Bound<'py, PyAny>) -> PyResult<Self> {
        Ok(Self {
            reader: mapping.get_item("reader")?,
            cmap: mapping.get_item("cmap")?,
            page: mapping.get_item("page")?,
            extractor: mapping.get_item("extractor")?,
            filters: mapping.get_item("filters")?,
            codecs: mapping.get_item("codecs")?,
            predictors: mapping.get_item("predictors")?,
            utils: mapping.get_item("utils")?,
            generic_utils: mapping.get_item("generic_utils")?,
            generic_base: mapping.get_item("generic_base")?,
            generic_data_structures: mapping.get_item("generic_data_structures")?,
            text_extraction: mapping.get_item("text_extraction")?,
        })
    }
}

/// Returns `module[name].__dict__`.
pub fn dict_of<'py>(module: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    module.get_item(name)?.getattr("__dict__")
}

/// Watched names for `LZWDecode.Decoder.decode`.
pub fn lzw_group(filters: &Bound<'_, PyAny>, codecs: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    let codec_attrs = [
        "__init__",
        "decode",
        "CLEAR_TABLE_MARKER",
        "EOD_MARKER",
        "INITIAL_BITS_PER_CODE",
        "MAX_BITS_PER_CODE",
        "_AND_TABLE",
        "_initialize_decoding_table",
        "_next_code_decode",
        "_add_entry_decode",
    ];
    let lzw_cls = filters.get_item("LZWDecode")?;
    let decoder_dict = lzw_cls.getattr("Decoder")?.getattr("__dict__")?;
    Ok(vec![
        Names::new(filters, &["_LzwCodec", "LZWDecode", "get_configuration"])?,
        Names::new(&lzw_cls.getattr("__dict__")?, &["Decoder"])?,
        Names::new(&decoder_dict, &["decode"])?,
        Names::new(
            codecs,
            &[
                "LzwCodec",
                "logger_warning",
                "LimitReachedError",
                "PdfStreamError",
            ],
        )?,
        Names::new(&dict_of(codecs, "LzwCodec")?, &codec_attrs)?,
    ])
}

/// Watched names for `RunLengthDecode.decode`.
pub fn run_length_group(filters: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(
        filters,
        &["get_configuration", "logger_warning", "LimitReachedError"],
    )?])
}

/// Watched names for `ASCII85Decode.decode`.
pub fn ascii85_group(filters: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            filters,
            &[
                "WHITESPACES_AS_BYTES",
                "a85decode",
                "get_configuration",
                "logger_warning",
                "LimitReachedError",
                "PdfStreamError",
                "ASCII85Decode",
            ],
        )?,
        Names::new(
            &dict_of(filters, "ASCII85Decode")?,
            &["_CHUNK_SIZE", "_decode_chunked"],
        )?,
    ])
}

/// Watched names for PNG predictor decoding.
pub fn png_group(predictors: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(
        predictors,
        &["logger_warning", "PdfReadError"],
    )?])
}

/// Watched names for TIFF predictor decoding.
pub fn tiff_group(predictors: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(predictors, &["Predictor"])?])
}

/// Watched names for `read_string_from_stream`.
pub fn string_group(generic_utils: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(
        generic_utils,
        &[
            "__ESCAPE_DICT__",
            "__BACKSLASH_CODE__",
            "logger_warning",
            "PdfStreamError",
            "STREAM_TRUNCATED_PREMATURELY",
        ],
    )?])
}

/// Watched names for `read_hex_string_from_stream`.
pub fn hex_string_group(generic_utils: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            generic_utils,
            &[
                "_HEX_DIGITS_AND_WHITESPACES",
                "_HEX_STRING_CHUNK_SIZE",
                "WHITESPACES_AS_BYTES",
                "binascii",
                "PdfStreamError",
                "STREAM_TRUNCATED_PREMATURELY",
            ],
        )?,
        Names::new(&dict_of(generic_utils, "binascii")?, &["unhexlify"])?,
    ])
}

/// Watched names for `skip_over_comment` and `skip_over_comments`.
pub fn comment_group(utils: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(
        utils,
        &[
            "WHITESPACES",
            "skip_over_comment",
            "read_non_whitespace",
            "PdfStreamError",
            "LimitReachedError",
        ],
    )?])
}

/// Watched names for `_text_extraction.crlf_space_check`.
pub fn crlf_group(text_extraction: &Bound<'_, PyAny>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            text_extraction,
            &["mult", "orient", "math", "OrientationNotFoundError"],
        )?,
        Names::new(&dict_of(text_extraction, "math")?, &["sqrt"])?,
    ])
}

/// Watched names for `_text_extraction.get_display_str`.
pub fn display_group(
    text_extraction: &Bound<'_, PyAny>,
    utils: &Bound<'_, PyAny>,
) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            text_extraction,
            &["RTL_CHARACTER_PATTERN", "is_char_neutral", "is_char_rtl"],
        )?,
        Names::new(
            utils,
            &[
                "NEUTRAL_CHARACTER_RANGES",
                "RTL_CHARACTER_RANGES",
                "is_char_neutral",
                "is_char_rtl",
            ],
        )?,
    ])
}

/// Bindings used by the cmap parser.
pub fn cmap_group(modules: &Modules<'_>) -> PyResult<Vec<Names>> {
    Ok(vec![Names::new(
        &modules.cmap,
        &[
            "MAPPING_DICTIONARY_SIZE_LIMIT",
            "MAX_CMAP_CODE_BYTES_LIMIT",
            "MAX_CMAP_STRING_BYTES_LIMIT",
            "_check_mapping_size",
            "_check_token_length",
            "__parse_bfrange__decode",
            "unhexlify",
            "partial",
            "_NON_SPACE_RUN",
        ],
    )?])
}

/// Bindings used by the header parser.
pub fn header_group(modules: &Modules<'_>) -> PyResult<Vec<Names>> {
    Ok(vec![
        Names::new(
            &modules.reader,
            &[
                "PdfReader",
                "IndirectObject",
                "skip_over_comment",
                "skip_over_whitespace",
                "read_until_whitespace",
                "read_non_whitespace",
            ],
        )?,
        Names::new(
            &dict_of(&modules.reader, "IndirectObject")?,
            &["_MAXIMUM_PART_LENGTH"],
        )?,
        Names::new(&modules.utils, &["WHITESPACES", "read_non_whitespace"])?,
    ])
}
