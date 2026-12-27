//! Finds differing runs between two lists, matching `DiffBuilder._differing_runs`.

use std::collections::HashMap;
use std::ops::Range;

use crate::diff::ids::SameId;
use crate::diff::sequence::{self, Run};
use crate::diff::tree::{DictData, NodeId, Tree, Value};
use crate::stop::{Found, Watch};

/// Up to this product of middle lengths, all equal elements are matched exactly.
const EXACT_MATCH_LIMIT: u128 = 500 * 500;

/// The floats that an `i64` can have.
const INTS: Range<f64> = -9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0;

type CostMemo = HashMap<(NodeId, NodeId), u128>;

/// Python's `==` for numbers of different types. `True` is 1.
fn same_number(first: &Value, second: &Value) -> bool {
    match (first, second) {
        (Value::Bool(flag), Value::Int(int)) | (Value::Int(int), Value::Bool(flag)) => {
            *int == i64::from(*flag)
        }
        (Value::Bool(flag), Value::Float(float)) | (Value::Float(float), Value::Bool(flag)) => {
            *float == f64::from(*flag)
        }
        (Value::Int(int), Value::Float(float)) | (Value::Float(float), Value::Int(int)) => {
            float.fract() == 0.0 && INTS.contains(float) && *float as i64 == *int
        }
        (Value::Float(a), Value::Float(b)) => a == b,
        _ => false,
    }
}

fn dict_cost(
    tree: &Tree,
    old_dict: &DictData,
    new_dict: &DictData,
    memo: &mut CostMemo,
    watch: &mut Watch,
) -> Found<u128> {
    let mut total: u128 = 0;
    for &(key, old_val) in &old_dict.entries {
        let step = match new_dict.get(key) {
            Some(new_val) => positional_cost(tree, old_val, new_val, memo, watch)?,
            None => 1,
        };
        total = total.saturating_add(step);
    }
    for &(key, _) in &new_dict.entries {
        if old_dict.get(key).is_none() {
            total = total.saturating_add(1);
        }
    }
    Ok(total)
}

fn positional_cost(
    tree: &Tree,
    old: NodeId,
    new: NodeId,
    memo: &mut CostMemo,
    watch: &mut Watch,
) -> Found<u128> {
    watch.step()?;
    if tree.same_id(old)? == tree.same_id(new)? {
        return Ok(0);
    }
    if let Some(&cached) = memo.get(&(old, new)) {
        return Ok(cached);
    }
    let cost = match (tree.value(old)?, tree.value(new)?) {
        (Value::Dict(old_dict), Value::Dict(new_dict)) => {
            let total = dict_cost(tree, old_dict, new_dict, memo, watch)?;
            memo.insert((old, new), total);
            total
        }
        (Value::List(old_list), Value::List(new_list)) => {
            let mut total = old_list.len().abs_diff(new_list.len()) as u128;
            for (&a, &b) in old_list.iter().zip(new_list.iter()) {
                total = total.saturating_add(positional_cost(tree, a, b, memo, watch)?);
            }
            memo.insert((old, new), total);
            total
        }
        (first, second) => u128::from(!same_number(first, second)),
    };
    Ok(cost)
}

fn run_cost(
    tree: &Tree,
    src: &[NodeId],
    dst: &[NodeId],
    run: Run,
    memo: &mut CostMemo,
    watch: &mut Watch,
) -> Found<u128> {
    let (i1, i2, j1, j2) = run;
    let mut total = (i2 - i1).abs_diff(j2 - j1) as u128;
    let src_slice = src.get(i1..i2).unwrap_or_default();
    let dst_slice = dst.get(j1..j2).unwrap_or_default();
    for (&old, &new) in src_slice.iter().zip(dst_slice.iter()) {
        if tree.same_id(old)? != tree.same_id(new)? {
            total = total.saturating_add(positional_cost(tree, old, new, memo, watch)?);
        }
    }
    Ok(total)
}

fn count_comparisons(src_mid: &[SameId], dst_mid: &[SameId]) -> u128 {
    let mut counts: HashMap<SameId, u128> = HashMap::new();
    for &key in dst_mid {
        let entry = counts.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
    }
    let mut total: u128 = 0;
    for &key in src_mid {
        if let Some(&count) = counts.get(&key) {
            total = total.saturating_add(count);
        }
    }
    total
}

fn common_bounds(src_keys: &[SameId], dst_keys: &[SameId]) -> (usize, usize, usize) {
    let shorter = src_keys.len().min(dst_keys.len());
    let start = src_keys
        .iter()
        .zip(dst_keys.iter())
        .take(shorter)
        .take_while(|(a, b)| a == b)
        .count();
    let common_end = src_keys
        .iter()
        .rev()
        .zip(dst_keys.iter().rev())
        .take(shorter - start)
        .take_while(|(a, b)| a == b)
        .count();
    (
        start,
        src_keys.len() - common_end,
        dst_keys.len() - common_end,
    )
}

fn match_middle(
    tree: &Tree,
    src: &[NodeId],
    dst: &[NodeId],
    mid: (&[SameId], &[SameId]),
    by_position: Run,
    watch: &mut Watch,
) -> Found<Vec<Run>> {
    let (src_mid, dst_mid) = mid;
    let mut memo = HashMap::new();
    let position_cost = run_cost(tree, src, dst, by_position, &mut memo, watch)?;
    let product = (src_mid.len() as u128).saturating_mul(dst_mid.len() as u128);
    let exact = product <= EXACT_MATCH_LIMIT;
    if !exact {
        let comparisons = count_comparisons(src_mid, dst_mid);
        let limit = EXACT_MATCH_LIMIT.max(position_cost.saturating_mul(position_cost));
        if comparisons > limit {
            return Ok(vec![by_position]);
        }
    }
    let start = by_position.0;
    let raw = sequence::diff_runs(src_mid, dst_mid, !exact, watch)?;
    let runs: Vec<Run> = raw
        .into_iter()
        .map(|(i1, i2, j1, j2)| (start + i1, start + i2, start + j1, start + j2))
        .collect();
    let mut total: u128 = 0;
    for &run in &runs {
        total = total.saturating_add(run_cost(tree, src, dst, run, &mut memo, watch)?);
    }
    if total > position_cost {
        return Ok(vec![by_position]);
    }
    Ok(runs)
}

/// Computes the differing `(i1, i2, j1, j2)` runs between `src` and `dst`.
pub fn differing_runs(
    tree: &Tree,
    src: &[NodeId],
    dst: &[NodeId],
    watch: &mut Watch,
) -> Found<Vec<Run>> {
    let src_keys = src
        .iter()
        .map(|&n| tree.same_id(n))
        .collect::<Found<Vec<_>>>()?;
    let dst_keys = dst
        .iter()
        .map(|&n| tree.same_id(n))
        .collect::<Found<Vec<_>>>()?;
    let (start, src_end, dst_end) = common_bounds(&src_keys, &dst_keys);
    if start == src_end && start == dst_end {
        return Ok(Vec::new());
    }
    let by_position = (start, src_end, start, dst_end);
    if start == src_end || start == dst_end {
        return Ok(vec![by_position]);
    }
    let src_mid = src_keys.get(start..src_end).unwrap_or_default();
    let dst_mid = dst_keys.get(start..dst_end).unwrap_or_default();
    match_middle(tree, src, dst, (src_mid, dst_mid), by_position, watch)
}
