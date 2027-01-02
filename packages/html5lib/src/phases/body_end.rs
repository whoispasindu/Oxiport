//! `InBodyPhase` end tags and `TextPhase`.

use crate::mode::Phase;
use crate::names::{is_heading, is_special};
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::tree::{ScopeTarget, ScopeVariant};

use super::{adoption, body_start};

/// `InBodyPhase.endTagP`.
pub fn end_tag_p(parser: &mut Parser<'_>) -> Found<()> {
    if !parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("p"), ScopeVariant::Button)?
    {
        let mut implied = StartTag::implied("p");
        let _ = body_start::start_tag_close_p(parser, &mut implied)?;
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from("p")))?;
    }
    parser.tree.generate_implied_end_tags(Some("p"))?;
    if parser.tree.node(parser.tree.current()?)?.name != "p" {
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from("p")))?;
    }
    loop {
        let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
        if parser.tree.node(node)?.name == "p" {
            break;
        }
    }
    Ok(())
}

fn end_tag_body(parser: &mut Parser<'_>) -> Found<()> {
    if !parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("body"), ScopeVariant::Default)?
    {
        parser.parse_error_default()?;
        return Ok(());
    }
    if parser.tree.node(parser.tree.current()?)?.name != "body" {
        let mut unexpected = None;
        for &id in parser.tree.open_elements.get(2..).unwrap_or(&[]) {
            let name = parser.tree.node(id)?.name.as_str();
            if !matches!(
                name,
                "dd" | "dt"
                    | "li"
                    | "optgroup"
                    | "option"
                    | "p"
                    | "rp"
                    | "rt"
                    | "tbody"
                    | "td"
                    | "tfoot"
                    | "th"
                    | "thead"
                    | "tr"
                    | "body"
                    | "html"
            ) {
                unexpected = Some(String::from(name));
                break;
            }
        }
        if let Some(expected) = unexpected {
            parser.parse_error(
                "expected-one-end-tag-but-got-another",
                OwnedDetail::Pairs(vec![
                    ("gotName", String::from("body")),
                    ("expectedName", expected),
                ]),
            )?;
        }
    }
    parser.phase = Phase::AfterBody;
    Ok(())
}

fn end_tag_block(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    if name == "pre" {
        parser.drop_newline = false;
    }
    let in_scope = parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Default)?;
    if in_scope {
        parser.tree.generate_implied_end_tags(None)?;
    }
    if parser.tree.node(parser.tree.current()?)?.name != name {
        parser.parse_error("end-tag-too-early", OwnedDetail::Name(String::from(name)))?;
    }
    if in_scope {
        loop {
            let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
            if parser.tree.node(node)?.name == name {
                break;
            }
        }
    }
    Ok(())
}

fn end_tag_form(parser: &mut Parser<'_>) -> Found<()> {
    let node = parser.tree.form_pointer.take();
    let in_scope = match node {
        Some(id) => parser
            .tree
            .element_in_scope(ScopeTarget::Node(id), ScopeVariant::Default)?,
        None => false,
    };
    let Some(form_id) = node.filter(|_| in_scope) else {
        parser.parse_error(
            "unexpected-end-tag",
            OwnedDetail::Name(String::from("form")),
        )?;
        return Ok(());
    };
    parser.tree.generate_implied_end_tags(None)?;
    if parser.tree.current()? != form_id {
        parser.parse_error(
            "end-tag-too-early-ignored",
            OwnedDetail::Name(String::from("form")),
        )?;
    }
    let pos = parser
        .tree
        .open_elements
        .iter()
        .position(|&x| x == form_id)
        .ok_or(Stop::NotMine)?;
    parser.tree.open_elements.remove(pos);
    Ok(())
}

fn end_tag_list_item(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    let variant = if name == "li" {
        ScopeVariant::List
    } else {
        ScopeVariant::Default
    };
    if !parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName(name), variant)?
    {
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
        return Ok(());
    }
    parser.tree.generate_implied_end_tags(Some(name))?;
    if parser.tree.node(parser.tree.current()?)?.name != name {
        parser.parse_error("end-tag-too-early", OwnedDetail::Name(String::from(name)))?;
    }
    loop {
        let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
        if parser.tree.node(node)?.name == name {
            break;
        }
    }
    Ok(())
}

