//! Python iterator pyclass yielding `rrule` occurrences.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;

use crate::cal::{MAX_ORDINAL, from_ordinal};
use crate::dt::{DtClasses, WallTime};
use crate::rule::spec::{DtKey, UntilSpec};
use crate::rule::step::{Engine, StepOut};
use crate::stop::{Stop, Watch};

#[derive(Debug)]
struct IterState {
    engine: Engine,
    dt: DtClasses,
    tzinfo: Option<Py<PyAny>>,
    until_py: Option<Py<PyAny>>,
    watch: Watch,
    done: bool,
}

enum UntilCheck<'py> {
    Keep(Option<Bound<'py, PyAny>>),
    Finished,
    Fallback,
}

/// Iterator over occurrences of an `rrule` instance.
#[pyclass(module = "oxiport_dateutil._core")]
#[derive(Debug)]
pub struct Occurrences {
    state: Option<IterState>,
    total: u64,
    finished: bool,
}

impl Occurrences {
    /// Creates a new occurrence iterator from an initialized `Engine`.
    pub fn new(
        engine: Engine,
        dt: DtClasses,
        tzinfo: Option<Py<PyAny>>,
        until_py: Option<Py<PyAny>>,
    ) -> Self {
        Self {
            state: Some(IterState {
                engine,
                dt,
                tzinfo,
                until_py,
                watch: Watch::default(),
                done: false,
            }),
            total: 0,
            finished: false,
        }
    }

    fn mark_stopped(&mut self, finished: bool) {
        if let Some(state) = &mut self.state {
            state.done = true;
        }
        self.finished = finished;
    }

    fn pull_step(&mut self) -> PyResult<StepOut> {
        let Some(state) = &mut self.state else {
            return Ok(StepOut::Finished);
        };
        match state.engine.next_candidate(&mut state.watch) {
            Ok(step) => Ok(step),
            Err(Stop::NotMine) => Ok(StepOut::Fallback),
            Err(Stop::Raised(err)) => Err(err),
        }
    }
}

fn check_until<'py>(
    state: &IterState,
    py: Python<'py>,
    key: DtKey,
    wall: WallTime,
    tz_ref: Option<&Bound<'py, PyAny>>,
) -> PyResult<UntilCheck<'py>> {
    match state.engine.spec.until {
        UntilSpec::None => Ok(UntilCheck::Keep(None)),
        UntilSpec::SameTz(u) => Ok(if key > u {
            UntilCheck::Finished
        } else {
            UntilCheck::Keep(None)
        }),
        UntilSpec::OtherTz => {
            let dt_obj = state.dt.make_datetime(py, wall, tz_ref, 0)?;
            let Some(until_obj) = state.until_py.as_ref().map(|u| u.bind(py)) else {
                return Ok(UntilCheck::Fallback);
            };
            match dt_obj.gt(until_obj) {
                Ok(true) => Ok(UntilCheck::Finished),
                Ok(false) => Ok(UntilCheck::Keep(Some(dt_obj))),
                Err(_) => Ok(UntilCheck::Fallback),
            }
        }
    }
}

fn next_item<'py>(occ: &mut Occurrences, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
    loop {
        let (ord, h, mi, se) = match occ.pull_step()? {
            StepOut::Candidate(o, h, m, s) => (o, h, m, s),
            StepOut::Finished => {
                occ.mark_stopped(true);
                return Ok(None);
            }
            StepOut::Fallback => {
                occ.mark_stopped(false);
                return Ok(None);
            }
        };
        let Some((y, mo, d)) = (ord <= MAX_ORDINAL).then(|| from_ordinal(ord)).flatten() else {
            occ.mark_stopped(false);
            return Ok(None);
        };
        let key = DtKey {
            ord,
            hour: h,
            minute: mi,
            second: se,
            microsecond: 0,
        };
        let wall = WallTime {
            year: y,
            month: mo,
            day: d,
            hour: h,
            minute: mi,
            second: se,
            microsecond: 0,
        };
        let until_out = match &occ.state {
            Some(state) => check_until(
                state,
                py,
                key,
                wall,
                state.tzinfo.as_ref().map(|t| t.bind(py)),
            )?,
            None => return Ok(None),
        };
        let built = match until_out {
            UntilCheck::Keep(obj) => obj,
            UntilCheck::Finished => {
                occ.mark_stopped(true);
                return Ok(None);
            }
            UntilCheck::Fallback => {
                occ.mark_stopped(false);
                return Ok(None);
            }
        };
        let Some(state) = &mut occ.state else {
            return Ok(None);
        };
        if key < state.engine.spec.dtstart {
            continue;
        }
        if let Some(c) = &mut state.engine.count {
            *c -= 1;
            if *c < 0 {
                state.done = true;
                occ.finished = true;
                return Ok(None);
            }
        }
        occ.total += 1;
        let tz_ref = state.tzinfo.as_ref().map(|t| t.bind(py));
        return Ok(Some(match built {
            Some(obj) => obj,
            None => state.dt.make_datetime(py, wall, tz_ref, 0)?,
        }));
    }
}

#[pymethods]
impl Occurrences {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    #[getter]
    fn total(&self) -> u64 {
        self.total
    }

    #[getter]
    fn finished(&self) -> bool {
        self.finished
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        if self.state.as_ref().is_none_or(|s| s.done) {
            return Ok(None);
        }
        if self
            .state
            .as_ref()
            .is_some_and(|s| s.dt.check_module(py, true, true, true, false).is_err())
        {
            self.mark_stopped(false);
            return Ok(None);
        }
        next_item(self, py)
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(state) = &self.state {
            state.dt.traverse(&visit)?;
            if let Some(tz) = &state.tzinfo {
                visit.call(tz)?;
            }
            if let Some(u) = &state.until_py {
                visit.call(u)?;
            }
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.state = None;
    }
}
