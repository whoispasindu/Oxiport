//! `InBodyPhase` start tags of void, form, ruby and foreign elements.

use std::borrow::Cow;

use crate::mode::Phase;
use crate::names::{Namespace, eq_ascii_lower};
use crate::parser::Parser;
use crate::stop::Found;
use crate::tag::{OwnedDetail, StartTag};
use crate::token::Content;
use crate::tree::{ScopeTarget, ScopeVariant};

use super::body_start::{close_open_p, in_body_chars, in_body_start};
use super::{body_end, dispatch_current_end};

fn start_tag_isindex<'a>(parser: &mut Parser<'a>, tag: &StartTag<'a>) -> Found<bool> {
    parser.parse_error("deprecated-tag", OwnedDetail::Name(String::from("isindex")))?;
    if parser.tree.form_pointer.is_some() {
        return Ok(false);
    }
    let mut form = StartTag::implied("form");
    if let Some(action) = tag.attr("action") {
        form.attributes
            .push((Cow::Borrowed("action"), Cow::Owned(String::from(action))));
    }
    let _ = in_body_start(parser, &mut form)?;
    let _ = in_body_start(parser, &mut StartTag::implied("hr"))?;
    let _ = in_body_start(parser, &mut StartTag::implied("label"))?;
    let prompt = tag
        .attr("prompt")
        .unwrap_or("This is a searchable index. Enter search keywords: ");
    let _ = in_body_chars(parser, prompt)?;
    let mut input_attrs = Vec::new();
    let mut has_name = false;
    for (k, v) in &tag.attributes {
        if matches!(k.as_ref(), "action" | "prompt") {
            continue;
        }
        if k.as_ref() == "name" {
            input_attrs.push((Cow::Borrowed("name"), Cow::Borrowed("isindex")));
            has_name = true;
        } else {
            input_attrs.push((k.clone(), v.clone()));
        }
    }
    if !has_name {
        input_attrs.push((Cow::Borrowed("name"), Cow::Borrowed("isindex")));
    }
    let mut input = StartTag {
        name: Cow::Borrowed("input"),
        attributes: input_attrs,
        self_closing: tag.self_closing,
        acked: false,
        namespace: None,
    };
    let _ = in_body_start(parser, &mut input)?;
    let _ = body_end::in_body_end(parser, "label")?;
    let _ = in_body_start(parser, &mut StartTag::implied("hr"))?;
    let _ = body_end::in_body_end(parser, "form")?;
    Ok(false)
}

fn start_tag_void_formatting<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<()> {
    parser.tree.reconstruct_active_formatting_elements()?;
    parser.insert_tag(tag)?;
    parser.tree.open_elements.pop();
    tag.acked = true;
    parser.frameset_ok = false;
    Ok(())
}

fn start_tag_foreign_root<'a>(
    parser: &mut Parser<'a>,
    tag: &mut StartTag<'a>,
    ns: Namespace,
) -> Found<bool> {
    parser.tree.reconstruct_active_formatting_elements()?;
    if ns == Namespace::MathMl {
        tag.adjust_mathml_attributes();
    } else {
        tag.adjust_svg_attributes();
    }
    tag.adjust_foreign_attributes();
    tag.namespace = Some(ns);
    parser.insert_tag(tag)?;
    if tag.self_closing {
        parser.tree.open_elements.pop();
        tag.acked = true;
    }
    Ok(false)
}

fn start_tag_select<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    parser.tree.reconstruct_active_formatting_elements()?;
    parser.insert_tag(tag)?;
    parser.frameset_ok = false;
    parser.phase = match parser.phase {
        Phase::InTable
        | Phase::InCaption
        | Phase::InColumnGroup
        | Phase::InTableBody
        | Phase::InRow
        | Phase::InCell => Phase::InSelectInTable,
        _ => Phase::InSelect,
    };
    Ok(false)
}

/// Start tags that need neither the formatting list nor a new insertion mode.
pub fn start_tag_media_and_misc<'a>(
    parser: &mut Parser<'a>,
    tag: &mut StartTag<'a>,
) -> Found<bool> {
    match tag.name.as_ref() {
        "area" | "br" | "embed" | "img" | "keygen" | "wbr" => {
            start_tag_void_formatting(parser, tag)?;
            Ok(false)
        }
        "param" | "source" | "track" => {
            parser.insert_tag(tag)?;
            parser.tree.open_elements.pop();
            tag.acked = true;
            Ok(false)
        }
        "input" => {
            let prev = parser.frameset_ok;
            let hidden = tag
                .attr("type")
                .is_some_and(|v| eq_ascii_lower(v, "hidden"));
            start_tag_void_formatting(parser, tag)?;
            if hidden {
                parser.frameset_ok = prev;
            }
            Ok(false)
        }
        "hr" => {
            close_open_p(parser)?;
            parser.insert_tag(tag)?;
            parser.tree.open_elements.pop();
            tag.acked = true;
            parser.frameset_ok = false;
            Ok(false)
        }
        "image" => start_tag_image(parser, tag),
        "isindex" => start_tag_isindex(parser, tag),
        "textarea" => {
            parser.insert_tag(tag)?;
            parser.tokenizer.set_content(Content::Rcdata);
            parser.drop_newline = true;
            parser.frameset_ok = false;
            Ok(false)
        }
        _ => start_tag_tail(parser, tag),
    }
}

fn start_tag_image<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    parser.parse_error(
        "unexpected-start-tag-treated-as",
        OwnedDetail::Pairs(vec![
            ("originalName", String::from("image")),
            ("newName", String::from("img")),
        ]),
    )?;
    let mut img = StartTag {
        name: Cow::Borrowed("img"),
        attributes: std::mem::take(&mut tag.attributes),
        self_closing: tag.self_closing,
        acked: false,
        namespace: None,
    };
    let _ = in_body_start(parser, &mut img)?;
    Ok(false)
}

fn start_tag_tail<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "iframe" => {
            parser.frameset_ok = false;
            parser.parse_rcdata_rawtext(tag, Content::Rawtext)?;
            Ok(false)
        }
        "noscript" if parser.scripting => {
            parser.parse_rcdata_rawtext(tag, Content::Rawtext)?;
            Ok(false)
        }
        "noembed" | "noframes" => {
            parser.parse_rcdata_rawtext(tag, Content::Rawtext)?;
            Ok(false)
        }
        "select" => start_tag_select(parser, tag),
        "rp" | "rt" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("ruby"), ScopeVariant::Default)?
            {
                parser.tree.generate_implied_end_tags(None)?;
                if parser.tree.node(parser.tree.current()?)?.name != "ruby" {
                    parser.parse_error_default()?;
                }
            }
            parser.insert_tag(tag)?;
            Ok(false)
        }
        "option" | "optgroup" => {
            if parser.tree.node(parser.tree.current()?)?.name == "option" {
                let _ = dispatch_current_end(parser, "option")?;
            }
            parser.tree.reconstruct_active_formatting_elements()?;
            parser.insert_tag(tag)?;
            Ok(false)
        }
        "math" => start_tag_foreign_root(parser, tag, Namespace::MathMl),
        "svg" => start_tag_foreign_root(parser, tag, Namespace::Svg),
        "caption" | "col" | "colgroup" | "frame" | "head" | "tbody" | "td" | "tfoot" | "th"
        | "thead" | "tr" => {
            parser.parse_error(
                "unexpected-start-tag-ignored",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            Ok(false)
        }
        _ => {
            parser.tree.reconstruct_active_formatting_elements()?;
            parser.insert_tag(tag)?;
            Ok(false)
        }
    }
}
