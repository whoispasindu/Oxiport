//! `InForeignContentPhase`.

use std::borrow::Cow;

use crate::adjust::adjust_svg_tag_name;
use crate::mode::Phase;
use crate::names::{
    Namespace, ascii_lower, has_non_space, is_breakout_element, is_mathml_text_integration_point,
};
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};

use super::{dispatch_current_end, table};

/// `InForeignContentPhase.processCharacters`.
pub fn in_foreign_chars(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    if data == "\u{0000}" {
        parser.tree.insert_text("\u{FFFD}", None)?;
    } else {
        if parser.frameset_ok && has_non_space(data) {
            parser.frameset_ok = false;
        }
        parser.tree.insert_text(data, None)?;
    }
    Ok(false)
}

/// `InForeignContentPhase.processStartTag`.
pub fn in_foreign_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    let is_breakout = is_breakout_element(&tag.name)
        || (tag.name == "font"
            && tag
                .attributes
                .iter()
                .any(|(k, _)| matches!(k.as_ref(), "color" | "face" | "size")));
    if is_breakout {
        parser.parse_error(
            "unexpected-html-element-in-foreign-content",
            OwnedDetail::Name(tag.name.clone().into_owned()),
        )?;
        loop {
            let cur = parser.tree.current()?;
            let node = parser.tree.node(cur)?;
            if node.namespace == parser.tree.default_namespace
                || parser.is_html_integration_point(cur)?
                || is_mathml_text_integration_point(node.namespace, &node.name)
            {
                break;
            }
            parser.tree.open_elements.pop();
        }
        return Ok(true);
    }
    let current_ns = parser.tree.node(parser.tree.current()?)?.namespace;
    if current_ns == Namespace::MathMl {
        tag.adjust_mathml_attributes();
    } else if current_ns == Namespace::Svg {
        if let Some(mapped) = adjust_svg_tag_name(&tag.name) {
            tag.name = Cow::Borrowed(mapped);
        }
        tag.adjust_svg_attributes();
    }
    tag.adjust_foreign_attributes();
    tag.namespace = Some(current_ns);
    parser.insert_tag(tag)?;
    if tag.self_closing {
        parser.tree.open_elements.pop();
        tag.acked = true;
    }
    Ok(false)
}

/// `InForeignContentPhase.processEndTag`.
pub fn in_foreign_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    let mut index = parser
        .tree
        .open_elements
        .len()
        .checked_sub(1)
        .ok_or(Stop::NotMine)?;
    let mut node_id = *parser.tree.open_elements.get(index).ok_or(Stop::NotMine)?;
    if ascii_lower(&parser.tree.node(node_id)?.name) != name {
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
    }
    loop {
        if ascii_lower(&parser.tree.node(node_id)?.name) == name {
            if parser.phase == Phase::InTableText {
                table::flush_table_text(parser)?;
                parser.phase = parser.table_text_original_phase.ok_or(Stop::NotMine)?;
            }
            while parser.tree.open_elements.pop().ok_or(Stop::NotMine)? != node_id {
                if parser.tree.open_elements.is_empty() {
                    return Err(Stop::NotMine);
                }
            }
            return Ok(false);
        }
        index = index.checked_sub(1).ok_or(Stop::NotMine)?;
        node_id = *parser.tree.open_elements.get(index).ok_or(Stop::NotMine)?;
        if parser.tree.node(node_id)?.namespace != parser.tree.default_namespace {
            continue;
        }
        return dispatch_current_end(parser, name);
    }
}
