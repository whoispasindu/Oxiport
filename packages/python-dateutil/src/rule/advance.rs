//! Frequency-stepping helpers for the `rrule` recurrence engine.

use crate::cal::{MAX_YEAR, days_in_month};
use crate::rule::spec::Freq;
use crate::rule::step::{Engine, StepOut, make_timeset};
use crate::stop::{Found, Watch};

fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.abs()
}

fn mod_distance(mut value: i32, interval: i32, byxxx: &[u8], base: i32) -> Option<(i32, i32)> {
    let mut acc = 0i32;
    for _ in 0..base {
        let sum = value.checked_add(interval)?;
        acc = acc.checked_add(sum.div_euclid(base))?;
        value = sum.rem_euclid(base);
        if byxxx.contains(&(value as u8)) {
            return Some((acc, value));
        }
    }
    None
}

fn step_unit(val: i32, interval: i32, by: &Option<Vec<u8>>, base: i32) -> Option<(i32, i32)> {
    match by {
        Some(list) if !list.is_empty() => mod_distance(val, interval, list, base),
        _ => {
            let sum = val + interval;
            Some((sum.div_euclid(base), sum.rem_euclid(base)))
        }
    }
}

fn by_matches(by: &Option<Vec<u8>>, val: i32) -> bool {
    by.as_ref()
        .is_none_or(|v| v.is_empty() || v.contains(&(val as u8)))
}

fn advance_hourly(eng: &mut Engine) -> Option<bool> {
    let interval = eng.spec.interval;
    if eng.filtered {
        eng.hour += ((23 - eng.hour).div_euclid(interval)) * interval;
    }
    let (ndays, next_h) = step_unit(eng.hour, interval, &eng.spec.byhour, 24)?;
    eng.hour = next_h;
    let mut fixday = false;
    if ndays != 0 {
        eng.day += ndays;
        fixday = true;
    }
    eng.timeset = make_timeset(&eng.spec, eng.hour, eng.minute, eng.second)?;
    Some(fixday)
}

fn advance_minutely(eng: &mut Engine, watch: &mut Watch) -> Found<Option<bool>> {
    let interval = eng.spec.interval;
    if eng.filtered {
        let rem = 1439 - (eng.hour * 60 + eng.minute);
        eng.minute += (rem.div_euclid(interval)) * interval;
    }
    let rep = 1440 / gcd(interval, 1440);
    let mut fixday = false;
    let mut valid = false;
    for _ in 0..rep {
        watch.step()?;
        let Some((nhours, next_min)) = step_unit(eng.minute, interval, &eng.spec.byminute, 60)
        else {
            return Ok(None);
        };
        eng.minute = next_min;
        let hsum = eng.hour + nhours;
        let div = hsum.div_euclid(24);
        eng.hour = hsum.rem_euclid(24);
        if div != 0 {
            eng.day += div;
            fixday = true;
            eng.filtered = false;
        }
        if by_matches(&eng.spec.byhour, eng.hour) {
            valid = true;
            break;
        }
    }
    if !valid {
        return Ok(None);
    }
    let Some(ts) = make_timeset(&eng.spec, eng.hour, eng.minute, eng.second) else {
        return Ok(None);
    };
    eng.timeset = ts;
    Ok(Some(fixday))
}

fn advance_secondly(eng: &mut Engine, watch: &mut Watch) -> Found<Option<bool>> {
    let interval = eng.spec.interval;
    if eng.filtered {
        let rem = 86_399 - (eng.hour * 3600 + eng.minute * 60 + eng.second);
        eng.second += (rem.div_euclid(interval)) * interval;
    }
    let rep = 86_400 / gcd(interval, 86_400);
    let mut fixday = false;
    let mut valid = false;
    for _ in 0..rep {
        watch.step()?;
        let Some((nmins, next_sec)) = step_unit(eng.second, interval, &eng.spec.bysecond, 60)
        else {
            return Ok(None);
        };
        eng.second = next_sec;
        let msum = eng.minute + nmins;
        let mdiv = msum.div_euclid(60);
        eng.minute = msum.rem_euclid(60);
        if mdiv != 0 {
            let hsum = eng.hour + mdiv;
            let hdiv = hsum.div_euclid(24);
            eng.hour = hsum.rem_euclid(24);
            if hdiv != 0 {
                eng.day += hdiv;
                fixday = true;
            }
        }
        if by_matches(&eng.spec.byhour, eng.hour)
            && by_matches(&eng.spec.byminute, eng.minute)
            && by_matches(&eng.spec.bysecond, eng.second)
        {
            valid = true;
            break;
        }
    }
    if !valid {
        return Ok(None);
    }
    eng.timeset = vec![(eng.hour as u8, eng.minute as u8, eng.second as u8)];
    Ok(Some(fixday))
}

