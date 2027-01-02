//! The names whose replacement makes the port step aside.

use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyString};

use crate::guard::Guard;
use crate::saved::Modules;

/// The names in the dictionary of a class, without the ones Python adds.
pub fn non_dunder_keys(py: Python<'_>, owner: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    let mut names = Vec::new();
    let dict = owner.getattr(pyo3::intern!(py, "__dict__"))?;
    for key in PyIterator::from_object(&dict)? {
        let key = key?;
        if let Ok(s) = key.cast_exact::<PyString>()
            && let Ok(name) = s.to_cow()
            && !name.starts_with("__")
        {
            names.push(name.into_owned());
        }
    }
    Ok(names)
}

/// Makes the guard over everything the parser repeats.
pub fn build_guard<'py>(
    same: &Bound<'py, PyAny>,
    mods: &Modules<'py>,
    base_phase: &Bound<'py, PyAny>,
    base_phase_keys: &[String],
    phase_owners: &[(Bound<'py, PyAny>, Vec<String>)],
) -> PyResult<Guard> {
    let base_refs: Vec<&str> = base_phase_keys.iter().map(String::as_str).collect();
    let phase_refs: Vec<Vec<&str>> = phase_owners
        .iter()
        .map(|(_, keys)| keys.iter().map(String::as_str).collect())
        .collect();
    let mut owners: Vec<(Bound<'py, PyAny>, &[&str])> = vec![
        (mods.et_module.clone(), &["Element", "Comment"]),
        (mods.parser_mod.clone(), PARSER_MOD_WATCH),
        (mods.html_parser.clone(), HTML_PARSER_WATCH),
        (mods.tok_mod.clone(), TOKENIZER_MOD_WATCH),
        (mods.tokenizer_class.clone(), TOKENIZER_CLASS_WATCH),
        (mods.stream_mod.clone(), STREAM_MOD_WATCH),
        (mods.unicode_stream.clone(), UNICODE_STREAM_WATCH),
        (mods.binary_stream.clone(), &["changeEncoding", "reset"]),
        (mods.base_mod.clone(), BASE_MOD_WATCH),
        (mods.base_builder.clone(), BASE_BUILDER_WATCH),
        (mods.afe_class.clone(), &["append", "nodesEqual"]),
        (mods.const_mod.clone(), CONSTANTS_WATCH),
        (base_phase.clone(), &base_refs),
    ];
    for ((owner, _), refs) in phase_owners.iter().zip(&phase_refs) {
        owners.push((owner.clone(), refs));
    }
    Guard::new(same, &owners)
}

const PARSER_MOD_WATCH: &[&str] = &[
    "HTMLParser",
    "getPhases",
    "adjust_attributes",
    "impliedTagToken",
    "ParseError",
    "spaceCharacters",
    "asciiUpper2Lower",
    "specialElements",
    "headingElements",
    "cdataElements",
    "rcdataElements",
    "tokenTypes",
    "tagTokenTypes",
    "namespaces",
    "htmlIntegrationPointElements",
    "mathmlTextIntegrationPointElements",
    "adjustForeignAttributesMap",
    "adjustMathMLAttributes",
    "adjustSVGAttributes",
    "E",
    "_ReparseException",
    "_inputstream",
    "_tokenizer",
];

const HTML_PARSER_WATCH: &[&str] = &[
    "mainLoop",
    "parseError",
    "isHTMLIntegrationPoint",
    "isMathMLTextIntegrationPoint",
    "adjustMathMLAttributes",
    "adjustSVGAttributes",
    "adjustForeignAttributes",
    "resetInsertionMode",
    "parseRCDataRawtext",
];

const TOKENIZER_MOD_WATCH: &[&str] = &[
    "HTMLTokenizer",
    "entitiesTrie",
    "spaceCharacters",
    "entities",
    "asciiLetters",
    "asciiUpper2Lower",
    "digits",
    "hexDigits",
    "EOF",
    "tokenTypes",
    "tagTokenTypes",
    "replacementCharacters",
    "attributeMap",
];

const TOKENIZER_CLASS_WATCH: &[&str] = &[
    "__iter__",
    "dataState",
    "rcdataState",
    "rawtextState",
    "scriptDataState",
    "plaintextState",
    "emitCurrentToken",
    "consumeEntity",
    "consumeNumberEntity",
];

const STREAM_MOD_WATCH: &[&str] = &[
    "HTMLUnicodeInputStream",
    "HTMLBinaryInputStream",
    "EncodingBytes",
    "ContentAttrParser",
    "lookupEncoding",
    "invalid_unicode_re",
    "non_bmp_invalid_codepoints",
    "spaceCharacters",
    "EOF",
];

const UNICODE_STREAM_WATCH: &[&str] = &[
    "_defaultChunkSize",
    "char",
    "readChunk",
    "charsUntil",
    "unget",
    "position",
    "_position",
    "characterErrorsUCS4",
    "characterErrorsUCS2",
];

const BASE_MOD_WATCH: &[&str] = &[
    "TreeBuilder",
    "Node",
    "ActiveFormattingElements",
    "Marker",
    "listElementsMap",
    "scopingElements",
    "tableInsertModeElements",
    "namespaces",
];

const BASE_BUILDER_WATCH: &[&str] = &[
    "elementInScope",
    "reconstructActiveFormattingElements",
    "clearActiveFormattingElements",
    "elementInActiveFormattingElements",
    "insertRoot",
    "insertDoctype",
    "insertComment",
    "createElement",
    "insertElementNormal",
    "insertElementTable",
    "insertText",
    "getTableMisnestedNodePosition",
    "generateImpliedEndTags",
    "insertFromTable",
];

const CONSTANTS_WATCH: &[&str] = &[
    "entities",
    "replacementCharacters",
    "namespaces",
    "scopingElements",
    "formattingElements",
    "specialElements",
    "htmlIntegrationPointElements",
    "mathmlTextIntegrationPointElements",
    "adjustSVGAttributes",
    "adjustMathMLAttributes",
    "adjustForeignAttributes",
    "spaceCharacters",
    "tableInsertModeElements",
    "headingElements",
    "voidElements",
    "cdataElements",
    "rcdataElements",
    "asciiUpper2Lower",
    "tokenTypes",
    "E",
];
