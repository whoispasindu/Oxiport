//! Adoption agency algorithm (`InBodyPhase.endTagFormatting`).

use crate::names::{is_special, is_table_insert_mode};
use crate::parser::Parser;
use crate::stop::{Found, Stop};
use crate::tag::OwnedDetail;
use crate::tree::{NodeId, ScopeTarget, ScopeVariant};

use super::body_end;

fn find_formatting_element(parser: &mut Parser<'_>, name: &str) -> Found<Option<NodeId>> {
    let Some(formatting) = parser.tree.element_in_active_formatting_elements(name)? else {
        body_end::end_tag_other(parser, name)?;
        return Ok(None);
    };
    let in_open = parser.tree.open_elements.contains(&formatting);
    let el_name = parser.tree.node(formatting)?.name.clone();
    if in_open
        && !parser
            .tree
            .element_in_scope(ScopeTarget::HtmlName(&el_name), ScopeVariant::Default)?
    {
        body_end::end_tag_other(parser, name)?;
        return Ok(None);
    }
    if !in_open {
        parser.parse_error("adoption-agency-1.2", OwnedDetail::Name(String::from(name)))?;
        if let Some(pos) = parser
            .tree
            .active_formatting
            .iter()
            .position(|&x| x == Some(formatting))
        {
            parser.tree.active_formatting.remove(pos);
        }
        return Ok(None);
    }
    if parser.tree.current()? != formatting {
        parser.parse_error("adoption-agency-1.3", OwnedDetail::Name(String::from(name)))?;
    }
    Ok(Some(formatting))
}

fn inner_adoption_loop(
    parser: &mut Parser<'_>,
    formatting: NodeId,
    furthest_block: NodeId,
    bookmark: &mut usize,
) -> Found<NodeId> {
    let mut last_node = furthest_block;
    let mut index = parser
        .tree
        .open_elements
        .iter()
        .position(|&x| x == furthest_block)
        .ok_or(Stop::NotMine)?;
    for _ in 0..3 {
        index = index.checked_sub(1).ok_or(Stop::NotMine)?;
        let mut node = *parser.tree.open_elements.get(index).ok_or(Stop::NotMine)?;
        let Some(afe_pos) = parser
            .tree
            .active_formatting
            .iter()
            .position(|&x| x == Some(node))
        else {
            if let Some(pos) = parser.tree.open_elements.iter().position(|&x| x == node) {
                parser.tree.open_elements.remove(pos);
            }
            continue;
        };
        if node == formatting {
            break;
        }
        if last_node == furthest_block {
            *bookmark = afe_pos + 1;
        }
        let clone = parser.tree.clone_node(node)?;
        if let Some(slot) = parser.tree.active_formatting.get_mut(afe_pos) {
            *slot = Some(clone);
        }
        if let Some(oe_pos) = parser.tree.open_elements.iter().position(|&x| x == node)
            && let Some(slot) = parser.tree.open_elements.get_mut(oe_pos)
        {
            *slot = clone;
        }
        node = clone;
        if let Some(parent) = parser.tree.node(last_node)?.parent {
            parser.tree.remove_child(parent, last_node)?;
        }
        parser.tree.append_child(node, last_node)?;
        last_node = node;
    }
    Ok(last_node)
}

fn finish_adoption_step(
    parser: &mut Parser<'_>,
    formatting: NodeId,
    furthest_block: NodeId,
    common_ancestor: NodeId,
    last_node: NodeId,
    bookmark: usize,
) -> Found<()> {
    if let Some(parent) = parser.tree.node(last_node)?.parent {
        parser.tree.remove_child(parent, last_node)?;
    }
    if is_table_insert_mode(&parser.tree.node(common_ancestor)?.name) {
        let (parent, insert_before) = parser.tree.get_table_misnested_node_position()?;
        let ref_node = insert_before.ok_or(Stop::NotMine)?;
        parser.tree.insert_before(parent, last_node, ref_node)?;
    } else {
        parser.tree.append_child(common_ancestor, last_node)?;
    }
    let clone = parser.tree.clone_node(formatting)?;
    parser.tree.reparent_children(furthest_block, clone)?;
    parser.tree.append_child(furthest_block, clone)?;
    let afe_pos = parser
        .tree
        .active_formatting
        .iter()
        .position(|&x| x == Some(formatting))
        .ok_or(Stop::NotMine)?;
    parser.tree.active_formatting.remove(afe_pos);
    let insert_at = bookmark.min(parser.tree.active_formatting.len());
    parser.tree.active_formatting.insert(insert_at, Some(clone));
    let oe_pos = parser
        .tree
        .open_elements
        .iter()
        .position(|&x| x == formatting)
        .ok_or(Stop::NotMine)?;
    parser.tree.open_elements.remove(oe_pos);
    let fb_pos = parser
        .tree
        .open_elements
        .iter()
        .position(|&x| x == furthest_block)
        .ok_or(Stop::NotMine)?;
    parser.tree.open_elements.insert(fb_pos + 1, clone);
    Ok(())
}

/// Runs the adoption agency algorithm for formatting end tags.
pub fn end_tag_formatting(parser: &mut Parser<'_>, name: &str) -> Found<()> {
    for _ in 0..8 {
        let Some(formatting) = find_formatting_element(parser, name)? else {
            return Ok(());
        };
        let afe_index = parser
            .tree
            .open_elements
            .iter()
            .position(|&x| x == formatting)
            .ok_or(Stop::NotMine)?;
        let mut furthest_block = None;
        for &id in parser.tree.open_elements.get(afe_index..).unwrap_or(&[]) {
            let n = parser.tree.node(id)?;
            if is_special(n.namespace, &n.name) {
                furthest_block = Some(id);
                break;
            }
        }
        let Some(furthest_block) = furthest_block else {
            while parser.tree.open_elements.pop().ok_or(Stop::NotMine)? != formatting {}
            if let Some(pos) = parser
                .tree
                .active_formatting
                .iter()
                .position(|&x| x == Some(formatting))
            {
                parser.tree.active_formatting.remove(pos);
            }
            return Ok(());
        };
        let common_ancestor = if afe_index == 0 {
            parser.tree.current()?
        } else {
            *parser
                .tree
                .open_elements
                .get(afe_index - 1)
                .ok_or(Stop::NotMine)?
        };
        let mut bookmark = parser
            .tree
            .active_formatting
            .iter()
            .position(|&x| x == Some(formatting))
            .ok_or(Stop::NotMine)?;
        let last_node = inner_adoption_loop(parser, formatting, furthest_block, &mut bookmark)?;
        finish_adoption_step(
            parser,
            formatting,
            furthest_block,
            common_ancestor,
            last_node,
            bookmark,
        )?;
    }
    Ok(())
}
