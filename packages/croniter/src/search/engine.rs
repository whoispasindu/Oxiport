//! Search loop driver and day-of-month/day-of-week union selection.

use pyo3::prelude::*;

use crate::clock::WallTime;
use crate::search::procs::{ProcStep, advance_once};
use crate::search::spec::{DayField, Schedule, SmallField};
use crate::stop::{Found, Stop, Watch};

const INLINE_STEPS: usize = 256;

#[derive(Debug)]
enum RunState {
    Matched(WallTime),
    Exhausted,
    BudgetHit(WallTime),
}

/// Computes the initial local wall time before entering the search loop.
pub fn initial_wall(now: WallTime, usec: u32, has_second: bool, is_prev: bool) -> Option<WallTime> {
    let mut wall = if is_prev {
        if usec == 0 { now.add_seconds(-1)? } else { now }
    } else if has_second {
        now.add_seconds(1)?
    } else {
        now.add_minutes(1)?
    };
    if !has_second {
        wall.second = 0;
    }
    Some(wall)
}

/// Runs the search loop, detaching the GIL only if the short inline budget is exceeded.
pub fn find_match(
    py: Python<'_>,
    schedule: &Schedule,
    start: WallTime,
    is_prev: bool,
    max_years: i32,
) -> Found<Option<WallTime>> {
    let current_year = start.year;
    match search_inline(
        schedule,
        start,
        current_year,
        is_prev,
        max_years,
        INLINE_STEPS,
    ) {
        RunState::Matched(found) => Ok(Some(found)),
        RunState::Exhausted => Ok(None),
        RunState::BudgetHit(cur) => {
            py.detach(|| search_detached(schedule, cur, current_year, is_prev, max_years))
        }
    }
}

/// Searches both day-of-month and day-of-week halves when union semantics apply.
pub fn find_next_wall(
    py: Python<'_>,
    schedule: &Schedule,
    start: WallTime,
    is_prev: bool,
    max_years: i32,
    union: bool,
) -> Found<Option<(WallTime, Option<WallTime>)>> {
    if !union {
        return Ok(find_match(py, schedule, start, is_prev, max_years)?.map(|w| (w, None)));
    }
    let mut dom_only = schedule.clone();
    dom_only.dow = SmallField::Any;
    let t1 = find_match(py, &dom_only, start, is_prev, max_years)?;
    let mut dow_only = schedule.clone();
    dow_only.day = DayField::Any;
    let t2 = find_match(py, &dow_only, start, is_prev, max_years)?;
    Ok(match (t1, t2) {
        (None, None) => None,
        (Some(a), None) => Some((a, None)),
        (None, Some(b)) => Some((b, None)),
        (Some(a), Some(b)) => {
            let pick_a = if is_prev { a > b } else { a < b };
            if pick_a {
                Some((a, Some(b)))
            } else {
                Some((b, Some(a)))
            }
        }
    })
}

fn search_inline(
    schedule: &Schedule,
    mut wall: WallTime,
    current_year: i32,
    is_prev: bool,
    max_years: i32,
    budget: usize,
) -> RunState {
    let mut steps = 0;
    while (wall.year - current_year).abs() <= max_years {
        if steps >= budget {
            return RunState::BudgetHit(wall);
        }
        steps += 1;
        match advance_once(schedule, wall, is_prev) {
            ProcStep::Unchanged => {
                if !schedule.has_second() {
                    wall.second = 0;
                }
                return RunState::Matched(wall);
            }
            ProcStep::Changed(next) => wall = next,
            ProcStep::Exhausted => return RunState::Exhausted,
        }
    }
    RunState::Exhausted
}

fn search_detached(
    schedule: &Schedule,
    mut wall: WallTime,
    current_year: i32,
    is_prev: bool,
    max_years: i32,
) -> Found<Option<WallTime>> {
    let mut watch = Watch::default();
    while (wall.year - current_year).abs() <= max_years {
        watch.step().map_err(Stop::Raised)?;
        match advance_once(schedule, wall, is_prev) {
            ProcStep::Unchanged => {
                if !schedule.has_second() {
                    wall.second = 0;
                }
                return Ok(Some(wall));
            }
            ProcStep::Changed(next) => wall = next,
            ProcStep::Exhausted => return Ok(None),
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small<const N: usize>(vals: &[u8]) -> SmallField<N> {
        let mut items = [0u8; N];
        for (dst, &src) in items.iter_mut().zip(vals.iter()) {
            *dst = src;
        }
        SmallField::Values {
            items,
            len: vals.len(),
        }
    }

    #[test]
    fn searches_forward_and_backward_schedules() {
        let sched = Schedule {
            minute: small(&[0, 15, 30, 45]),
            hour: SmallField::Any,
            day: DayField::Any,
            month: SmallField::Any,
            dow: SmallField::Any,
            second: None,
            year: None,
            day_first_star: true,
            dow_first_star: true,
            nth_weekday: [0; 7],
            has_nth: false,
            nearest_weekday: 0,
        };
        let start = WallTime {
            year: 2024,
            month: 1,
            day: 15,
            hour: 10,
            minute: 30,
            second: 0,
        };
        let next_s = initial_wall(start, 0, false, false);
        assert!(next_s.is_some());
        if let Some(s) = next_s {
            let got = search_inline(&sched, s, s.year, false, 50, INLINE_STEPS);
            assert!(matches!(
                got,
                RunState::Matched(WallTime {
                    hour: 10,
                    minute: 45,
                    ..
                })
            ));
        }
        let prev_s = initial_wall(start, 0, false, true);
        assert!(prev_s.is_some());
        if let Some(s) = prev_s {
            let got = search_inline(&sched, s, s.year, true, 50, INLINE_STEPS);
            assert!(matches!(
                got,
                RunState::Matched(WallTime {
                    hour: 10,
                    minute: 15,
                    ..
                })
            ));
        }
    }
}
