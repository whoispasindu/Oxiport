//! Dispatch across all 23 HTML5 insertion-mode phases.

pub mod adoption;
pub mod after;
pub mod body_end;
pub mod body_misc;
pub mod body_start;
pub mod foreign;
pub mod head;
pub mod initial;
pub mod select;
pub mod table;
pub mod table_body;
pub mod table_caption;

use crate::mode::Phase;
use crate::parser::Parser;
use crate::stop::Found;
use crate::tag::{OwnedDetail, StartTag};
use crate::token::Doctype;

/// Dispatches a non-space character token to `phase`.
pub fn dispatch_chars(parser: &mut Parser<'_>, phase: Phase, data: &str) -> Found<bool> {
    match phase {
        Phase::Initial => initial::initial_chars(parser),
        Phase::BeforeHtml => initial::before_html_chars(parser),
        Phase::BeforeHead => initial::before_head_chars(parser),
        Phase::InHead => head::in_head_chars(parser),
        Phase::InHeadNoscript => head::in_head_noscript_chars(parser),
        Phase::AfterHead => head::after_head_chars(parser),
        Phase::InBody | Phase::InCaption | Phase::InCell => body_start::in_body_chars(parser, data),
        Phase::Text => {
            parser.tree.insert_text(data, None)?;
            Ok(false)
        }
        Phase::InTable | Phase::InTableBody | Phase::InRow => table::in_table_chars(parser, data),
        Phase::InTableText => table::in_table_text_chars(parser, data),
        Phase::InColumnGroup => table_caption::in_colgroup_chars(parser),
        Phase::InSelect | Phase::InSelectInTable => select::in_select_chars(parser, data),
        Phase::InForeignContent => foreign::in_foreign_chars(parser, data),
        Phase::AfterBody => after::after_body_chars(parser),
        Phase::InFrameset => after::in_frameset_chars(parser),
        Phase::AfterFrameset => after::after_frameset_chars(parser),
        Phase::AfterAfterBody => after::after_after_body_chars(parser),
        Phase::AfterAfterFrameset => after::after_after_frameset_chars(parser),
    }
}

/// Dispatches a whitespace character token to `phase`.
pub fn dispatch_space(parser: &mut Parser<'_>, phase: Phase, data: &str) -> Found<bool> {
    match phase {
        Phase::Initial | Phase::BeforeHtml | Phase::BeforeHead => Ok(false),
        Phase::InBody | Phase::AfterAfterBody | Phase::AfterAfterFrameset => {
            body_start::in_body_space(parser, data)
        }
        Phase::InTable | Phase::InTableBody | Phase::InRow => table::in_table_space(parser, data),
        Phase::InTableText => table::in_table_text_space(parser, data),
        _ => {
            parser.tree.insert_text(data, None)?;
            Ok(false)
        }
    }
}

/// Dispatches a start tag token to `phase`.
pub fn dispatch_start<'a>(
    parser: &mut Parser<'a>,
    phase: Phase,
    tag: &mut StartTag<'a>,
) -> Found<bool> {
    match phase {
        Phase::Initial => initial::initial_start(parser, tag),
        Phase::BeforeHtml => initial::before_html_start(parser, tag),
        Phase::BeforeHead => initial::before_head_start(parser, tag),
        Phase::InHead => head::in_head_start(parser, tag),
        Phase::InHeadNoscript => head::in_head_noscript_start(parser, tag),
        Phase::AfterHead => head::after_head_start(parser, tag),
        Phase::InBody => body_start::in_body_start(parser, tag),
        Phase::Text => body_end::text_start(),
        Phase::InTable => table::in_table_start(parser, tag),
        Phase::InTableText => table::in_table_text_reprocess(parser),
        Phase::InCaption => table_caption::in_caption_start(parser, tag),
        Phase::InColumnGroup => table_caption::in_colgroup_start(parser, tag),
        Phase::InTableBody => table_body::in_table_body_start(parser, tag),
        Phase::InRow => table_body::in_row_start(parser, tag),
        Phase::InCell => table_body::in_cell_start(parser, tag),
        Phase::InSelect => select::in_select_start(parser, tag),
        Phase::InSelectInTable => select::in_select_in_table_start(parser, tag),
        Phase::InForeignContent => foreign::in_foreign_start(parser, tag),
        Phase::AfterBody => after::after_body_start(parser, tag),
        Phase::InFrameset => after::in_frameset_start(parser, tag),
        Phase::AfterFrameset => after::after_frameset_start(parser, tag),
        Phase::AfterAfterBody => after::after_after_body_start(parser, tag),
        Phase::AfterAfterFrameset => after::after_after_frameset_start(parser, tag),
    }
}

