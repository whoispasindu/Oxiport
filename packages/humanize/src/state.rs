//! What Python calls, and what the Rust code remembers between calls.

use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyAny, PyDict};

use crate::bytes::Bases;
use crate::calendar::Clock;
use crate::counting::Names;
use crate::moment::Manner;
use crate::parts::Choice;
use crate::science::Scale;
use crate::stop::{Answer, Outcome, answer};
use crate::tongue::{Place, Untranslated};
use crate::{bytes, commas, counting, fraction, moment, parts, science};

type Text<'py> = Bound<'py, pyo3::types::PyString>;

/// The functions of the library. Each returns `None` if the original Python code has to do the work.
#[pyclass(frozen, module = "oxiport_humanize._core")]
pub struct Humanizer {
    is_paused: AtomicBool,
    names: Py<PyDict>,
    untranslated: Untranslated,
    clock: PyOnceLock<Clock>,
    bases: Bases,
    scale: Scale,
}

impl Humanizer {
    fn clock(&self, py: Python<'_>) -> PyResult<&Clock> {
        self.clock.get_or_try_init(py, || Clock::load(py))
    }

    fn run<'py>(
        &self,
        py: Python<'py>,
        work: impl FnOnce(&Place<'py>) -> Outcome<Text<'py>>,
    ) -> Answer<'py> {
        if self.is_paused.load(Ordering::Relaxed) {
            return Ok(None);
        }
        answer(Place::find(self.names.bind(py), &self.untranslated).and_then(|place| work(&place)))
    }
}

#[pymethods]
impl Humanizer {
    /// Takes the contents of the module `i18n`, its object without translations and the class of the others.
    #[new]
    fn new(
        names: Bound<'_, PyDict>,
        untranslated: &Bound<'_, PyAny>,
        plain_type: Py<PyAny>,
    ) -> PyResult<Self> {
        let py = names.py();
        Ok(Self {
            is_paused: AtomicBool::new(false),
            untranslated: Untranslated::new(untranslated, plain_type)?,
            clock: PyOnceLock::new(),
            bases: Bases::new(py)?,
            scale: Scale::new(py)?,
            names: names.unbind(),
        })
    }

    /// Leaves everything to Python from now on, or stops doing so.
    fn pause(&self, is_paused: bool) {
        self.is_paused.store(is_paused, Ordering::Relaxed);
    }

    fn naturalsize<'py>(
        &self,
        py: Python<'py>,
        value: Bound<'py, PyAny>,
        binary: Bound<'py, PyAny>,
        gnu: Bound<'py, PyAny>,
        format: Bound<'py, PyAny>,
        suffixes: Bound<'py, PyDict>,
    ) -> Answer<'py> {
        let request = bytes::Request {
            value,
            binary,
            gnu,
            format,
            suffixes,
        };
        self.run(py, |place| bytes::describe(&request, &self.bases, place))
    }

    fn intcomma<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        ndigits: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| commas::separate(value, ndigits, place))
    }

    fn intword<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        format: &Bound<'py, PyAny>,
        powers: Bound<'py, pyo3::types::PyList>,
        words: Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| {
            counting::name(value, format, &Names { powers, words }, place)
        })
    }

    fn apnumber<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        words: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| counting::spell(value, words, &place.tongue))
    }

    fn ordinal<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        gender: &Bound<'py, PyAny>,
        suffixes: &Bound<'py, PyDict>,
    ) -> Answer<'py> {
        self.run(py, |place| {
            counting::rank(value, gender, suffixes, &place.tongue)
        })
    }

    fn fractional<'py>(&self, value: &Bound<'py, PyAny>) -> Answer<'py> {
        if self.is_paused.load(Ordering::Relaxed) {
            Ok(None)
        } else {
            answer(fraction::split(value))
        }
    }

    fn scientific<'py>(
        &self,
        value: &Bound<'py, PyAny>,
        precision: &Bound<'py, PyAny>,
        raised: &Bound<'py, PyDict>,
    ) -> Answer<'py> {
        if self.is_paused.load(Ordering::Relaxed) {
            return Ok(None);
        }
        answer(science::raise(value, precision, raised))
    }

    fn metric<'py>(
        &self,
        value: &Bound<'py, PyAny>,
        unit: &Bound<'py, PyAny>,
        precision: &Bound<'py, PyAny>,
        raised: &Bound<'py, PyDict>,
    ) -> Answer<'py> {
        if self.is_paused.load(Ordering::Relaxed) {
            return Ok(None);
        }
        answer(science::prefixed(
            value,
            unit,
            precision,
            &self.scale,
            raised,
        ))
    }

    fn naturaldelta<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        months: &Bound<'py, PyAny>,
        minimum_unit: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| {
            moment::length(
                value,
                &Manner::read(months, minimum_unit)?,
                self.clock(py)?,
                place,
            )
        })
    }

    fn naturaltime<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        future: &Bound<'py, PyAny>,
        months: &Bound<'py, PyAny>,
        minimum_unit: &Bound<'py, PyAny>,
        when: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| {
            moment::distance(
                value,
                future,
                when,
                &Manner::read(months, minimum_unit)?,
                self.clock(py)?,
                place,
            )
        })
    }

    fn naturalday<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        format: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| {
            self.clock(py)?.name(value, Some(format), &place.tongue)
        })
    }

    fn naturaldate<'py>(&self, py: Python<'py>, value: &Bound<'py, PyAny>) -> Answer<'py> {
        self.run(py, |place| self.clock(py)?.name(value, None, &place.tongue))
    }

    fn precisedelta<'py>(
        &self,
        py: Python<'py>,
        value: &Bound<'py, PyAny>,
        minimum_unit: &Bound<'py, PyAny>,
        suppress: &Bound<'py, PyAny>,
        format: &Bound<'py, PyAny>,
    ) -> Answer<'py> {
        self.run(py, |place| {
            parts::describe(
                value,
                &Choice::read(minimum_unit, suppress, format)?,
                self.clock(py)?,
                place,
            )
        })
    }
}
