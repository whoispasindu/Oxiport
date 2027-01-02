//! `AfterBodyPhase`, `InFramesetPhase`, `AfterFramesetPhase`, `AfterAfterBodyPhase`, and `AfterAfterFramesetPhase`.

use crate::mode::Phase;
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};

use super::{body_start, head};

/// `AfterBodyPhase.processCharacters`.
pub fn after_body_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("unexpected-char-after-body", OwnedDetail::None)?;
    parser.phase = Phase::InBody;
    Ok(true)
}

/// `AfterBodyPhase.processStartTag`.
pub fn after_body_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    if tag.name == "html" {
        return body_start::in_body_start(parser, tag);
    }
    parser.parse_error(
        "unexpected-start-tag-after-body",
        OwnedDetail::Name(tag.name.clone().into_owned()),
    )?;
    parser.phase = Phase::InBody;
    Ok(true)
}

/// `AfterBodyPhase.processEndTag`.
pub fn after_body_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    if name == "html" {
        if parser.inner_html_truthy() {
            parser.parse_error("unexpected-end-tag-after-body-innerhtml", OwnedDetail::None)?;
        } else {
            parser.phase = Phase::AfterAfterBody;
        }
        Ok(false)
    } else {
        parser.parse_error(
            "unexpected-end-tag-after-body",
            OwnedDetail::Name(String::from(name)),
        )?;
        parser.phase = Phase::InBody;
        Ok(true)
    }
}

/// `InFramesetPhase.processEOF`.
pub fn in_frameset_eof(parser: &mut Parser<'_>) -> Found<bool> {
    if parser.tree.node(parser.tree.current()?)?.name != "html" {
        parser.parse_error("eof-in-frameset", OwnedDetail::None)?;
    } else if !parser.inner_html_truthy() {
        return Err(Stop::NotMine);
    }
    Ok(false)
}

/// `InFramesetPhase.processCharacters`.
pub fn in_frameset_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("unexpected-char-in-frameset", OwnedDetail::None)?;
    Ok(false)
}

/// `InFramesetPhase.processStartTag`.
pub fn in_frameset_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "frameset" => {
            parser.insert_tag(tag)?;
            Ok(false)
        }
        "frame" => {
            parser.insert_tag(tag)?;
            parser.tree.open_elements.pop();
            Ok(false)
        }
        "noframes" => body_start::in_body_start(parser, tag),
        _ => {
            parser.parse_error(
                "unexpected-start-tag-in-frameset",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            Ok(false)
        }
    }
}

/// `InFramesetPhase.processEndTag`.
pub fn in_frameset_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    if name == "frameset" {
        if parser.tree.node(parser.tree.current()?)?.name == "html" {
            parser.parse_error(
                "unexpected-frameset-in-frameset-innerhtml",
                OwnedDetail::None,
            )?;
        } else {
            parser.tree.open_elements.pop();
        }
        if !parser.inner_html_truthy()
            && parser.tree.node(parser.tree.current()?)?.name != "frameset"
        {
            parser.phase = Phase::AfterFrameset;
        }
        Ok(false)
    } else {
        parser.parse_error(
            "unexpected-end-tag-in-frameset",
            OwnedDetail::Name(String::from(name)),
        )?;
        Ok(false)
    }
}

/// `AfterFramesetPhase.processCharacters`.
pub fn after_frameset_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("unexpected-char-after-frameset", OwnedDetail::None)?;
    Ok(false)
}

/// `AfterFramesetPhase.processStartTag`.
pub fn after_frameset_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "noframes" => head::in_head_start(parser, tag),
        _ => {
            parser.parse_error(
                "unexpected-start-tag-after-frameset",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            Ok(false)
        }
    }
}

/// `AfterFramesetPhase.processEndTag`.
pub fn after_frameset_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    if name == "html" {
        parser.phase = Phase::AfterAfterFrameset;
    } else {
        parser.parse_error(
            "unexpected-end-tag-after-frameset",
            OwnedDetail::Name(String::from(name)),
        )?;
    }
    Ok(false)
}

/// `AfterAfterBodyPhase.processCharacters`.
pub fn after_after_body_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("expected-eof-but-got-char", OwnedDetail::None)?;
    parser.phase = Phase::InBody;
    Ok(true)
}

/// `AfterAfterBodyPhase.processStartTag`.
pub fn after_after_body_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    if tag.name == "html" {
        return body_start::in_body_start(parser, tag);
    }
    parser.parse_error(
        "expected-eof-but-got-start-tag",
        OwnedDetail::Name(tag.name.clone().into_owned()),
    )?;
    parser.phase = Phase::InBody;
    Ok(true)
}

/// `AfterAfterBodyPhase.processEndTag`.
pub fn after_after_body_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    parser.parse_error(
        "expected-eof-but-got-end-tag",
        OwnedDetail::Name(String::from(name)),
    )?;
    parser.phase = Phase::InBody;
    Ok(true)
}

/// `AfterAfterFramesetPhase.processCharacters`.
pub fn after_after_frameset_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("expected-eof-but-got-char", OwnedDetail::None)?;
    Ok(false)
}

/// `AfterAfterFramesetPhase.processStartTag`.
pub fn after_after_frameset_start<'a>(
    parser: &mut Parser<'a>,
    tag: &mut StartTag<'a>,
) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => body_start::in_body_start(parser, tag),
        "noframes" => head::in_head_start(parser, tag),
        _ => {
            parser.parse_error(
                "expected-eof-but-got-start-tag",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            Ok(false)
        }
    }
}

/// `AfterAfterFramesetPhase.processEndTag`.
pub fn after_after_frameset_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    parser.parse_error(
        "expected-eof-but-got-end-tag",
        OwnedDetail::Name(String::from(name)),
    )?;
    Ok(false)
}
