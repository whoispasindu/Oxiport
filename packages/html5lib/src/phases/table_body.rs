//! `InTableBodyPhase`, `InRowPhase`, and `InCellPhase`.

use crate::mode::Phase;
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::{OwnedDetail, StartTag};
use crate::tree::{ScopeTarget, ScopeVariant};

use super::{body_end, body_start, table};

fn clear_stack_to_table_body_context(parser: &mut Parser<'_>) -> Found<()> {
    while !matches!(
        parser.tree.node(parser.tree.current()?)?.name.as_str(),
        "tbody" | "tfoot" | "thead" | "html"
    ) {
        parser.tree.open_elements.pop();
    }
    if parser.tree.node(parser.tree.current()?)?.name == "html" && !parser.inner_html_truthy() {
        return Err(Stop::NotMine);
    }
    Ok(())
}

fn any_row_group_in_table_scope(parser: &Parser<'_>) -> Found<bool> {
    Ok(parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("tbody"), ScopeVariant::Table)?
        || parser
            .tree
            .element_in_scope(ScopeTarget::HtmlName("thead"), ScopeVariant::Table)?
        || parser
            .tree
            .element_in_scope(ScopeTarget::HtmlName("tfoot"), ScopeVariant::Table)?)
}

fn end_tag_table_row_group(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Table)?
    {
        clear_stack_to_table_body_context(parser)?;
        parser.tree.open_elements.pop();
        parser.phase = Phase::InTable;
    } else {
        parser.parse_error(
            "unexpected-end-tag-in-table-body",
            OwnedDetail::Name(String::from(name)),
        )?;
    }
    Ok(())
}

fn exit_table_body(parser: &mut Parser<'_>) -> Found<bool> {
    if any_row_group_in_table_scope(parser)? {
        clear_stack_to_table_body_context(parser)?;
        let cur_name = parser.tree.node(parser.tree.current()?)?.name.clone();
        end_tag_table_row_group(parser, &cur_name)?;
        Ok(true)
    } else {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        parser.parse_error_default()?;
        Ok(false)
    }
}

/// `InTableBodyPhase.processStartTag`.
pub fn in_table_body_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "tr" => {
            clear_stack_to_table_body_context(parser)?;
            parser.insert_tag(tag)?;
            parser.phase = Phase::InRow;
            Ok(false)
        }
        "td" | "th" => {
            parser.parse_error(
                "unexpected-cell-in-table-body",
                OwnedDetail::Name(tag.name.clone().into_owned()),
            )?;
            clear_stack_to_table_body_context(parser)?;
            parser.tree.insert_element("tr", None, Vec::new())?;
            parser.phase = Phase::InRow;
            Ok(true)
        }
        "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => exit_table_body(parser),
        _ => table::in_table_start(parser, tag),
    }
}

/// `InTableBodyPhase.processEndTag`.
pub fn in_table_body_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "tbody" | "tfoot" | "thead" => {
            end_tag_table_row_group(parser, name)?;
            Ok(false)
        }
        "table" => exit_table_body(parser),
        "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" | "tr" => {
            parser.parse_error(
                "unexpected-end-tag-in-table-body",
                OwnedDetail::Name(String::from(name)),
            )?;
            Ok(false)
        }
        _ => table::in_table_end(parser, name),
    }
}

fn clear_stack_to_table_row_context(parser: &mut Parser<'_>) -> Found<()> {
    loop {
        let name = parser.tree.node(parser.tree.current()?)?.name.clone();
        if matches!(name.as_str(), "tr" | "html") {
            break;
        }
        parser.parse_error(
            "unexpected-implied-end-tag-in-table-row",
            OwnedDetail::Name(name),
        )?;
        parser.tree.open_elements.pop();
    }
    Ok(())
}

