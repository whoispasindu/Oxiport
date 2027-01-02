//! `InHeadPhase`, `InHeadNoscriptPhase`, and `AfterHeadPhase`.

use crate::mode::Phase;
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::token::Content;

use super::body_start;

fn in_head_end_head(parser: &mut Parser<'_>) -> Found<()> {
    let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
    if parser.tree.node(node)?.name != "head" {
        return Err(Stop::NotMine);
    }
    parser.phase = Phase::AfterHead;
    Ok(())
}

/// `InHeadPhase.processEOF`.
pub fn in_head_eof(parser: &mut Parser<'_>) -> Found<bool> {
    in_head_end_head(parser)?;
    Ok(true)
}

/// `InHeadPhase.processCharacters`.
pub fn in_head_chars(parser: &mut Parser<'_>) -> Found<bool> {
    in_head_end_head(parser)?;
    Ok(true)
}

fn in_head_start_meta<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<()> {
    let charset = tag.attr("charset").map(String::from);
    let content = if charset.is_none()
        && tag
            .attr("http-equiv")
            .is_some_and(|v| v.to_lowercase() == "content-type")
    {
        tag.attr("content").map(String::from)
    } else {
        None
    };
    parser.insert_tag(tag)?;
    parser.tree.open_elements.pop();
    tag.acked = true;
    if parser.tentative_encoding && (charset.is_some() || content.is_some()) {
        parser.change_encoding(charset.as_deref(), content.as_deref())?;
    }
    Ok(())
}

/// `InHeadPhase.processStartTag`.
pub fn in_head_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => body_start::in_body_start(parser, tag),
        "title" => {
            parser.parse_rcdata_rawtext(tag, Content::Rcdata)?;
            Ok(false)
        }
        "noframes" | "style" => {
            parser.parse_rcdata_rawtext(tag, Content::Rawtext)?;
            Ok(false)
        }
        "noscript" => {
            if parser.scripting {
                parser.parse_rcdata_rawtext(tag, Content::Rawtext)?;
            } else {
                parser.insert_tag(tag)?;
                parser.phase = Phase::InHeadNoscript;
            }
            Ok(false)
        }
        "script" => {
            parser.insert_tag(tag)?;
            parser.tokenizer.set_content(Content::Script);
            parser.original_phase = Some(parser.phase);
            parser.phase = Phase::Text;
            Ok(false)
        }
        "base" | "basefont" | "bgsound" | "command" | "link" => {
            parser.insert_tag(tag)?;
            parser.tree.open_elements.pop();
            tag.acked = true;
            Ok(false)
        }
        "meta" => {
            in_head_start_meta(parser, tag)?;
            Ok(false)
        }
        "head" => {
            parser.parse_error("two-heads-are-not-better-than-one", OwnedDetail::None)?;
            Ok(false)
        }
        _ => {
            in_head_end_head(parser)?;
            Ok(true)
        }
    }
}

/// `InHeadPhase.processEndTag`.
pub fn in_head_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "head" => {
            in_head_end_head(parser)?;
            Ok(false)
        }
        "br" | "html" | "body" => {
            in_head_end_head(parser)?;
            Ok(true)
        }
        _ => {
            parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
            Ok(false)
        }
    }
}

fn in_head_noscript_end_noscript(parser: &mut Parser<'_>) -> Found<()> {
    let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
    if parser.tree.node(node)?.name != "noscript" {
        return Err(Stop::NotMine);
    }
    parser.phase = Phase::InHead;
    Ok(())
}

/// `InHeadNoscriptPhase.processEOF`.
pub fn in_head_noscript_eof(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("eof-in-head-noscript", OwnedDetail::None)?;
    in_head_noscript_end_noscript(parser)?;
    Ok(true)
}

/// `InHeadNoscriptPhase.processCharacters`.
pub fn in_head_noscript_chars(parser: &mut Parser<'_>) -> Found<bool> {
    parser.parse_error("char-in-head-noscript", OwnedDetail::None)?;
    in_head_noscript_end_noscript(parser)?;
    Ok(true)
}

/// `InHeadNoscriptPhase.processStartTag`.
pub fn in_head_noscript_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => body_start::in_body_start(parser, tag),
        "basefont" | "bgsound" | "link" | "meta" | "noframes" | "style" => {
            in_head_start(parser, tag)
        }
        "head" | "noscript" => {
            parser.parse_error(
                "unexpected-start-tag",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            Ok(false)
        }
        _ => {
            parser.parse_error(
                "unexpected-inhead-noscript-tag",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            in_head_noscript_end_noscript(parser)?;
            Ok(true)
        }
    }
}

/// `InHeadNoscriptPhase.processEndTag`.
pub fn in_head_noscript_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "noscript" => {
            in_head_noscript_end_noscript(parser)?;
            Ok(false)
        }
        "br" => {
            parser.parse_error(
                "unexpected-inhead-noscript-tag",
                OwnedDetail::Name(String::from(name)),
            )?;
            in_head_noscript_end_noscript(parser)?;
            Ok(true)
        }
        _ => {
            parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
            Ok(false)
        }
    }
}

fn after_head_anything_else(parser: &mut Parser<'_>) -> Found<()> {
    parser.tree.insert_element("body", None, Vec::new())?;
    parser.phase = Phase::InBody;
    parser.frameset_ok = true;
    Ok(())
}

/// `AfterHeadPhase.processEOF`.
pub fn after_head_eof(parser: &mut Parser<'_>) -> Found<bool> {
    after_head_anything_else(parser)?;
    Ok(true)
}

/// `AfterHeadPhase.processCharacters`.
pub fn after_head_chars(parser: &mut Parser<'_>) -> Found<bool> {
    after_head_anything_else(parser)?;
    Ok(true)
}

fn after_head_from_head<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    parser.parse_error(
        "unexpected-start-tag-out-of-my-head",
        OwnedDetail::Name(tag.name.clone().into_owned()),
    )?;
    let head = parser.tree.head_pointer.ok_or(Stop::NotMine)?;
    parser.tree.open_elements.push(head);
    let _ = in_head_start(parser, tag)?;
    let mut target = None;
    for &id in parser.tree.open_elements.iter().rev() {
        if parser.tree.node(id)?.name == "head" {
            target = Some(id);
            break;
        }
    }
    if let Some(id) = target
        && let Some(pos) = parser.tree.open_elements.iter().position(|&x| x == id)
    {
        parser.tree.open_elements.remove(pos);
    }
    Ok(false)
}

/// `AfterHeadPhase.processStartTag`.
pub fn after_head_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => body_start::in_body_start(parser, tag),
        "body" => {
            parser.frameset_ok = false;
            parser.insert_tag(tag)?;
            parser.phase = Phase::InBody;
            Ok(false)
        }
        "frameset" => {
            parser.insert_tag(tag)?;
            parser.phase = Phase::InFrameset;
            Ok(false)
        }
        "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style"
        | "title" => after_head_from_head(parser, tag),
        "head" => {
            parser.parse_error(
                "unexpected-start-tag",
                OwnedDetail::Name(String::from("head")),
            )?;
            Ok(false)
        }
        _ => {
            after_head_anything_else(parser)?;
            Ok(true)
        }
    }
}

/// `AfterHeadPhase.processEndTag`.
pub fn after_head_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    if matches!(name, "body" | "html" | "br") {
        after_head_anything_else(parser)?;
        Ok(true)
    } else {
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
        Ok(false)
    }
}
