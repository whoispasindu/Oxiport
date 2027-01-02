//! `InitialPhase`, `BeforeHtmlPhase`, and `BeforeHeadPhase`.

use crate::mode::Phase;
use crate::parser::{Parser, insert_doctype};
use crate::quirks::{CompatMode, doctype_compat_mode};
use crate::stop::Found;
use crate::tag::{OwnedDetail, StartTag};
use crate::token::Doctype;

use super::body_start;

/// `InitialPhase.processDoctype`.
pub fn initial_doctype(parser: &mut Parser<'_>, doctype: &Doctype<'_>) -> Found<bool> {
    let name = doctype.name.as_ref();
    let pub_id = doctype.public_id.as_deref();
    let sys_id = doctype.system_id.as_deref();
    if name != "html" || pub_id.is_some() || sys_id.is_some_and(|s| s != "about:legacy-compat") {
        parser.parse_error("unknown-doctype", OwnedDetail::None)?;
    }
    insert_doctype(&mut parser.tree, doctype)?;
    let mode = doctype_compat_mode(name, pub_id, sys_id, doctype.correct);
    if mode != CompatMode::NoQuirks {
        parser.compat_mode = mode;
    }
    parser.phase = Phase::BeforeHtml;
    Ok(false)
}

fn initial_anything_else(parser: &mut Parser<'_>) {
    parser.compat_mode = CompatMode::Quirks;
    parser.phase = Phase::BeforeHtml;
}

/// `InitialPhase.processCharacters`.
pub fn initial_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("expected-doctype-but-got-chars", OwnedDetail::None)?;
    initial_anything_else(parser);
    Ok(true)
}

/// `InitialPhase.processStartTag`.
pub fn initial_start(parser: &mut Parser<'_>, tag: &StartTag<'_>) -> Found<bool> {
    parser.parse_error(
        "expected-doctype-but-got-start-tag",
        OwnedDetail::Name(tag.name.clone().into_owned()),
    )?;
    initial_anything_else(parser);
    Ok(true)
}

/// `InitialPhase.processEndTag`.
pub fn initial_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    parser.parse_error(
        "expected-doctype-but-got-end-tag",
        OwnedDetail::Name(String::from(name)),
    )?;
    initial_anything_else(parser);
    Ok(true)
}

/// `InitialPhase.processEOF`.
pub fn initial_eof(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("expected-doctype-but-got-eof", OwnedDetail::None)?;
    initial_anything_else(parser);
    Ok(true)
}

fn insert_html_element(parser: &mut Parser<'_>) {
    parser.tree.insert_root("html");
    parser.phase = Phase::BeforeHead;
}

/// `BeforeHtmlPhase.processEOF`.
pub fn before_html_eof(parser: &mut Parser<'_>) -> Found<bool> {
    insert_html_element(parser);
    Ok(true)
}

/// `BeforeHtmlPhase.processCharacters`.
pub fn before_html_chars(parser: &mut Parser<'_>) -> Found<bool> {
    insert_html_element(parser);
    Ok(true)
}

/// `BeforeHtmlPhase.processStartTag`.
pub fn before_html_start(parser: &mut Parser<'_>, tag: &StartTag<'_>) -> Found<bool> {
    if tag.name == "html" {
        parser.first_start_tag = true;
    }
    insert_html_element(parser);
    Ok(true)
}

/// `BeforeHtmlPhase.processEndTag`.
pub fn before_html_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    if matches!(name, "head" | "body" | "html" | "br") {
        insert_html_element(parser);
        Ok(true)
    } else {
        parser.parse_error(
            "unexpected-end-tag-before-html",
            OwnedDetail::Name(String::from(name)),
        )?;
        Ok(false)
    }
}

fn before_head_start_head<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<()> {
    let attrs = tag.take_owned_attrs();
    let id = parser
        .tree
        .insert_element(&tag.name, tag.namespace, attrs)?;
    parser.tree.head_pointer = Some(id);
    parser.phase = Phase::InHead;
    Ok(())
}

/// `BeforeHeadPhase.processEOF`.
pub fn before_head_eof(parser: &mut Parser<'_>) -> Found<bool> {
    let mut implied = StartTag::implied("head");
    before_head_start_head(parser, &mut implied)?;
    Ok(true)
}

/// `BeforeHeadPhase.processCharacters`.
pub fn before_head_chars(parser: &mut Parser<'_>) -> Found<bool> {
    let mut implied = StartTag::implied("head");
    before_head_start_head(parser, &mut implied)?;
    Ok(true)
}

/// `BeforeHeadPhase.processStartTag`.
pub fn before_head_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => body_start::in_body_start(parser, tag),
        "head" => {
            before_head_start_head(parser, tag)?;
            Ok(false)
        }
        _ => {
            let mut implied = StartTag::implied("head");
            before_head_start_head(parser, &mut implied)?;
            Ok(true)
        }
    }
}

/// `BeforeHeadPhase.processEndTag`.
pub fn before_head_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    if matches!(name, "head" | "body" | "html" | "br") {
        let mut implied = StartTag::implied("head");
        before_head_start_head(parser, &mut implied)?;
        Ok(true)
    } else {
        parser.parse_error(
            "end-tag-after-implied-root",
            OwnedDetail::Name(String::from(name)),
        )?;
        Ok(false)
    }
}