fn any_heading_in_scope(parser: &Parser<'_>) -> Found<bool> {
    for h in ["h1", "h2", "h3", "h4", "h5", "h6"] {
        if parser
            .tree
            .element_in_scope(ScopeTarget::HtmlName(h), ScopeVariant::Default)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn end_tag_heading(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    if any_heading_in_scope(parser)? {
        parser.tree.generate_implied_end_tags(None)?;
    }
    if parser.tree.node(parser.tree.current()?)?.name != name {
        parser.parse_error("end-tag-too-early", OwnedDetail::Name(String::from(name)))?;
    }
    if any_heading_in_scope(parser)? {
        loop {
            let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
            if is_heading(&parser.tree.node(node)?.name) {
                break;
            }
        }
    }
    Ok(())
}

/// `InBodyPhase.endTagOther`.
pub fn end_tag_other(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    let mut found = None;
    let mut hit_special = false;
    for &id in parser.tree.open_elements.iter().rev() {
        let node = parser.tree.node(id)?;
        if node.name == name {
            found = Some(id);
            break;
        }
        if is_special(node.namespace, &node.name) {
            hit_special = true;
            break;
        }
    }
    if hit_special {
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
        return Ok(());
    }
    if let Some(target) = found {
        parser.tree.generate_implied_end_tags(Some(name))?;
        if parser.tree.node(parser.tree.current()?)?.name != name {
            parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
        }
        while parser.tree.open_elements.pop().ok_or(Stop::NotMine)? != target {}
    }
    Ok(())
}

fn end_tag_applet(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Default)?
    {
        parser.tree.generate_implied_end_tags(None)?;
    }
    if parser.tree.node(parser.tree.current()?)?.name != name {
        parser.parse_error("end-tag-too-early", OwnedDetail::Name(String::from(name)))?;
    }
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Default)?
    {
        loop {
            let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
            if parser.tree.node(node)?.name == name {
                break;
            }
        }
        parser.tree.clear_active_formatting_elements()?;
    }
    Ok(())
}

/// `InBodyPhase.processEndTag`.
pub fn in_body_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "body" => {
            end_tag_body(parser)?;
            Ok(false)
        }
        "html" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("body"), ScopeVariant::Default)?
            {
                end_tag_body(parser)?;
                return Ok(true);
            }
            Ok(false)
        }
        "address" | "article" | "aside" | "blockquote" | "button" | "center" | "details"
        | "dialog" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer"
        | "header" | "hgroup" | "listing" | "main" | "menu" | "nav" | "ol" | "pre" | "section"
        | "summary" | "ul" => {
            end_tag_block(parser, name)?;
            Ok(false)
        }
        "form" => {
            end_tag_form(parser)?;
            Ok(false)
        }
        "p" => {
            end_tag_p(parser)?;
            Ok(false)
        }
        "dd" | "dt" | "li" => {
            end_tag_list_item(parser, name)?;
            Ok(false)
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            end_tag_heading(parser, name)?;
            Ok(false)
        }
        "a" | "b" | "big" | "code" | "em" | "font" | "i" | "nobr" | "s" | "small" | "strike"
        | "strong" | "tt" | "u" => {
            adoption::end_tag_formatting(parser, name)?;
            Ok(false)
        }
        "applet" | "marquee" | "object" => {
            end_tag_applet(parser, name)?;
            Ok(false)
        }
        "br" => {
            parser.parse_error(
                "unexpected-end-tag-treated-as",
                OwnedDetail::Pairs(vec![
                    ("originalName", String::from("br")),
                    ("newName", String::from("br element")),
                ]),
            )?;
            parser.tree.reconstruct_active_formatting_elements()?;
            parser.tree.insert_element("br", None, Vec::new())?;
            parser.tree.open_elements.pop();
            Ok(false)
        }
        _ => {
            end_tag_other(parser, name)?;
            Ok(false)
        }
    }
}

/// `TextPhase.processEOF`.
pub fn text_eof(parser: &mut Parser<'_>) -> Found<bool> {
    let name = parser.tree.node(parser.tree.current()?)?.name.clone();
    parser.parse_error(
        "expected-named-closing-tag-but-got-eof",
        OwnedDetail::Name(name),
    )?;
    parser.tree.open_elements.pop();
    parser.phase = parser.original_phase.ok_or(Stop::NotMine)?;
    Ok(true)
}

/// `TextPhase.startTagOther` (unreachable assertion in original).
pub fn text_start() -> Found<bool> {
    Err(Stop::NotMine)
}

/// `TextPhase.processEndTag`.
pub fn text_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
    if name == "script" && parser.tree.node(node)?.name != "script" {
        return Err(Stop::NotMine);
    }
    parser.phase = parser.original_phase.ok_or(Stop::NotMine)?;
    Ok(false)
}
