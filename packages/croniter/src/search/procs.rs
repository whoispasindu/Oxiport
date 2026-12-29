//! Individual field processors matching croniter's `_calc_inner` procedures.

use crate::clock::{
    WallTime, cron_weekday, days_from_civil, first_weekday_of_month, last_day_of_month,
    nearest_weekday,
};
use crate::search::spec::{DayField, Schedule, YearField};

/// Result of applying the field processors to one candidate wall time.
#[derive(Debug, Clone, Copy)]
pub enum ProcStep {
    Unchanged,
    Changed(WallTime),
    Exhausted,
}

/// Runs the seven cron field processors in order, stopping at the first adjustment.
pub fn advance_once(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let dom_step: fn(&Schedule, WallTime, bool) -> ProcStep = if schedule.nearest_weekday != 0 {
        proc_nearest_weekday
    } else {
        proc_day_of_month
    };
    let dow_step: fn(&Schedule, WallTime, bool) -> ProcStep = if schedule.has_nth {
        proc_day_of_week_nth
    } else {
        proc_day_of_week
    };
    for step in [
        proc_year,
        proc_month,
        dom_step,
        dow_step,
        proc_hour,
        proc_minute,
        proc_second,
    ] {
        let res = step(schedule, d, is_prev);
        if !matches!(res, ProcStep::Unchanged) {
            return res;
        }
    }
    ProcStep::Unchanged
}

fn proc_year(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let Some(YearField::Values(years)) = &schedule.year else {
        return ProcStep::Unchanged;
    };
    let Some(diff) = nearest_diff_year(d.year, years, is_prev) else {
        return ProcStep::Exhausted;
    };
    if diff == 0 {
        return ProcStep::Unchanged;
    }
    let Some(year) = d.year.checked_add(diff) else {
        return ProcStep::Exhausted;
    };
    let next = if is_prev {
        WallTime::new(year, 12, 31, 23, 59, 59)
    } else {
        WallTime::new(year, 1, 1, 0, 0, 0)
    };
    next.map_or(ProcStep::Exhausted, ProcStep::Changed)
}

fn proc_month(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let Some(months) = schedule.month.as_slice() else {
        return ProcStep::Unchanged;
    };
    let Some(diff) = nearest_diff_u8(i32::from(d.month), months, false, 12, is_prev) else {
        return ProcStep::Unchanged;
    };
    if diff == 0 {
        return ProcStep::Unchanged;
    }
    let m0 = i32::from(d.month) - 1 + diff;
    let Some(year) = d.year.checked_add(m0.div_euclid(12)) else {
        return ProcStep::Exhausted;
    };
    let month = (m0.rem_euclid(12) + 1) as u8;
    let next = if is_prev {
        WallTime::new(year, month, last_day_of_month(year, month), 23, 59, 59)
    } else {
        WallTime::new(year, month, 1, 0, 0, 0)
    };
    next.map_or(ProcStep::Exhausted, ProcStep::Changed)
}

fn proc_day_of_month(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let DayField::Values {
        items,
        len,
        has_last,
    } = &schedule.day
    else {
        return ProcStep::Unchanged;
    };
    let Some(values) = items.get(..*len) else {
        return ProcStep::Exhausted;
    };
    let days = last_day_of_month(d.year, d.month);
    if *has_last && days == d.day {
        return ProcStep::Unchanged;
    }
    let rv = if is_prev {
        let (py, pm) = if d.month == 1 {
            (d.year - 1, 12)
        } else {
            (d.year, d.month - 1)
        };
        i32::from(last_day_of_month(py, pm))
    } else {
        i32::from(days)
    };
    let diff = nearest_diff_u8(i32::from(d.day), values, *has_last, rv, is_prev);
    shift_day(d, diff, is_prev)
}

fn proc_day_of_week(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let Some(values) = schedule.dow.as_slice() else {
        return ProcStep::Unchanged;
    };
    let dow = cron_weekday(days_from_civil(d.year, d.month, d.day));
    shift_day(
        d,
        nearest_diff_u8(i32::from(dow), values, false, 7, is_prev),
        is_prev,
    )
}

fn proc_day_of_week_nth(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let days = last_day_of_month(d.year, d.month);
    let mut best: Option<u8> = None;
    for (wday, &mask) in schedule.nth_weekday.iter().enumerate() {
        if mask == 0 {
            continue;
        }
        let first = first_weekday_of_month(d.year, d.month, wday as u8);
        for n in 1u8..=5 {
            if (mask & (1 << n)) != 0 {
                let cand = first + 7 * (n - 1);
                if cand <= days {
                    best = pick_day(best, cand, d.day, is_prev);
                }
            }
        }
        if (mask & 1) != 0 {
            best = pick_day(best, first + 7 * ((days - first) / 7), d.day, is_prev);
        }
    }
    finish_day_candidates(d, days, best, is_prev)
}

fn proc_nearest_weekday(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let days = last_day_of_month(d.year, d.month);
    let mut best: Option<u8> = None;
    for w_day in 1u8..=31 {
        if (schedule.nearest_weekday & (1u32 << w_day)) != 0 {
            best = pick_day(
                best,
                nearest_weekday(d.year, d.month, w_day),
                d.day,
                is_prev,
            );
        }
    }
    finish_day_candidates(d, days, best, is_prev)
}

