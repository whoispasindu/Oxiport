//! Pure Rust parsing and expansion of cron expression fields.

/// Inclusive minimum and maximum bounds for each cron field.
pub const RANGES: [(i32, i32); 7] = [
    (0, 59),
    (0, 23),
    (1, 31),
    (1, 12),
    (0, 6),
    (0, 59),
    (1970, 2099),
];
/// Value counts that mean a field covers its entire range.
pub const LEN_MEANS_ALL: [usize; 7] = [60, 24, 31, 12, 7, 60, 130];
/// Field index for day of month.
pub const DAY_FIELD: usize = 2;
/// Field index for month.
pub const MONTH_FIELD: usize = 3;
/// Field index for day of week.
pub const DOW_FIELD: usize = 4;
/// Field index for second.
pub const SECOND_FIELD: usize = 5;
/// Field index for year.
pub const YEAR_FIELD: usize = 6;

const MAX_EXPR_LEN: usize = 1000;
const MAX_DIGITS: usize = 9;
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const DOWS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// Expanded values for one cron field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpandedField {
    All,
    Values { values: Vec<i32>, has_last: bool },
}

/// Complete parsed result for `_expand`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedCron {
    pub fields: Vec<ExpandedField>,
    pub expressions: Vec<String>,
}

struct RangeFill {
    field_index: usize,
    low: i32,
    high: i32,
    step: i32,
    start_at_field_max: bool,
    field_min: i32,
    field_max: i32,
}

/// Parses and expands a standard ASCII cron expression without hash or strict checks.
pub fn expand_expression(input: &str, second_at_beginning: bool) -> Option<ExpandedCron> {
    if input.len() >= MAX_EXPR_LEN || !input.is_ascii() {
        return None;
    }
    let lowered = input.to_ascii_lowercase();
    let (efl, move_second) = match alias_expansion(&lowered) {
        Some(alias) => (alias, false),
        None => (lowered.as_str(), second_at_beginning),
    };
    let mut expressions = split_ascii_fields(efl);
    if !matches!(expressions.len(), 5..=7) {
        return None;
    }
    if expressions.len() > 5 && move_second {
        let first = expressions.remove(0);
        expressions.insert(SECOND_FIELD, first);
    }
    let mut fields = Vec::with_capacity(expressions.len());
    for (idx, expr) in expressions.iter().enumerate() {
        fields.push(parse_field(idx, expr, &expressions)?);
    }
    Some(ExpandedCron {
        fields,
        expressions: expressions.into_iter().map(str::to_owned).collect(),
    })
}

fn alias_expansion(lowered: &str) -> Option<&'static str> {
    match lowered {
        "@midnight" | "@daily" => Some("0 0 * * *"),
        "@hourly" => Some("0 * * * *"),
        "@weekly" => Some("0 0 * * 0"),
        "@monthly" => Some("0 0 1 * *"),
        "@yearly" | "@annually" => Some("0 0 1 1 *"),
        _ => None,
    }
}

