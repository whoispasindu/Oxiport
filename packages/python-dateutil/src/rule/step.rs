//! Core recurrence engine producing candidate occurrences period by period.

use std::collections::VecDeque;

use crate::cal::{MAX_ORDINAL, to_ordinal};
use crate::dt::WallTime;
use crate::rule::advance::advance_period;
use crate::rule::masks::YearMasks;
use crate::rule::spec::{Freq, RuleSpec};
use crate::stop::{Found, Watch};

/// Outcome of requesting the next candidate occurrence from `Engine`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOut {
    Candidate(i32, u8, u8, u8),
    Finished,
    Fallback,
}

/// Stateful recurrence generator over pure calendar integers.
#[derive(Debug)]
pub struct Engine {
    pub spec: RuleSpec,
    pub masks: YearMasks,
    pub year: i32,
    pub month: u8,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub weekday: i32,
    pub timeset: Vec<(u8, u8, u8)>,
    pending: VecDeque<(i32, u8, u8, u8)>,
    started: bool,
    pub filtered: bool,
    pub count: Option<i64>,
}

/// Builds the sorted time-of-day set for `freq` at `(hour, minute, second)`.
pub fn make_timeset(
    spec: &RuleSpec,
    hour: i32,
    minute: i32,
    second: i32,
) -> Option<Vec<(u8, u8, u8)>> {
    let h = u8::try_from(hour).ok()?;
    let m = u8::try_from(minute).ok()?;
    let s = u8::try_from(second).ok()?;
    match spec.freq {
        Freq::Hourly => {
            let mins = spec.byminute.as_ref()?;
            let secs = spec.bysecond.as_ref()?;
            let mut out = Vec::with_capacity(mins.len() * secs.len());
            for &mi in mins {
                for &se in secs {
                    out.push((h, mi, se));
                }
            }
            Some(out)
        }
        Freq::Minutely => {
            let secs = spec.bysecond.as_ref()?;
            Some(secs.iter().map(|&se| (h, m, se)).collect())
        }
        Freq::Secondly => Some(vec![(h, m, s)]),
        _ => Some(spec.base_timeset.clone()),
    }
}

fn initial_timeset(spec: &RuleSpec, start: WallTime) -> Option<Vec<(u8, u8, u8)>> {
    if spec.freq < Freq::Hourly {
        return Some(spec.base_timeset.clone());
    }
    let bad_h = spec
        .byhour
        .as_ref()
        .is_some_and(|v| !v.is_empty() && !v.contains(&start.hour));
    let bad_m = spec.freq >= Freq::Minutely
        && spec
            .byminute
            .as_ref()
            .is_some_and(|v| !v.is_empty() && !v.contains(&start.minute));
    let bad_s = spec.freq >= Freq::Secondly
        && spec
            .bysecond
            .as_ref()
            .is_some_and(|v| !v.is_empty() && !v.contains(&start.second));
    if bad_h || bad_m || bad_s {
        return Some(Vec::new());
    }
    make_timeset(
        spec,
        i32::from(start.hour),
        i32::from(start.minute),
        i32::from(start.second),
    )
}

impl Engine {
    /// Initializes an `Engine` at `start`.
    pub fn new(spec: RuleSpec, start: WallTime, weekday: u8) -> Option<Self> {
        let mut masks = YearMasks::default();
        masks.rebuild(&spec, start.year, start.month)?;
        let timeset = initial_timeset(&spec, start)?;
        let count = spec.count;
        Some(Self {
            spec,
            masks,
            year: start.year,
            month: start.month,
            day: i32::from(start.day),
            hour: i32::from(start.hour),
            minute: i32::from(start.minute),
            second: i32::from(start.second),
            weekday: i32::from(weekday),
            timeset,
            pending: VecDeque::new(),
            started: false,
            filtered: false,
            count,
        })
    }

    fn dayset_range(&self) -> Option<(i32, i32)> {
        match self.spec.freq {
            Freq::Yearly => Some((0, self.masks.yearlen)),
            Freq::Monthly => {
                let mu = usize::from(self.month);
                Some((*self.masks.mrange.get(mu - 1)?, *self.masks.mrange.get(mu)?))
            }
            Freq::Weekly => {
                let d = u8::try_from(self.day).ok()?;
                let start = to_ordinal(self.year, self.month, d)? - self.masks.yearordinal;
                let mut i = start;
                for _ in 0..7 {
                    i += 1;
                    if self.masks.wdaymask(i) == self.spec.wkst {
                        break;
                    }
                }
                Some((start, i))
            }
            _ => {
                let d = u8::try_from(self.day).ok()?;
                let i = to_ordinal(self.year, self.month, d)? - self.masks.yearordinal;
                Some((i, i + 1))
            }
        }
    }

