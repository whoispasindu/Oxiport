//! `InSelectPhase` and `InSelectInTablePhase`.

use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::tree::{ScopeTarget, ScopeVariant};

use super::head;

/// `InSelectPhase.processEOF`.
pub fn in_select_eof(parser: &mut Parser<'_>) -> Found<bool> {
    if parser.tree.node(parser.tree.current()?)?.name != "html" {
        parser.parse_error("eof-in-select", OwnedDetail::None)?;
    } else if !parser.inner_html_truthy() {
        return Err(Stop::NotMine);
    }
    Ok(false)
}

/// `InSelectPhase.processCharacters`.
pub fn in_select_chars(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    if data == "\u{0000}" {
        return Ok(false);
    }
    parser.tree.insert_text(data, None)?;
    Ok(false)
}

fn end_tag_select(parser: &mut Parser<'_>) -> Found<()> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("select"), ScopeVariant::Select)?
    {
        loop {
            let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
            if parser.tree.node(node)?.name == "select" {
                break;
            }
        }
        parser.reset_insertion_mode()?;
    } else {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        parser.parse_error_default()?;
    }
    Ok(())
}

/// `InSelectPhase.processStartTag`.
pub fn in_select_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "option" => {
            if parser.tree.node(parser.tree.current()?)?.name == "option" {
                parser.tree.open_elements.pop();
            }
            parser.insert_tag(tag)?;
            Ok(false)
        }
        "optgroup" => {
            if parser.tree.node(parser.tree.current()?)?.name == "option" {
                parser.tree.open_elements.pop();
            }
            if parser.tree.node(parser.tree.current()?)?.name == "optgroup" {
                parser.tree.open_elements.pop();
            }
            parser.insert_tag(tag)?;
            Ok(false)
        }
        "select" => {
            parser.parse_error("unexpected-select-in-select", OwnedDetail::None)?;
            end_tag_select(parser)?;
            Ok(false)
        }
        "input" | "keygen" | "textarea" => {
            parser.parse_error("unexpected-input-in-select", OwnedDetail::None)?;
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("select"), ScopeVariant::Select)?
            {
                end_tag_select(parser)?;
                Ok(true)
            } else {
                if !parser.inner_html_truthy() {
                    return Err(Stop::NotMine);
                }
                Ok(false)
            }
        }
        "script" => head::in_head_start(parser, tag),
        _ => {
            parser.parse_error(
                "unexpected-start-tag-in-select",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            Ok(false)
        }
    }
}

/// `InSelectPhase.processEndTag`.
pub fn in_select_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "option" => {
            if parser.tree.node(parser.tree.current()?)?.name == "option" {
                parser.tree.open_elements.pop();
            } else {
                parser.parse_error(
                    "unexpected-end-tag-in-select",
                    OwnedDetail::Name(String::from("option")),
                )?;
            }
            Ok(false)
        }
        "optgroup" => {
            if parser.tree.node(parser.tree.current()?)?.name == "option" {
                let len = parser.tree.open_elements.len();
                let prev = len
                    .checked_sub(2)
                    .and_then(|i| parser.tree.open_elements.get(i))
                    .copied()
                    .ok_or(Stop::NotMine)?;
                if parser.tree.node(prev)?.name == "optgroup" {
                    parser.tree.open_elements.pop();
                }
            }
            if parser.tree.node(parser.tree.current()?)?.name == "optgroup" {
                parser.tree.open_elements.pop();
            } else {
                parser.parse_error(
                    "unexpected-end-tag-in-select",
                    OwnedDetail::Name(String::from("optgroup")),
                )?;
            }
            Ok(false)
        }
        "select" => {
            end_tag_select(parser)?;
            Ok(false)
        }
        _ => {
            parser.parse_error(
                "unexpected-end-tag-in-select",
                OwnedDetail::Name(String::from(name)),
            )?;
            Ok(false)
        }
    }
}

/// `InSelectInTablePhase.processStartTag`.
pub fn in_select_in_table_start<'a>(
    parser: &mut Parser<'a>,
    tag: &mut StartTag<'a>,
) -> Found<bool> {
    match tag.name.as_ref() {
        "caption" | "table" | "tbody" | "tfoot" | "thead" | "tr" | "td" | "th" => {
            parser.parse_error(
                "unexpected-table-element-start-tag-in-select-in-table",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            let _ = in_select_end(parser, "select")?;
            Ok(true)
        }
        _ => in_select_start(parser, tag),
    }
}

/// `InSelectInTablePhase.processEndTag`.
pub fn in_select_in_table_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "caption" | "table" | "tbody" | "tfoot" | "thead" | "tr" | "td" | "th" => {
            parser.parse_error(
                "unexpected-table-element-end-tag-in-select-in-table",
                OwnedDetail::Name(String::from(name)),
            )?;
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Table)?
            {
                let _ = in_select_end(parser, "select")?;
                return Ok(true);
            }
            Ok(false)
        }
        _ => in_select_end(parser, name),
    }
}
