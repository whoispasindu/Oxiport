//! Python bindings for the `parser.parse` fast path.

mod check;
mod engine;
mod lex;
mod numeric;
mod parsed;
mod words;
mod ymd;

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::dt::{DtClasses, exact_ascii};
use crate::guard::Guard;
use crate::parse::check::{build_guard, check_info_tables, read_info_scalars, read_opts};
use crate::parse::engine::parse_str;
use crate::parse::parsed::{Parsed, build_naive};
use crate::stop::{Found, Stop, finish};

const MAX_TIMESTR_LEN: usize = 1000;

#[derive(Debug)]
struct ParseCore {
    guard: Guard,
    dt: DtClasses,
    parser_cls: Py<PyAny>,
    parserinfo_cls: Py<PyAny>,
    result_cls: Py<PyAny>,
    allocate: Py<PyAny>,
    default_dicts: [Py<PyAny>; 7],
    default_utczone: Py<PyAny>,
}

/// Fast path for `oxiport_dateutil.parser._parser.parser.parse`.
#[pyclass(module = "oxiport_dateutil._core")]
#[derive(Debug)]
pub struct Parsing(Option<ParseCore>);

#[pymethods]
impl Parsing {
    #[new]
    fn new(module: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = module.py();
        let parser_cls = module.getattr("parser")?;
        let parserinfo_cls = module.getattr("parserinfo")?;
        let result_cls = parser_cls.getattr("_result")?;
        let guard = build_guard(module, same)?;
        let fresh = parserinfo_cls.call0()?;
        let default_dicts = [
            fresh.getattr("_jump")?.unbind(),
            fresh.getattr("_weekdays")?.unbind(),
            fresh.getattr("_months")?.unbind(),
            fresh.getattr("_hms")?.unbind(),
            fresh.getattr("_ampm")?.unbind(),
            fresh.getattr("_utczone")?.unbind(),
            fresh.getattr("_pertain")?.unbind(),
        ];
        let default_utczone = parserinfo_cls
            .getattr("UTCZONE")?
            .call_method0("copy")?
            .unbind();
        let allocate = py
            .import("builtins")?
            .getattr("object")?
            .getattr("__new__")?
            .unbind();
        Ok(Self(Some(ParseCore {
            guard,
            dt: DtClasses::new(py)?,
            parser_cls: parser_cls.unbind(),
            parserinfo_cls: parserinfo_cls.unbind(),
            result_cls: result_cls.unbind(),
            allocate,
            default_dicts,
            default_utczone,
        })))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(core) = &self.0 {
            core.guard.traverse(&visit)?;
            core.dt.traverse(&visit)?;
            visit.call(&core.parser_cls)?;
            visit.call(&core.parserinfo_cls)?;
            visit.call(&core.result_cls)?;
            visit.call(&core.allocate)?;
            visit.call(&core.default_utczone)?;
            for d in &core.default_dicts {
                visit.call(d)?;
            }
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Runs `_parse` and `_build_naive` in Rust, returning `(ret, res, skipped_tokens)`.
    fn parse<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        timestr: &Bound<'py, PyAny>,
        default: &Bound<'py, PyAny>,
        kwargs: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        finish(
            self.core()
                .and_then(|c| c.parse(me, timestr, default, kwargs)),
        )
    }
}

impl Parsing {
    fn core(&self) -> Found<&ParseCore> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}

impl ParseCore {
    fn check_info(&self, me: &Bound<'_, PyAny>) -> Found<(bool, bool, i32, i32)> {
        if !me.get_type().is(&self.parser_cls) {
            return Err(Stop::NotMine);
        }
        let py = me.py();
        self.guard.check(py)?;
        self.dt.check_module(py, true, false, false, false)?;
        let me_dict_obj = me.getattr(intern!(py, "__dict__"))?;
        let me_dict = me_dict_obj
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?;
        if me_dict.len() != 1 {
            return Err(Stop::NotMine);
        }
        let info = me_dict
            .get_item(intern!(py, "info"))?
            .ok_or(Stop::NotMine)?;
        if !info.get_type().is(&self.parserinfo_cls) {
            return Err(Stop::NotMine);
        }
        let info_dict_obj = info.getattr(intern!(py, "__dict__"))?;
        let info_dict = info_dict_obj
            .cast_exact::<PyDict>()
            .map_err(|_| Stop::NotMine)?;
        if info_dict.len() != 11 {
            return Err(Stop::NotMine);
        }
        check_info_tables(
            py,
            &self.parserinfo_cls,
            info_dict,
            &self.default_dicts,
            &self.default_utczone,
        )?;
        read_info_scalars(py, info_dict)
    }

    fn build_result<'py>(&self, py: Python<'py>, res: &Parsed) -> PyResult<Bound<'py, PyAny>> {
        let obj = self.allocate.bind(py).call1((&self.result_cls,))?;
        obj.setattr(intern!(py, "year"), res.year)?;
        obj.setattr(intern!(py, "month"), res.month)?;
        obj.setattr(intern!(py, "day"), res.day)?;
        obj.setattr(intern!(py, "weekday"), res.weekday)?;
        obj.setattr(intern!(py, "hour"), res.hour)?;
        obj.setattr(intern!(py, "minute"), res.minute)?;
        obj.setattr(intern!(py, "second"), res.second)?;
        obj.setattr(intern!(py, "microsecond"), res.microsecond)?;
        obj.setattr(intern!(py, "tzname"), res.tzname.as_deref())?;
        obj.setattr(intern!(py, "tzoffset"), res.tzoffset)?;
        obj.setattr(intern!(py, "ampm"), res.ampm)?;
        obj.setattr(intern!(py, "any_unused_tokens"), py.None())?;
        obj.setattr(intern!(py, "century_specified"), res.century_specified)?;
        Ok(obj)
    }

    fn parse<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        timestr: &Bound<'py, PyAny>,
        default: &Bound<'py, PyAny>,
        kwargs: &Bound<'py, PyAny>,
    ) -> Found<Bound<'py, PyTuple>> {
        let scalars = self.check_info(me)?;
        let text = exact_ascii(timestr)?;
        if text.len() >= MAX_TIMESTR_LEN || text.as_bytes().contains(&0) {
            return Err(Stop::NotMine);
        }
        let default_parts = self.dt.read_datetime(default)?;
        let opts = read_opts(kwargs, scalars)?;
        let (parsed, skipped) = parse_str(&text, opts).ok_or(Stop::NotMine)?;
        let (wall, fold) =
            build_naive(&parsed, default_parts.wall, default_parts.fold).ok_or(Stop::NotMine)?;
        let py = me.py();
        let ret = self
            .dt
            .make_datetime(py, wall, default_parts.tzinfo.as_ref(), fold)?;
        let res_obj = self.build_result(py, &parsed)?;
        let skipped_obj = match skipped {
            Some(items) => PyTuple::new(py, items)?.into_any(),
            None => py.None().into_bound(py),
        };
        Ok(PyTuple::new(py, [ret, res_obj, skipped_obj])?)
    }
}