    fn is_day_filtered(&self, i: i32) -> bool {
        let s = &self.spec;
        let m = &self.masks;
        if !s.bymonth.is_empty() && !s.bymonth.contains(&m.mmask(i)) {
            return true;
        }
        if let Some(wno) = &m.wnomask
            && !usize::try_from(i)
                .ok()
                .and_then(|u| wno.get(u))
                .copied()
                .unwrap_or(false)
        {
            return true;
        }
        if !s.byweekday.is_empty() && !s.byweekday.contains(&m.wdaymask(i)) {
            return true;
        }
        if let Some(nw) = &m.nwdaymask
            && !usize::try_from(i)
                .ok()
                .and_then(|u| nw.get(u))
                .copied()
                .unwrap_or(false)
        {
            return true;
        }
        if let Some(em) = &m.eastermask
            && !usize::try_from(i)
                .ok()
                .and_then(|u| em.get(u))
                .copied()
                .unwrap_or(false)
        {
            return true;
        }
        if (!s.bymonthday.is_empty() || !s.bynmonthday.is_empty())
            && !s.bymonthday.contains(&m.mdaymask(i))
            && !s.bynmonthday.contains(&m.nmdaymask(i))
        {
            return true;
        }
        if !s.byyearday.is_empty() {
            let matched = if i < m.yearlen {
                s.byyearday.contains(&(i + 1)) || s.byyearday.contains(&(-m.yearlen + i))
            } else {
                s.byyearday.contains(&(i + 1 - m.yearlen))
                    || s.byyearday.contains(&(-m.nextyearlen + i - m.yearlen))
            };
            if !matched {
                return true;
            }
        }
        false
    }

    fn fill_bysetpos(&mut self, valid_days: &[i32]) -> Option<()> {
        let tlen = i32::try_from(self.timeset.len()).ok()?;
        let dlen = i32::try_from(valid_days.len()).ok()?;
        let mut poslist: Vec<(i32, u8, u8, u8)> = Vec::new();
        for &pos in &self.spec.bysetpos {
            let (daypos, timepos) = if pos < 0 {
                (pos.div_euclid(tlen), pos.rem_euclid(tlen))
            } else {
                ((pos - 1).div_euclid(tlen), (pos - 1).rem_euclid(tlen))
            };
            let didx = if daypos < 0 { dlen + daypos } else { daypos };
            if didx < 0 || didx >= dlen {
                continue;
            }
            let day_i = *valid_days.get(usize::try_from(didx).ok()?)?;
            let &(h, mi, se) = self.timeset.get(usize::try_from(timepos).ok()?)?;
            let ord = self.masks.yearordinal + day_i;
            if ord > MAX_ORDINAL {
                return None;
            }
            let item = (ord, h, mi, se);
            if !poslist.contains(&item) {
                poslist.push(item);
            }
        }
        poslist.sort_unstable();
        self.pending.extend(poslist);
        Some(())
    }

    fn fill_period(&mut self) -> Option<()> {
        let (start, end) = self.dayset_range()?;
        self.filtered = false;
        let mut valid_days = Vec::new();
        for i in start..end {
            if self.is_day_filtered(i) {
                self.filtered = true;
            } else {
                valid_days.push(i);
            }
        }
        if !self.spec.bysetpos.is_empty() && !self.timeset.is_empty() {
            return self.fill_bysetpos(&valid_days);
        }
        for day_i in valid_days {
            let ord = self.masks.yearordinal + day_i;
            for &(h, mi, se) in &self.timeset {
                self.pending.push_back((ord, h, mi, se));
            }
        }
        Some(())
    }

    /// Returns the next candidate occurrence, `Finished`, or `Fallback`.
    pub fn next_candidate(&mut self, watch: &mut Watch) -> Found<StepOut> {
        loop {
            if let Some((ord, h, mi, se)) = self.pending.pop_front() {
                return Ok(StepOut::Candidate(ord, h, mi, se));
            }
            watch.step()?;
            if self.started {
                match advance_period(self, watch)? {
                    StepOut::Finished => return Ok(StepOut::Finished),
                    StepOut::Fallback => return Ok(StepOut::Fallback),
                    StepOut::Candidate(..) => {}
                }
            }
            self.started = true;
            if self.fill_period().is_none() {
                return Ok(StepOut::Fallback);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Engine, StepOut};
    use crate::cal::{from_ordinal, to_ordinal, weekday_from_ordinal};
    use crate::dt::WallTime;
    use crate::rule::spec::{DtKey, Freq, RuleSpec, UntilSpec};
    use crate::stop::Watch;

    #[test]
    fn monthly_last_friday() {
        let ord = to_ordinal(2024, 1, 1).unwrap_or(1);
        let wd = weekday_from_ordinal(ord);
        let spec = RuleSpec {
            freq: Freq::Monthly,
            interval: 1,
            wkst: 0,
            dtstart: DtKey {
                ord,
                hour: 9,
                minute: 0,
                second: 0,
                microsecond: 0,
            },
            count: Some(3),
            until: UntilSpec::None,
            bymonth: vec![],
            byweekno: vec![],
            byyearday: vec![],
            byweekday: vec![],
            bynweekday: vec![(4, -1)],
            byeaster: vec![],
            bymonthday: vec![],
            bynmonthday: vec![],
            bysetpos: vec![],
            byhour: Some(vec![9]),
            byminute: Some(vec![0]),
            bysecond: Some(vec![0]),
            base_timeset: vec![(9, 0, 0)],
        };
        let start = WallTime {
            year: 2024,
            month: 1,
            day: 1,
            hour: 9,
            minute: 0,
            second: 0,
            microsecond: 0,
        };
        let Some(mut eng) = Engine::new(spec, start, wd) else {
            return;
        };
        let mut watch = Watch::default();
        let mut got = Vec::new();
        for _ in 0..3 {
            if let Ok(StepOut::Candidate(o, _, _, _)) = eng.next_candidate(&mut watch) {
                got.push(from_ordinal(o));
            }
        }
        assert_eq!(
            got,
            vec![
                Some((2024, 1, 26)),
                Some((2024, 2, 23)),
                Some((2024, 3, 29))
            ]
        );
    }
}
