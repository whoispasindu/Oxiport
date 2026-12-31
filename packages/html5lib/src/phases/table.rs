//! `InTablePhase`, `InTableTextPhase`, `InCaptionPhase`, and `InColumnGroupPhase`.

use crate::mode::Phase;
use crate::names::{eq_ascii_lower, has_non_space};
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::tree::{ScopeTarget, ScopeVariant};

use super::{body_end, body_start, dispatch_current_end, head};

fn clear_stack_to_table_context(parser: &mut Parser<'_>) -> Found<()> {
    while !matches!(
        parser.tree.node(parser.tree.current()?)?.name.as_str(),
        "table" | "html"
    ) {
        parser.tree.open_elements.pop();
    }
    Ok(())
}

/// `InTablePhase.processEOF`.
pub fn in_table_eof(parser: &mut Parser<'_>) -> Found<bool> {
    if parser.tree.node(parser.tree.current()?)?.name != "html" {
        parser.parse_error("eof-in-table", OwnedDetail::None)?;
    } else if !parser.inner_html_truthy() {
        return Err(Stop::NotMine);
    }
    Ok(false)
}

/// `InTablePhase.processSpaceCharacters`.
pub fn in_table_space(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    parser.table_text_original_phase = Some(parser.phase);
    parser.phase = Phase::InTableText;
    in_table_text_space(parser, data)
}

/// `InTablePhase.processCharacters`.
pub fn in_table_chars(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    parser.table_text_original_phase = Some(parser.phase);
    parser.phase = Phase::InTableText;
    in_table_text_chars(parser, data)
}

/// `InTableTextPhase.flushCharacters`.
pub fn flush_table_text(parser: &mut Parser<'_>) -> Found<()> {
    let data = std::mem::take(&mut parser.table_text_buf);
    if has_non_space(&data) {
        parser.tree.insert_from_table = true;
        let result = body_start::in_body_chars(parser, &data);
        parser.tree.insert_from_table = false;
        let _ = result?;
    } else if !data.is_empty() {
        parser.tree.insert_text(&data, None)?;
    }
    Ok(())
}

/// `InTableTextPhase.processCharacters`.
pub fn in_table_text_chars(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    if data != "\u{0000}" {
        parser.table_text_buf.push_str(data);
    }
    Ok(false)
}

/// `InTableTextPhase.processSpaceCharacters`.
pub fn in_table_text_space(parser: &mut Parser<'_>, data: &str) -> Found<bool> {
    parser.table_text_buf.push_str(data);
    Ok(false)
}

/// `InTableTextPhase` comment, start-tag, or end-tag reprocess.
pub fn in_table_text_reprocess(parser: &mut Parser<'_>) -> Found<bool> {
    flush_table_text(parser)?;
    parser.phase = parser.table_text_original_phase.ok_or(Stop::NotMine)?;
    Ok(true)
}

/// `InTableTextPhase.processEOF`.
pub fn in_table_text_eof(parser: &mut Parser<'_>) -> Found<bool> {
    flush_table_text(parser)?;
    parser.phase = parser.table_text_original_phase.ok_or(Stop::NotMine)?;
    Ok(true)
}

fn in_table_start_other<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    parser.parse_error(
        "unexpected-start-tag-implies-table-voodoo",
        OwnedDetail::Name(tag.name.clone().into_owned()),
    )?;
    parser.tree.insert_from_table = true;
    let res = body_start::in_body_start(parser, tag);
    parser.tree.insert_from_table = false;
    let _ = res?;
    Ok(false)
}

fn in_table_start_tail<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "table" => {
            parser.parse_error(
                "unexpected-start-tag-implies-end-tag",
                OwnedDetail::Pairs(vec![
                    ("startName", String::from("table")),
                    ("endName", String::from("table")),
                ]),
            )?;
            let _ = dispatch_current_end(parser, "table")?;
            Ok(!parser.inner_html_truthy())
        }
        "style" | "script" => head::in_head_start(parser, tag),
        "input" => {
            if tag
                .attr("type")
                .is_some_and(|v| eq_ascii_lower(v, "hidden"))
            {
                parser.parse_error("unexpected-hidden-input-in-table", OwnedDetail::None)?;
                parser.insert_tag(tag)?;
                parser.tree.open_elements.pop();
                Ok(false)
            } else {
                in_table_start_other(parser, tag)
            }
        }
        "form" => {
            parser.parse_error("unexpected-form-in-table", OwnedDetail::None)?;
            if parser.tree.form_pointer.is_none() {
                let attrs = tag.take_owned_attrs();
                let id = parser
                    .tree
                    .insert_element(&tag.name, tag.namespace, attrs)?;
                parser.tree.form_pointer = Some(id);
                parser.tree.open_elements.pop();
            }
            Ok(false)
        }
        _ => in_table_start_other(parser, tag),
    }
}

/// `InTablePhase.processStartTag`.
pub fn in_table_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "caption" => {
            clear_stack_to_table_context(parser)?;
            parser.tree.append_active_formatting(None)?;
            parser.insert_tag(tag)?;
            parser.phase = Phase::InCaption;
            Ok(false)
        }
        "colgroup" => {
            clear_stack_to_table_context(parser)?;
            parser.insert_tag(tag)?;
            parser.phase = Phase::InColumnGroup;
            Ok(false)
        }
        "col" => {
            clear_stack_to_table_context(parser)?;
            parser.tree.insert_element("colgroup", None, Vec::new())?;
            parser.phase = Phase::InColumnGroup;
            Ok(true)
        }
        "tbody" | "tfoot" | "thead" => {
            clear_stack_to_table_context(parser)?;
            parser.insert_tag(tag)?;
            parser.phase = Phase::InTableBody;
            Ok(false)
        }
        "td" | "th" | "tr" => {
            clear_stack_to_table_context(parser)?;
            parser.tree.insert_element("tbody", None, Vec::new())?;
            parser.phase = Phase::InTableBody;
            Ok(true)
        }
        _ => in_table_start_tail(parser, tag),
    }
}

/// `InTablePhase.processEndTag`.
pub fn in_table_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "table" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("table"), ScopeVariant::Table)?
            {
                parser.tree.generate_implied_end_tags(None)?;
                let cur_name = parser.tree.node(parser.tree.current()?)?.name.clone();
                if cur_name != "table" {
                    parser.parse_error(
                        "end-tag-too-early-named",
                        OwnedDetail::Pairs(vec![
                            ("gotName", String::from("table")),
                            ("expectedName", cur_name),
                        ]),
                    )?;
                }
                while parser.tree.node(parser.tree.current()?)?.name != "table" {
                    parser.tree.open_elements.pop();
                }
                parser.tree.open_elements.pop();
                parser.reset_insertion_mode()?;
            } else {
                if !parser.inner_html_truthy() {
                    return Err(Stop::NotMine);
                }
                parser.parse_error_default()?;
            }
            Ok(false)
        }
        "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th"
        | "thead" | "tr" => {
            parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
            Ok(false)
        }
        _ => {
            parser.parse_error(
                "unexpected-end-tag-implies-table-voodoo",
                OwnedDetail::Name(String::from(name)),
            )?;
            parser.tree.insert_from_table = true;
            let res = body_end::in_body_end(parser, name);
            parser.tree.insert_from_table = false;
            let _ = res?;
            Ok(false)
        }
    }
}