fn proc_hour(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let Some(values) = schedule.hour.as_slice() else {
        return ProcStep::Unchanged;
    };
    let Some(diff) = nearest_diff_u8(i32::from(d.hour), values, false, 24, is_prev) else {
        return ProcStep::Unchanged;
    };
    if diff == 0 {
        return ProcStep::Unchanged;
    }
    let Some(s) = d.add_hours(i64::from(diff)) else {
        return ProcStep::Exhausted;
    };
    ProcStep::Changed(if is_prev {
        s.with_hms(s.hour, 59, 59)
    } else {
        s.with_hms(s.hour, 0, 0)
    })
}

fn proc_minute(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let Some(values) = schedule.minute.as_slice() else {
        return ProcStep::Unchanged;
    };
    let Some(diff) = nearest_diff_u8(i32::from(d.minute), values, false, 60, is_prev) else {
        return ProcStep::Unchanged;
    };
    if diff == 0 {
        return ProcStep::Unchanged;
    }
    let Some(s) = d.add_minutes(i64::from(diff)) else {
        return ProcStep::Exhausted;
    };
    ProcStep::Changed(if is_prev {
        s.with_hms(s.hour, s.minute, 59)
    } else {
        s.with_hms(s.hour, s.minute, 0)
    })
}

fn proc_second(schedule: &Schedule, d: WallTime, is_prev: bool) -> ProcStep {
    let Some(values) = schedule.second.as_ref().and_then(|f| f.as_slice()) else {
        return ProcStep::Unchanged;
    };
    let Some(diff) = nearest_diff_u8(i32::from(d.second), values, false, 60, is_prev) else {
        return ProcStep::Unchanged;
    };
    if diff == 0 {
        return ProcStep::Unchanged;
    }
    d.add_seconds(i64::from(diff))
        .map_or(ProcStep::Exhausted, ProcStep::Changed)
}

fn shift_day(d: WallTime, diff: Option<i32>, is_prev: bool) -> ProcStep {
    let Some(diff) = diff else {
        return ProcStep::Unchanged;
    };
    if diff == 0 {
        return ProcStep::Unchanged;
    }
    let Some(s) = d.add_days(i64::from(diff)) else {
        return ProcStep::Exhausted;
    };
    ProcStep::Changed(if is_prev {
        s.with_hms(23, 59, 59)
    } else {
        s.with_hms(0, 0, 0)
    })
}

fn pick_day(best: Option<u8>, cand: u8, current: u8, is_prev: bool) -> Option<u8> {
    let ok = if is_prev {
        cand <= current
    } else {
        current <= cand
    };
    if !ok {
        return best;
    }
    Some(match best {
        None => cand,
        Some(prev) => {
            if is_prev {
                prev.max(cand)
            } else {
                prev.min(cand)
            }
        }
    })
}

fn finish_day_candidates(d: WallTime, days: u8, best: Option<u8>, is_prev: bool) -> ProcStep {
    let delta = match best {
        Some(target) => i32::from(target) - i32::from(d.day),
        None => {
            if is_prev {
                -i32::from(d.day)
            } else {
                i32::from(days - d.day) + 1
            }
        }
    };
    shift_day(d, Some(delta), is_prev)
}

fn nearest_diff_u8(x: i32, values: &[u8], has_last: bool, rv: i32, is_prev: bool) -> Option<i32> {
    if is_prev {
        for &d in values.iter().rev() {
            let v = i32::from(d);
            if v <= x {
                return Some(v - x);
            }
        }
        if has_last {
            return Some(-x);
        }
        return match values.iter().rev().find(|&&c| i32::from(c) <= rv) {
            Some(&c) => Some(i32::from(c) - x - rv),
            None => Some(-rv),
        };
    }
    for &d in values {
        let v = i32::from(d);
        if v <= rv && v >= x {
            return Some(v - x);
        }
    }
    if has_last && rv >= x {
        return Some(rv - x);
    }
    Some(i32::from(*values.first()?) - x + rv)
}

fn nearest_diff_year(x: i32, values: &[i32], is_prev: bool) -> Option<i32> {
    if is_prev {
        return values.iter().rev().find(|&&v| v <= x).map(|&v| v - x);
    }
    values.iter().find(|&&v| v >= x).map(|&v| v - x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_nearest_diffs_for_edge_cases() {
        assert_eq!(nearest_diff_u8(10, &[30], false, 28, true), Some(-28));
        assert_eq!(nearest_diff_u8(15, &[31], false, 28, false), Some(44));
        assert_eq!(nearest_diff_u8(5, &[20], true, 30, true), Some(-5));
        assert_eq!(nearest_diff_u8(20, &[15], true, 28, false), Some(8));
        assert_eq!(nearest_diff_year(2025, &[2020, 2024], false), None);
        assert_eq!(nearest_diff_year(2025, &[2020, 2024], true), Some(-1));
    }
}