fn split_ascii_fields(text: &str) -> Vec<&str> {
    text.split([' ', '\t', '\n', '\x0b', '\x0c', '\r'])
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_field(field_index: usize, expr: &str, expressions: &[&str]) -> Option<ExpandedField> {
    if expr.is_empty() || expr.starts_with('h') || expr.starts_with('r') {
        return None;
    }
    let normalized = if expr.contains('?') {
        if expr != "?" || (field_index != DAY_FIELD && field_index != DOW_FIELD) {
            return None;
        }
        "*"
    } else {
        expr
    };
    if normalized == "*" {
        return Some(ExpandedField::All);
    }
    let mut values = Vec::new();
    let mut has_last = false;
    for token in normalized.split(',') {
        if token.is_empty() || token == "*" {
            return None;
        }
        parse_token(field_index, token, &mut values, &mut has_last)?;
    }
    values.sort_unstable();
    values.dedup();
    if !has_last && values.len() == *LEN_MEANS_ALL.get(field_index)? {
        let day_expr = expressions.get(DAY_FIELD).copied().unwrap_or("");
        let dow_expr = expressions.get(DOW_FIELD).copied().unwrap_or("");
        let keep = (field_index == DAY_FIELD && dow_expr != "*")
            || (field_index == DOW_FIELD && day_expr != "*");
        if !keep {
            return Some(ExpandedField::All);
        }
    }
    Some(ExpandedField::Values { values, has_last })
}

fn parse_token(idx: usize, token: &str, values: &mut Vec<i32>, has_last: &mut bool) -> Option<()> {
    if token.contains('#') {
        return None;
    }
    if idx == DAY_FIELD && token == "l" {
        *has_last = true;
        return Some(());
    }
    if token.contains('-') || token.contains('/') {
        return parse_range_or_step(idx, token, values);
    }
    let val = apply_alias(parse_atom(idx, token)?, idx);
    let &(lo, hi) = RANGES.get(idx)?;
    if val < lo || val > hi {
        return None;
    }
    values.push(val);
    Some(())
}

fn parse_range_or_step(field_index: usize, token: &str, values: &mut Vec<i32>) -> Option<()> {
    let &(field_min, field_max) = RANGES.get(field_index)?;
    let (left, step, has_slash) = split_step(token)?;
    let (mut low, mut high, start_with_step, high_is_last_day) =
        parse_bounds(field_index, left, has_slash, field_min, field_max)?;
    low = apply_alias(low, field_index);
    high = apply_alias(high, field_index);
    if low.min(high) < field_min || low.max(high) > field_max {
        return None;
    }
    let start_at_field_max = (start_with_step || high_is_last_day) && low == high;
    if low == high && !start_with_step && !high_is_last_day && field_index != YEAR_FIELD {
        low = field_min;
        high = field_max;
    }
    let spec = RangeFill {
        field_index,
        low,
        high,
        step,
        start_at_field_max,
        field_min,
        field_max,
    };
    fill_range(&spec, values)
}

fn split_step(token: &str) -> Option<(&str, i32, bool)> {
    match token.split_once('/') {
        Some((left, right)) => {
            if right.contains('/') {
                return None;
            }
            let step = parse_digits(right)?;
            (step > 0).then_some((left, step, true))
        }
        None => Some((token, 1, false)),
    }
}

fn parse_bounds(
    field_index: usize,
    left: &str,
    has_slash: bool,
    field_min: i32,
    field_max: i32,
) -> Option<(i32, i32, bool, bool)> {
    if left == "*" {
        return has_slash.then_some((field_min, field_max, false, false));
    }
    if let Some((low_s, high_s)) = left.split_once('-') {
        if low_s.is_empty() || high_s.is_empty() || high_s.contains('-') {
            return None;
        }
        let low = parse_atom(field_index, low_s)?;
        let high_is_last = field_index == DAY_FIELD && high_s == "l";
        let high = if high_is_last {
            31
        } else {
            parse_atom(field_index, high_s)?
        };
        return Some((low, high, false, high_is_last));
    }
    has_slash.then(|| Some((parse_atom(field_index, left)?, field_max, true, false)))?
}

fn fill_range(spec: &RangeFill, values: &mut Vec<i32>) -> Option<()> {
    if spec.start_at_field_max {
        values.push(spec.low);
        return Some(());
    }
    if spec.low > spec.high {
        if spec.field_index == YEAR_FIELD {
            return None;
        }
        let last = push_stepped(spec.low, spec.field_max, spec.step, values);
        let to_skip = spec
            .step
            .saturating_sub(spec.field_max - last)
            .saturating_sub(1);
        if let Some(start) = spec.field_min.checked_add(to_skip) {
            push_stepped(start, spec.high, spec.step, values);
        }
        return Some(());
    }
    push_stepped(spec.low, spec.high, spec.step, values);
    Some(())
}

fn push_stepped(start: i32, end: i32, step: i32, values: &mut Vec<i32>) -> i32 {
    let mut last = start;
    let mut v = start;
    while v <= end {
        values.push(v);
        last = v;
        let Some(next) = v.checked_add(step) else {
            break;
        };
        v = next;
    }
    last
}

fn parse_atom(field_index: usize, text: &str) -> Option<i32> {
    if let Some(num) = parse_digits(text) {
        return Some(num);
    }
    match field_index {
        MONTH_FIELD => MONTHS
            .iter()
            .position(|&m| m == text)
            .map(|i| (i + 1) as i32),
        DOW_FIELD => DOWS.iter().position(|&d| d == text).map(|i| i as i32),
        _ => None,
    }
}

fn parse_digits(text: &str) -> Option<i32> {
    if text.is_empty() || text.len() > MAX_DIGITS {
        return None;
    }
    let mut acc: i32 = 0;
    for &b in text.as_bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(i32::from(b - b'0'))?;
    }
    Some(acc)
}

fn apply_alias(val: i32, field_index: usize) -> i32 {
    if field_index == DOW_FIELD && val == 7 {
        0
    } else {
        val
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vals(items: &[i32]) -> ExpandedField {
        ExpandedField::Values {
            values: items.to_vec(),
            has_last: false,
        }
    }

    #[test]
    fn expands_ranges_aliases_and_specials() {
        let got = expand_expression("*/15 0-5,10 * * mon-fri", false);
        assert_eq!(
            got.as_ref().map(|c| &c.fields),
            Some(&vec![
                vals(&[0, 15, 30, 45]),
                vals(&[0, 1, 2, 3, 4, 5, 10]),
                ExpandedField::All,
                ExpandedField::All,
                vals(&[1, 2, 3, 4, 5])
            ])
        );
        let wrap = expand_expression("59/15 1-1 31-l 4-1/3 0-7", false);
        assert_eq!(
            wrap.as_ref().map(|c| &c.fields),
            Some(&vec![
                vals(&[59]),
                ExpandedField::All,
                vals(&[31]),
                vals(&[1, 4, 7, 10]),
                vals(&[0, 1, 2, 3, 4, 5, 6])
            ])
        );
        assert_eq!(
            expand_expression("0 0 1 1 * 0 2026-2026", false)
                .and_then(|c| c.fields.get(6).cloned()),
            Some(vals(&[2026]))
        );
        assert!(expand_expression("0 0 1 1 * 0 2026-2025", false).is_none());
        assert!(expand_expression("0 0 * * 1#2", false).is_none());
        assert!(expand_expression("0 0 15w * *", false).is_none());
        assert!(expand_expression("*,0 * * * *", false).is_none());
    }
}
