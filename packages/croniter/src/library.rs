//! The entry points called by the Python hooks in `oxiport_croniter`.

use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::expand;
use crate::search;
use crate::stop::{Found, Stop, finish};
use crate::watches::Watches;

/// Fast paths and their watched Python bindings.
#[pyclass(module = "oxiport_croniter._core")]
#[derive(Debug)]
pub struct Library(Option<Watches>);

#[pymethods]
impl Library {
    #[new]
    fn new(
        module: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
        dt_mod: &Bound<'_, PyAny>,
        zoneinfo_cls: &Bound<'_, PyAny>,
        tzutc_cls: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self(Some(Watches::new(
            module,
            same,
            dt_mod,
            zoneinfo_cls,
            tzutc_cls,
        )?)))
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Some(watches) = &self.0 {
            watches.traverse(&visit)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.0 = None;
    }

    /// Expands a standard ASCII cron expression without hash or strict options.
    fn expand<'py>(
        &self,
        cls: &Bound<'py, PyAny>,
        expr_format: &Bound<'py, PyAny>,
        hash_id: &Bound<'py, PyAny>,
        second_at_beginning: &Bound<'py, PyAny>,
        from_timestamp: &Bound<'py, PyAny>,
        strict: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        finish(self.watches().and_then(|w| {
            expand::expand(
                w,
                cls,
                expr_format,
                hash_id,
                second_at_beginning,
                from_timestamp,
                strict,
            )
        }))
    }

    /// Computes the next or previous fire time and UNIX timestamp for `_get_next`.
    fn following<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        is_prev: &Bound<'py, PyAny>,
        ret_type: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyTuple>>> {
        finish(
            self.watches()
                .and_then(|w| search::following(w, me, is_prev, ret_type)),
        )
    }

    /// Computes the first matching naive wall time for `_calc_inner`.
    fn search<'py>(
        &self,
        me: &Bound<'py, PyAny>,
        unaware_time: &Bound<'py, PyAny>,
        expanded: &Bound<'py, PyAny>,
        nth_weekday: &Bound<'py, PyAny>,
        is_prev: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        finish(
            self.watches()
                .and_then(|w| search::search(w, me, unaware_time, expanded, nth_weekday, is_prev)),
        )
    }
}

impl Library {
    fn watches(&self) -> Found<&Watches> {
        self.0.as_ref().ok_or(Stop::NotMine)
    }
}
