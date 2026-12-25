//! The three lists of hits become one.

/// Where the schema of a candidate comes from.
#[derive(Debug, Clone, Copy)]
pub enum Name {
    /// The prefix that is in the text.
    Found(usize, usize),
    /// `mailto:`, for an address without it.
    Mail,
    /// Nothing, for a link without a schema.
    None,
}

/// A hit of one of the patterns.
#[derive(Debug, Clone, Copy)]
pub struct Candidate {
    pub name: Name,
    pub index: usize,
    pub last: usize,
}

/// `_choose`: which of two comes first. On a full tie it is `a`.
fn is_first(a: Candidate, b: Candidate) -> bool {
    if a.index != b.index {
        return a.index < b.index;
    }
    a.last >= b.last
}

/// The merge loop of `match`: each list is sorted, and what overlaps is dropped.
pub fn merge(lists: [&[Candidate]; 3]) -> Vec<Candidate> {
    let mut rest = lists;
    let mut result = Vec::new();
    let mut last = 0;
    loop {
        let mut best: Option<(usize, Candidate)> = None;
        for (number, list) in rest.iter().enumerate() {
            if let Some(&candidate) = list.first()
                && best.is_none_or(|(_, so_far)| !is_first(so_far, candidate))
            {
                best = Some((number, candidate));
            }
        }
        let Some((number, candidate)) = best else {
            return result;
        };
        if let Some(list) = rest.get_mut(number) {
            *list = list.get(1..).unwrap_or_default();
        }
        if candidate.index >= last {
            last = candidate.last;
            result.push(candidate);
        }
    }
}
