//! Insertion modes and `resetInsertionMode`.

use crate::stop::{Found, Stop};
use crate::tree::Tree;

/// All 23 insertion-mode phases of `html5parser.getPhases`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    InHeadNoscript,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableText,
    InCaption,
    InColumnGroup,
    InTableBody,
    InRow,
    InCell,
    InSelect,
    InSelectInTable,
    InForeignContent,
    AfterBody,
    InFrameset,
    AfterFrameset,
    AfterAfterBody,
    AfterAfterFrameset,
}

/// All 23 phase keys in `parser.phases`, in order.
pub const PHASE_NAMES: [&str; 23] = [
    "initial",
    "beforeHtml",
    "beforeHead",
    "inHead",
    "inHeadNoscript",
    "afterHead",
    "inBody",
    "text",
    "inTable",
    "inTableText",
    "inCaption",
    "inColumnGroup",
    "inTableBody",
    "inRow",
    "inCell",
    "inSelect",
    "inSelectInTable",
    "inForeignContent",
    "afterBody",
    "inFrameset",
    "afterFrameset",
    "afterAfterBody",
    "afterAfterFrameset",
];

impl Phase {
    /// Returns the key of this phase in `parser.phases`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::BeforeHtml => "beforeHtml",
            Self::BeforeHead => "beforeHead",
            Self::InHead => "inHead",
            Self::InHeadNoscript => "inHeadNoscript",
            Self::AfterHead => "afterHead",
            Self::InBody => "inBody",
            Self::Text => "text",
            Self::InTable => "inTable",
            Self::InTableText => "inTableText",
            Self::InCaption => "inCaption",
            Self::InColumnGroup => "inColumnGroup",
            Self::InTableBody => "inTableBody",
            Self::InRow => "inRow",
            Self::InCell => "inCell",
            Self::InSelect => "inSelect",
            Self::InSelectInTable => "inSelectInTable",
            Self::InForeignContent => "inForeignContent",
            Self::AfterBody => "afterBody",
            Self::InFrameset => "inFrameset",
            Self::AfterFrameset => "afterFrameset",
            Self::AfterAfterBody => "afterAfterBody",
            Self::AfterAfterFrameset => "afterAfterFrameset",
        }
    }

    /// Looks up a phase from its key in `parser.phases`.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "initial" => Self::Initial,
            "beforeHtml" => Self::BeforeHtml,
            "beforeHead" => Self::BeforeHead,
            "inHead" => Self::InHead,
            "inHeadNoscript" => Self::InHeadNoscript,
            "afterHead" => Self::AfterHead,
            "inBody" => Self::InBody,
            "text" => Self::Text,
            "inTable" => Self::InTable,
            "inTableText" => Self::InTableText,
            "inCaption" => Self::InCaption,
            "inColumnGroup" => Self::InColumnGroup,
            "inTableBody" => Self::InTableBody,
            "inRow" => Self::InRow,
            "inCell" => Self::InCell,
            "inSelect" => Self::InSelect,
            "inSelectInTable" => Self::InSelectInTable,
            "inForeignContent" => Self::InForeignContent,
            "afterBody" => Self::AfterBody,
            "inFrameset" => Self::InFrameset,
            "afterFrameset" => Self::AfterFrameset,
            "afterAfterBody" => Self::AfterAfterBody,
            "afterAfterFrameset" => Self::AfterAfterFrameset,
            _ => return None,
        })
    }
}

fn mode_for_element(name: &str) -> Option<Phase> {
    Some(match name {
        "select" => Phase::InSelect,
        "td" | "th" => Phase::InCell,
        "tr" => Phase::InRow,
        "tbody" | "thead" | "tfoot" => Phase::InTableBody,
        "caption" => Phase::InCaption,
        "colgroup" => Phase::InColumnGroup,
        "table" => Phase::InTable,
        "head" | "body" => Phase::InBody,
        "frameset" => Phase::InFrameset,
        "html" => Phase::BeforeHead,
        _ => return None,
    })
}

/// Computes the new phase for `HTMLParser.resetInsertionMode`.
pub fn reset_insertion_mode(tree: &Tree, inner_html: Option<&str>) -> Found<Phase> {
    let first = *tree.open_elements.first().ok_or(Stop::NotMine)?;
    let inner_truthy = inner_html.is_some_and(|s| !s.is_empty());
    let mut last = false;
    for &id in tree.open_elements.iter().rev() {
        let node = tree.node(id)?;
        let mut node_name = node.name.as_str();
        if id == first {
            if !inner_truthy {
                return Err(Stop::NotMine);
            }
            last = true;
            node_name = inner_html.ok_or(Stop::NotMine)?;
        }
        if matches!(node_name, "select" | "colgroup" | "head" | "html") && !inner_truthy {
            return Err(Stop::NotMine);
        }
        if !last && node.namespace != tree.default_namespace {
            continue;
        }
        if let Some(phase) = mode_for_element(node_name) {
            return Ok(phase);
        }
        if last {
            return Ok(Phase::InBody);
        }
    }
    Err(Stop::NotMine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::Namespace;

    #[test]
    fn phase_roundtrip() {
        for name in PHASE_NAMES {
            let phase = Phase::from_name(name);
            assert_eq!(phase.map(Phase::name), Some(name));
        }
    }

    #[test]
    fn reset_mode_body() {
        let mut tree = Tree::new(Namespace::Html);
        tree.insert_root("html");
        let _ = tree.insert_element("body", None, Vec::new());
        assert_eq!(reset_insertion_mode(&tree, None).ok(), Some(Phase::InBody));
    }
}
