//! `InBodyPhase` character handling, EOF, and start tags.

use crate::mode::Phase;
use crate::names::{has_non_space, is_heading, is_special};
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::token::Content;
use crate::tree::{ScopeTarget, ScopeVariant, attrs_equal};

use super::body_misc::start_tag_media_and_misc;
use super::{adoption, body_end, dispatch_current_end, head};

/// `InBodyPhase.processEOF`.
pub fn in_body_eof(parser: &mut Parser<'_>) -> Found<bool> {
    let mut missing = false;
    for &id in parser.tree.open_elements.iter().rev() {
        let name = parser.tree.node(id)?.name.as_str();
        if !matches!(
            name,
            "dd" | "dt"
                | "li"
                | "p"
                | "tbody"
                | "td"
                | "tfoot"
                | "th"
                | "thead"
                | "tr"
                | "body"
                | "html"
        ) {
            missing = true;
            break;
        }
    }
    if missing {
        parser.parse_error("expected-closing-tag-but-got-eof", OwnedDetail::None)?;
    }
    Ok(false)
}

/// `InBodyPhase.processSpaceCharacters`.
pub fn in_body_space(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    let mut slice = data;
    if parser.drop_newline {
        parser.drop_newline = false;
        let cur = parser.tree.current()?;
        let node = parser.tree.node(cur)?;
        if let Some(rest) = slice.strip_prefix('\n')
            && matches!(node.name.as_str(), "pre" | "listing" | "textarea")
            && !node.has_content()
        {
            slice = rest;
        }
        if slice.is_empty() {
            return Ok(false);
        }
    }
    parser.tree.reconstruct_active_formatting_elements()?;
    parser.tree.insert_text(slice, None)?;
    Ok(false)
}

/// `InBodyPhase.processCharacters`.
pub fn in_body_chars(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    if data == "\u{0000}" {
        return Ok(false);
    }
    parser.tree.reconstruct_active_formatting_elements()?;
    parser.tree.insert_text(data, None)?;
    if parser.frameset_ok && has_non_space(data) {
        parser.frameset_ok = false;
    }
    Ok(false)
}

fn add_formatting_element<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<()> {
    let attrs = tag.take_owned_attrs();
    let element = parser
        .tree
        .insert_element(&tag.name, tag.namespace, attrs)?;
    let el = parser.tree.node(element)?;
    let el_name = el.name.clone();
    let el_ns = el.namespace;
    let el_attrs = el.attributes.clone();
    let mut matches = Vec::new();
    for &entry in parser.tree.active_formatting.iter().rev() {
        let Some(id) = entry else {
            break;
        };
        let n = parser.tree.node(id)?;
        if n.name == el_name && n.namespace == el_ns && attrs_equal(&n.attributes, &el_attrs) {
            matches.push(id);
        }
    }
    if matches.len() > 3 {
        return Err(Stop::NotMine);
    }
    if matches.len() == 3
        && let Some(&oldest) = matches.last()
        && let Some(pos) = parser
            .tree
            .active_formatting
            .iter()
            .position(|&x| x == Some(oldest))
    {
        parser.tree.active_formatting.remove(pos);
    }
    parser.tree.append_active_formatting(Some(element))
}

fn start_tag_body(parser: &mut Parser<'_>, tag: &StartTag<'_>) -> Found<bool> {
    parser.parse_error(
        "unexpected-start-tag",
        OwnedDetail::Name(String::from("body")),
    )?;
    let second = parser.tree.open_elements.get(1).copied();
    let Some(body_id) = second.filter(|&id| parser.tree.node(id).is_ok_and(|n| n.name == "body"))
    else {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        return Ok(false);
    };
    parser.frameset_ok = false;
    let body = parser.tree.node_mut(body_id)?;
    for (attr, value) in &tag.attributes {
        body.set_attr_if_absent(attr.clone().into_owned(), value.clone().into_owned());
    }
    Ok(false)
}

fn start_tag_frameset<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    parser.parse_error(
        "unexpected-start-tag",
        OwnedDetail::Name(String::from("frameset")),
    )?;
    let second = parser.tree.open_elements.get(1).copied();
    let Some(body_id) = second.filter(|&id| parser.tree.node(id).is_ok_and(|n| n.name == "body"))
    else {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        return Ok(false);
    };
    if !parser.frameset_ok {
        return Ok(false);
    }
    if let Some(parent) = parser.tree.node(body_id)?.parent {
        parser.tree.remove_child(parent, body_id)?;
    }
    while parser.tree.node(parser.tree.current()?)?.name != "html" {
        parser.tree.open_elements.pop();
    }
    parser.insert_tag(tag)?;
    parser.phase = Phase::InFrameset;
    Ok(false)
}

/// Closes an open `p` element that is in button scope.
pub fn close_open_p(parser: &mut Parser<'_>) -> Found<()> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("p"), ScopeVariant::Button)?
    {
        body_end::end_tag_p(parser)?;
    }
    Ok(())
}

/// `InBodyPhase.startTagCloseP`.
pub fn start_tag_close_p<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    close_open_p(parser)?;
    parser.insert_tag(tag)?;
    Ok(false)
}

