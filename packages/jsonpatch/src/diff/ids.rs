//! Tells from bottom to top which values have the same JSON text.

use std::collections::HashMap;
use std::hash::Hash;

use crate::diff::tree::{StrId, Value};
use crate::stop::{Found, Stop, Watch};

/// The same for two values if `json.dumps(value, sort_keys=True)` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SameId {
    Null,
    Bool(bool),
    Int(i64),
    Float(u64),
    Str(StrId),
    List(u32),
    Dict(u32),
}

/// Lists and dicts get a number the first time that their content is seen.
#[derive(Default)]
struct Seen {
    lists: HashMap<Vec<SameId>, u32>,
    dicts: HashMap<Vec<(StrId, SameId)>, u32>,
}

fn number<K: Eq + Hash>(map: &mut HashMap<K, u32>, key: K) -> Found<u32> {
    let next = u32::try_from(map.len()).map_err(|_| Stop::NotMine)?;
    Ok(*map.entry(key).or_insert(next))
}

fn id_of(value: &Value, ids: &[SameId], seen: &mut Seen) -> Found<SameId> {
    let child = |node: u32| ids.get(node as usize).copied().ok_or(Stop::NotMine);
    Ok(match value {
        Value::Null => SameId::Null,
        Value::Bool(flag) => SameId::Bool(*flag),
        Value::Int(number) => SameId::Int(*number),
        Value::Float(number) => SameId::Float(number.to_bits()),
        Value::Str(text) => SameId::Str(*text),
        Value::List(items) => {
            let key = items
                .iter()
                .map(|&node| child(node))
                .collect::<Found<_>>()?;
            SameId::List(number(&mut seen.lists, key)?)
        }
        Value::Dict(dict) => {
            let pair = |&(key, node)| Ok((key, child(node)?));
            let mut key = dict.entries.iter().map(pair).collect::<Found<Vec<_>>>()?;
            key.sort_unstable_by_key(|&(name, _)| name);
            SameId::Dict(number(&mut seen.dicts, key)?)
        }
    })
}

/// The ids of all `values`. The children of a value come before it.
pub fn build(values: &[Value], watch: &mut Watch) -> Found<Vec<SameId>> {
    let mut seen = Seen::default();
    let mut ids = Vec::with_capacity(values.len());
    for value in values {
        watch.step()?;
        ids.push(id_of(value, &ids, &mut seen)?);
    }
    Ok(ids)
}
