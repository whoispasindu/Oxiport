//! Python bindings for the `rrule._iter` fast path.

mod advance;
mod extract;
mod iter;
mod masks;
mod spec;
mod step;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::dt::DtClasses;
use crate::guard::Guard;
use crate::rule::extract::extract_rule;
use crate::rule::iter::Occurrences;
use crate::rule::step::Engine;
use crate::stop::{Found, Stop, finish};

const KNOWN_ATTRS: [&str; 26] = [
    "_cache",
    "_cache_complete",
    "_cache_lock",
    "_cache_gen",
    "_len",
    "_dtstart",
    "_tzinfo",
    "_freq",
    "_interval",
    "_count",
    "_original_rule",
    "_until",
    "_wkst",
    "_bysetpos",
    "_bymonth",
    "_byyearday",
    "_byeaster",
    "_bymonthday",
    "_bynmonthday",
    "_byweekno",
    "_byweekday",
    "_bynweekday",
    "_byhour",
    "_byminute",
    "_bysecond",
    "_timeset",
];

#[derive(Debug)]
struct RuleCore {
    guard: Guard,
    dt: DtClasses,
    rrule_cls: Py<PyAny>,
    rrule_mod: Py<PyAny>,
}

/// Fast path for `oxiport_dateutil.rrule.rrule._iter`.
#[pyclass(module = "oxiport_dateutil._core")]
#[derive(Debug)]
pub struct Rules(Option<RuleCore>);

#[pymethods]
impl Rules {
    #[new]
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let rrule_cls = module.getattr("rrule")?;
        let iterinfo_cls = module.getattr("_iterinfo")?;
        let guard = Guard::new(
            same,
            &[
                (
                    module.clone(),
                    &[
                        "datetime",
                        "calendar",
                        "math",
                        "YEARLY",
                        "MONTHLY",
                        "WEEKLY",
                        "DAILY",
                        "HOURLY",
                        "MINUTELY",
                        "SECONDLY",
                        "rrule",
                        "_iterinfo",
                        "M366MASK",
                        "M365MASK",
                        "MDAY366MASK",
                        "MDAY365MASK",
                        "NMDAY366MASK",
                        "NMDAY365MASK",
                        "M366RANGE",
                        "M365RANGE",
                        "WDAYMASK",
                    ],
                ),
                (
                    rrule_cls.clone(),
                    &["_iter", "_iter_python", "_rrule__mod_distance"],
                ),
                (
                    iterinfo_cls,
                    &[
                        "__init__", "rebuild", "ydayset", "mdayset", "wdayset", "ddayset",
                        "htimeset", "mtimeset", "stimeset",
                    ],
                ),
            ],
        )?;
        Ok(Self(Some(RuleCore {
            guard,
            dt: DtClasses::new(py)?,
            rrule_cls: rrule_cls.unbind(),
            rrule_mod: module.clone().unbind(),
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guard.traverse(&visit)?;
            core.dt.traverse(&visit)?;
            visit.call(&core.rrule_cls)?;
            visit.call(&core.rrule_mod)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Creates a native occurrence iterator for `rr`, or returns `None` to fall back to Python.
    fn occurrences(&self, rr: &Bound<'_, PyAny>) -> PyResult<Option<Occurrences>> {
        finish(self.core().and_then(|c| c.occurrences(rr)))
    }
}

impl Rules {
    fn core(&self) -> Found<&RuleCore> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl RuleCore {
    fn check_instance<'py>(&self, rr: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
        if !rr.get_type().is(&self.rrule_cls) {
            return Err(Stop::NotMine);
        }
        let py = rr.py();
        self.guard.check(py)?;
        self.dt.check_module(py, true, true, true, false)?;
        let dict_obj = rr.getattr(intern!(py, "__dict__"))?;
        let dict = dict_obj.cast_exact::<PyDict>().map_err(|_| Stop::NotMine)?;
        for (k, _) in dict.iter() {
            let ks = k.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
            let name = ks.to_cow().map_err(|_| Stop::NotMine)?;
            if !KNOWN_ATTRS.contains(&name.as_ref()) {
                return Err(Stop::NotMine);
            }
        }
        Ok(dict.clone())
    }

    fn occurrences(&self, rr: &Bound<'_, PyAny>) -> Found<Occurrences> {
        let py = rr.py();
        let dict = self.check_instance(rr)?;
        let ext = extract_rule(py, &self.dt, self.rrule_mod.bind(py), &dict)?;
        let engine = Engine::new(ext.spec, ext.start, ext.start_wd).ok_or(Stop::NotMine)?;
        Ok(Occurrences::new(
            engine,
            self.dt.clone_ref(py),
            ext.tzinfo,
            ext.until_py,
        ))
    }
}
