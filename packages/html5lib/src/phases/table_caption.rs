//! `InCaptionPhase` and `InColumnGroupPhase`.

use crate::mode::Phase;
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::tree::{ScopeTarget, ScopeVariant};

use super::{body_end, body_start, dispatch_current_end};

fn ignore_end_tag_caption(parser: &Parser<'_>) -> Found<bool> {
    Ok(!parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("caption"), ScopeVariant::Table)?)
}

/// `InCaptionPhase.processStartTag`.
pub fn in_caption_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
            parser.parse_error_default()?;
            let ignore = ignore_end_tag_caption(parser)?;
            let _ = dispatch_current_end(parser, "caption")?;
            Ok(!ignore)
        }
        _ => body_start::in_body_start(parser, tag),
    }
}

/// `InCaptionPhase.processEndTag`.
pub fn in_caption_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "caption" => {
            if !ignore_end_tag_caption(parser)? {
                parser.tree.generate_implied_end_tags(None)?;
                let cur_name = parser.tree.node(parser.tree.current()?)?.name.clone();
                if cur_name != "caption" {
                    parser.parse_error(
                        "expected-one-end-tag-but-got-another",
                        OwnedDetail::Pairs(vec![
                            ("gotName", String::from("caption")),
                            ("expectedName", cur_name),
                        ]),
                    )?;
                }
                while parser.tree.node(parser.tree.current()?)?.name != "caption" {
                    parser.tree.open_elements.pop();
                }
                parser.tree.open_elements.pop();
                parser.tree.clear_active_formatting_elements()?;
                parser.phase = Phase::InTable;
            } else {
                if !parser.inner_html_truthy() {
                    return Err(Stop::NotMine);
                }
                parser.parse_error_default()?;
            }
            Ok(false)
        }
        "table" => {
            parser.parse_error_default()?;
            let ignore = ignore_end_tag_caption(parser)?;
            let _ = dispatch_current_end(parser, "caption")?;
            Ok(!ignore)
        }
        "body" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
            parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
            Ok(false)
        }
        _ => body_end::in_body_end(parser, name),
    }
}

fn close_colgroup(parser: &mut Parser<'_>) -> Found<bool> {
    if parser.tree.node(parser.tree.current()?)?.name == "html" {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        parser.parse_error_default()?;
        Ok(false)
    } else {
        parser.tree.open_elements.pop();
        parser.phase = Phase::InTable;
        Ok(true)
    }
}

/// `InColumnGroupPhase.processEOF`.
pub fn in_colgroup_eof(parser: &mut Parser<'_>) -> Found<bool> {
    if parser.tree.node(parser.tree.current()?)?.name == "html" {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        Ok(false)
    } else {
        close_colgroup(parser)
    }
}

/// `InColumnGroupPhase.processCharacters`.
pub fn in_colgroup_chars(parser: &mut Parser<'_>) -> Found<bool> {
    close_colgroup(parser)
}

/// `InColumnGroupPhase.processStartTag`.
pub fn in_colgroup_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "col" => {
            parser.insert_tag(tag)?;
            parser.tree.open_elements.pop();
            tag.acked = true;
            Ok(false)
        }
        _ => close_colgroup(parser),
    }
}

/// `InColumnGroupPhase.processEndTag`.
pub fn in_colgroup_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "colgroup" => {
            let _ = close_colgroup(parser)?;
            Ok(false)
        }
        "col" => {
            parser.parse_error("no-end-tag", OwnedDetail::Name(String::from("col")))?;
            Ok(false)
        }
        _ => close_colgroup(parser),
    }
}