fn end_tag_tr(parser: &mut Parser<'_>) -> Found<bool> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("tr"), ScopeVariant::Table)?
    {
        clear_stack_to_table_row_context(parser)?;
        parser.tree.open_elements.pop();
        parser.phase = Phase::InTableBody;
        Ok(true)
    } else {
        if !parser.inner_html_truthy() {
            return Err(Stop::NotMine);
        }
        parser.parse_error_default()?;
        Ok(false)
    }
}

/// `InRowPhase.processStartTag`.
pub fn in_row_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "td" | "th" => {
            clear_stack_to_table_row_context(parser)?;
            parser.insert_tag(tag)?;
            parser.phase = Phase::InCell;
            parser.tree.append_active_formatting(None)?;
            Ok(false)
        }
        "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => end_tag_tr(parser),
        _ => table::in_table_start(parser, tag),
    }
}

/// `InRowPhase.processEndTag`.
pub fn in_row_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "tr" => {
            let _ = end_tag_tr(parser)?;
            Ok(false)
        }
        "table" => end_tag_tr(parser),
        "tbody" | "tfoot" | "thead" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Table)?
            {
                let _ = end_tag_tr(parser)?;
                Ok(true)
            } else {
                parser.parse_error_default()?;
                Ok(false)
            }
        }
        "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" => {
            parser.parse_error(
                "unexpected-end-tag-in-table-row",
                OwnedDetail::Name(String::from(name)),
            )?;
            Ok(false)
        }
        _ => table::in_table_end(parser, name),
    }
}

fn end_tag_table_cell(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Table)?
    {
        parser.tree.generate_implied_end_tags(Some(name))?;
        if parser.tree.node(parser.tree.current()?)?.name != name {
            parser.parse_error(
                "unexpected-cell-end-tag",
                OwnedDetail::Name(String::from(name)),
            )?;
            loop {
                let node = parser.tree.open_elements.pop().ok_or(Stop::NotMine)?;
                if parser.tree.node(node)?.name == name {
                    break;
                }
            }
        } else {
            parser.tree.open_elements.pop();
        }
        parser.tree.clear_active_formatting_elements()?;
        parser.phase = Phase::InRow;
    } else {
        parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
    }
    Ok(())
}

fn close_cell(parser: &mut Parser<'_>) -> Found<()> {
    if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("td"), ScopeVariant::Table)?
    {
        end_tag_table_cell(parser, "td")
    } else if parser
        .tree
        .element_in_scope(ScopeTarget::HtmlName("th"), ScopeVariant::Table)?
    {
        end_tag_table_cell(parser, "th")
    } else {
        Ok(())
    }
}

/// `InCellPhase.processStartTag`.
pub fn in_cell_start<'a>(parser: &mut Parser<'a>, tag: &mut StartTag<'a>) -> Found<bool> {
    match tag.name.as_ref() {
        "html" => parser.start_tag_html(tag),
        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName("td"), ScopeVariant::Table)?
                || parser
                    .tree
                    .element_in_scope(ScopeTarget::HtmlName("th"), ScopeVariant::Table)?
            {
                close_cell(parser)?;
                Ok(true)
            } else {
                if !parser.inner_html_truthy() {
                    return Err(Stop::NotMine);
                }
                parser.parse_error_default()?;
                Ok(false)
            }
        }
        _ => body_start::in_body_start(parser, tag),
    }
}

/// `InCellPhase.processEndTag`.
pub fn in_cell_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    match name {
        "td" | "th" => {
            end_tag_table_cell(parser, name)?;
            Ok(false)
        }
        "body" | "caption" | "col" | "colgroup" | "html" => {
            parser.parse_error("unexpected-end-tag", OwnedDetail::Name(String::from(name)))?;
            Ok(false)
        }
        "table" | "tbody" | "tfoot" | "thead" | "tr" => {
            if parser
                .tree
                .element_in_scope(ScopeTarget::HtmlName(name), ScopeVariant::Table)?
            {
                close_cell(parser)?;
                Ok(true)
            } else {
                parser.parse_error_default()?;
                Ok(false)
            }
        }
        _ => body_end::in_body_end(parser, name),
    }
}