fn fix_day(eng: &mut Engine) -> StepOut {
    if eng.day <= 28 {
        return StepOut::Candidate(0, 0, 0, 0);
    }
    let mut dim = i32::from(days_in_month(eng.year, eng.month));
    if eng.day > dim {
        while eng.day > dim {
            eng.day -= dim;
            eng.month += 1;
            if eng.month == 13 {
                eng.month = 1;
                eng.year += 1;
                if eng.year > MAX_YEAR {
                    return StepOut::Finished;
                }
            }
            dim = i32::from(days_in_month(eng.year, eng.month));
        }
        if eng.masks.rebuild(&eng.spec, eng.year, eng.month).is_none() {
            return StepOut::Fallback;
        }
    }
    StepOut::Candidate(0, 0, 0, 0)
}

fn advance_date_period(eng: &mut Engine) -> Option<StepOut> {
    let interval = eng.spec.interval;
    match eng.spec.freq {
        Freq::Yearly => {
            eng.year += interval;
            if eng.year > MAX_YEAR {
                return Some(StepOut::Finished);
            }
            if eng.masks.rebuild(&eng.spec, eng.year, eng.month).is_none() {
                return Some(StepOut::Fallback);
            }
            Some(StepOut::Candidate(0, 0, 0, 0))
        }
        Freq::Monthly => {
            let mut m = i32::from(eng.month) + interval;
            if m > 12 {
                let mut div = m / 12;
                m %= 12;
                if m == 0 {
                    m = 12;
                    div -= 1;
                }
                eng.year += div;
                if eng.year > MAX_YEAR {
                    return Some(StepOut::Finished);
                }
            }
            eng.month = m as u8;
            if eng.masks.rebuild(&eng.spec, eng.year, eng.month).is_none() {
                return Some(StepOut::Fallback);
            }
            Some(StepOut::Candidate(0, 0, 0, 0))
        }
        _ => None,
    }
}

/// Advances the recurrence engine to its next frequency period.
pub fn advance_period(eng: &mut Engine, watch: &mut Watch) -> Found<StepOut> {
    if let Some(done) = advance_date_period(eng) {
        return Ok(done);
    }
    let interval = eng.spec.interval;
    let fixday = match eng.spec.freq {
        Freq::Weekly => {
            if eng.spec.wkst > eng.weekday {
                eng.day += -(eng.weekday + 1 + (6 - eng.spec.wkst)) + interval * 7;
            } else {
                eng.day += -(eng.weekday - eng.spec.wkst) + interval * 7;
            }
            eng.weekday = eng.spec.wkst;
            true
        }
        Freq::Daily => {
            eng.day += interval;
            true
        }
        Freq::Hourly => match advance_hourly(eng) {
            Some(fd) => fd,
            None => return Ok(StepOut::Fallback),
        },
        Freq::Minutely => match advance_minutely(eng, watch)? {
            Some(fd) => fd,
            None => return Ok(StepOut::Fallback),
        },
        Freq::Secondly => match advance_secondly(eng, watch)? {
            Some(fd) => fd,
            None => return Ok(StepOut::Fallback),
        },
        _ => false,
    };
    Ok(if fixday {
        fix_day(eng)
    } else {
        StepOut::Candidate(0, 0, 0, 0)
    })
}