/// Dispatches an end tag token to `parser.phase`.
pub fn dispatch_current_end(parser: &mut Parser<'_>, name: &str) -> Found<bool> {
    let phase = parser.phase;
    dispatch_end(parser, phase, name)
}

/// Dispatches an end tag token to `phase`.
pub fn dispatch_end(parser: &mut Parser<'_>, phase: Phase, name: &str) -> Found<bool> {
    match phase {
        Phase::Initial => initial::initial_end(parser, name),
        Phase::BeforeHtml => initial::before_html_end(parser, name),
        Phase::BeforeHead => initial::before_head_end(parser, name),
        Phase::InHead => head::in_head_end(parser, name),
        Phase::InHeadNoscript => head::in_head_noscript_end(parser, name),
        Phase::AfterHead => head::after_head_end(parser, name),
        Phase::InBody => body_end::in_body_end(parser, name),
        Phase::Text => body_end::text_end(parser, name),
        Phase::InTable => table::in_table_end(parser, name),
        Phase::InTableText => table::in_table_text_reprocess(parser),
        Phase::InCaption => table_caption::in_caption_end(parser, name),
        Phase::InColumnGroup => table_caption::in_colgroup_end(parser, name),
        Phase::InTableBody => table_body::in_table_body_end(parser, name),
        Phase::InRow => table_body::in_row_end(parser, name),
        Phase::InCell => table_body::in_cell_end(parser, name),
        Phase::InSelect => select::in_select_end(parser, name),
        Phase::InSelectInTable => select::in_select_in_table_end(parser, name),
        Phase::InForeignContent => foreign::in_foreign_end(parser, name),
        Phase::AfterBody => after::after_body_end(parser, name),
        Phase::InFrameset => after::in_frameset_end(parser, name),
        Phase::AfterFrameset => after::after_frameset_end(parser, name),
        Phase::AfterAfterBody => after::after_after_body_end(parser, name),
        Phase::AfterAfterFrameset => after::after_after_frameset_end(parser, name),
    }
}

/// Dispatches a comment token to `phase`.
pub fn dispatch_comment(parser: &mut Parser<'_>, phase: Phase, data: &str) -> Found<bool> {
    match phase {
        Phase::Initial | Phase::BeforeHtml | Phase::AfterAfterBody | Phase::AfterAfterFrameset => {
            let doc = parser.tree.document;
            parser.tree.insert_comment(String::from(data), Some(doc))?;
            Ok(false)
        }
        Phase::AfterBody => {
            let html = *parser
                .tree
                .open_elements
                .first()
                .ok_or(crate::stop::Stop::NotMine)?;
            parser.tree.insert_comment(String::from(data), Some(html))?;
            Ok(false)
        }
        Phase::InTableText => table::in_table_text_reprocess(parser),
        _ => {
            parser.tree.insert_comment(String::from(data), None)?;
            Ok(false)
        }
    }
}

/// Dispatches a DOCTYPE token to `phase`.
pub fn dispatch_doctype(
    parser: &mut Parser<'_>,
    phase: Phase,
    doctype: &Doctype<'_>,
) -> Found<bool> {
    match phase {
        Phase::Initial => initial::initial_doctype(parser, doctype),
        _ => {
            parser.parse_error("unexpected-doctype", OwnedDetail::None)?;
            Ok(false)
        }
    }
}

/// Dispatches end-of-file to `parser.phase`.
pub fn dispatch_eof(parser: &mut Parser<'_>) -> Found<bool> {
    match parser.phase {
        Phase::Initial => initial::initial_eof(parser),
        Phase::BeforeHtml => initial::before_html_eof(parser),
        Phase::BeforeHead => initial::before_head_eof(parser),
        Phase::InHead => head::in_head_eof(parser),
        Phase::InHeadNoscript => head::in_head_noscript_eof(parser),
        Phase::AfterHead => head::after_head_eof(parser),
        Phase::InBody | Phase::InCaption | Phase::InCell => body_start::in_body_eof(parser),
        Phase::Text => body_end::text_eof(parser),
        Phase::InTable | Phase::InTableBody | Phase::InRow => table::in_table_eof(parser),
        Phase::InTableText => table::in_table_text_eof(parser),
        Phase::InColumnGroup => table_caption::in_colgroup_eof(parser),
        Phase::InSelect | Phase::InSelectInTable => select::in_select_eof(parser),
        Phase::InFrameset => after::in_frameset_eof(parser),
        Phase::AfterBody
        | Phase::AfterFrameset
        | Phase::AfterAfterBody
        | Phase::AfterAfterFrameset => Ok(false),
        Phase::InForeignContent => Err(crate::stop::Stop::NotMine),
    }
}