fn start_tag_list_item<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    parser.frameset_ok = false;
    let is_li = tag.name == "li";
    let mut close_name = None;
    for &id in parser.tree.open_elements.iter().rev() {
        let node = parser.tree.node(id)?;
        let hit = if is_li {
            node.name == "li"
        } else {
            matches!(node.name.as_str(), "dt" | "dd")
        };
        if hit {
            close_name = Some(node.name.clone());
            break;
        }
        if is_special(node.namespace, &node.name)
            && !matches!(node.name.as_str(), "address" | "div" | "p")
        {
            break;
        }
    }
    if let Some(name) = close_name {
        let _ = dispatch_current_end(parser, &name)?;
    }
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("p"), ScopeVariant::Button)?
    {
        let _ = dispatch_current_end(parser, "p")?;
    }
    parser.insert_tag(tag)?;
    Ok(false)
}

fn start_tag_a<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    if let Some(afe_a) = parser.tree.element_in_active_formatting_elements("a")? {
        parser.parse_error(
            "unexpected-start-tag-implies-end-tag",
            OwnedDetail::Pairs(vec![
                ("startName", String::from("a")),
                ("endName", String::from("a")),
            ]),
        )?;
        adoption::end_tag_formatting(parser, "a")?;
        if let Some(pos) = parser.tree.open_elements.iter().position(|&x| x == afe_a) {
            parser.tree.open_elements.remove(pos);
        }
        if let Some(pos) = parser
            .tree
            .active_formatting
            .iter()
            .position(|&x| x == Some(afe_a))
        {
            parser.tree.active_formatting.remove(pos);
        }
    }
    parser.tree.reconstruct_active_formatting_elements()?;
    add_formatting_element(parser, tag)?;
    Ok(false)
}

fn start_tag_special<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "a" => start_tag_a(parser, tag),
        "b" | "big" | "code" | "em" | "font" | "i" | "s" | "small" | "strike" | "strong" | "tt"
        | "u" => {
            parser.tree.reconstruct_active_formatting_elements()?;
            add_formatting_element(parser, tag)?;
            Ok(false)
        }
        "nobr" => {
            parser.tree.reconstruct_active_formatting_elements()?;
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("nobr"), ScopeVariant::Default)?
            {
                parser.parse_error(
                    "unexpected-start-tag-implies-end-tag",
                    OwnedDetail::Pairs(vec![
                        ("startName", String::from("nobr")),
                        ("endName", String::from("nobr")),
                    ]),
                )?;
                let _ = body_end::in_body_end(parser, "nobr")?;
                parser.tree.reconstruct_active_formatting_elements()?;
            }
            add_formatting_element(parser, tag)?;
            Ok(false)
        }
        "button" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("button"), ScopeVariant::Default)?
            {
                parser.parse_error(
                    "unexpected-start-tag-implies-end-tag",
                    OwnedDetail::Pairs(vec![
                        ("startName", String::from("button")),
                        ("endName", String::from("button")),
                    ]),
                )?;
                let _ = body_end::in_body_end(parser, "button")?;
                return Ok(true);
            }
            parser.tree.reconstruct_active_formatting_elements()?;
            parser.insert_tag(tag)?;
            parser.frameset_ok = false;
            Ok(false)
        }
        "applet" | "marquee" | "object" => {
            parser.tree.reconstruct_active_formatting_elements()?;
            parser.insert_tag(tag)?;
            parser.tree.append_active_formatting(None)?;
            parser.frameset_ok = false;
            Ok(false)
        }
        "xmp" => {
            close_open_p(parser)?;
            parser.tree.reconstruct_active_formatting_elements()?;
            parser.frameset_ok = false;
            parser.parse_rcdata_rawtext(tag, Content::Rawtext)?;
            Ok(false)
        }
        "table" => {
            if parser.compat_mode != crate::quirks::CompatMode::Quirks
                && parser
                    .tree
                    .element_in_scope(ScopeTarget::HtmlName("p"), ScopeVariant::Button)?
            {
                let _ = body_end::in_body_end(parser, "p")?;
            }
            parser.insert_tag(tag)?;
            parser.frameset_ok = false;
            parser.phase = Phase::InTable;
            Ok(false)
        }
        _ => start_tag_media_and_misc(parser, tag),
    }
}

/// `InBodyPhase.processStartTag`.
pub fn in_body_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "base" | "basefont" | "bgsound" | "command" | "link" | "meta" | "script" | "style"
        | "title" => head::in_head_start(parser, tag),
        "body" => start_tag_body(parser, tag),
        "frameset" => start_tag_frameset(parser, tag),
        "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dir" | "div"
        | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "header" | "hgroup" | "main"
        | "menu" | "nav" | "ol" | "p" | "section" | "summary" | "ul" => {
            start_tag_close_p(parser, tag)
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            close_open_p(parser)?;
            if is_heading(&parser.tree.node(parser.tree.current()?)?.name) {
                parser.parse_error(
                    "unexpected-start-tag",
                    OwnedDetail::Name(tag.name.clone().into_owned()),
                )?;
                parser.tree.open_elements.pop();
            }
            parser.insert_tag(tag)?;
            Ok(false)
        }
        "pre" | "listing" => {
            start_tag_close_p(parser, tag)?;
            parser.frameset_ok = false;
            parser.drop_newline = true;
            Ok(false)
        }
        "form" => {
            if parser.tree.form_pointer.is_some() {
                parser.parse_error(
                    "unexpected-start-tag",
                    OwnedDetail::Name(String::from("form")),
                )?;
            } else {
                start_tag_close_p(parser, tag)?;
                parser.tree.form_pointer = parser.tree.open_elements.last().copied();
            }
            Ok(false)
        }
        "li" | "dd" | "dt" => start_tag_list_item(parser, tag),
        "plaintext" => {
            start_tag_close_p(parser, tag)?;
            parser.tokenizer.set_content(Content::Plaintext);
            Ok(false)
        }
        _ => start_tag_special(parser, tag),
    }
}
