//! The formats that the library checks itself.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};
use pyo3::{PyTraverseError, PyVisit, intern};

use crate::patterns::Patterns;
use crate::stop::Found;
use crate::values::{dict, sure};

/// How a function of `_format` is done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Date,
    Email,
    Regex,
    /// Python does it.
    Call,
}

/// The functions of `_format`, with the errors that mean that a format is wrong.
#[derive(Debug)]
pub struct Formats {
    ways: HashMap<usize, (Way, Py<PyAny>, Py<PyAny>)>,
    pub checker: Py<PyAny>,
}

impl Formats {
    /// Reads all checkers in `_format`.
    pub fn read(module: &Bound<'_, PyAny>) -> PyResult<Self> {
        let checker = module.getattr("FormatChecker")?;
        let mut ways = HashMap::new();
        let drafts = module.getattr("_draft_checkers")?.cast_into::<PyDict>()?;
        for one in drafts.values().iter().chain([checker.clone()]) {
            let checkers = one.getattr("checkers")?.cast_into::<PyDict>()?;
            for (_, pair) in checkers {
                let (function, raises): (Bound<'_, PyAny>, Bound<'_, PyAny>) = pair.extract()?;
                let way = match function.getattr("__name__")?.extract::<String>()?.as_str() {
                    "is_date" => Way::Date,
                    "is_email" => Way::Email,
                    "is_regex" => Way::Regex,
                    _ => Way::Call,
                };
                let address = function.as_ptr() as usize;
                ways.insert(address, (way, function.unbind(), raises.unbind()));
            }
        }
        Ok(Self {
            ways,
            checker: checker.unbind(),
        })
    }

    /// The table of a `FormatChecker`.
    pub fn table<'py>(&self, checker: &Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
        let py = checker.py();
        sure(checker.get_type().is(&self.checker).then_some(()))?;
        let state = checker.getattr(intern!(py, "__dict__"))?;
        let state = sure(dict(&state))?;
        sure((!state.contains(intern!(py, "check"))?).then_some(()))?;
        let table = sure(state.get_item(intern!(py, "checkers"))?)?;
        sure(dict(&table)).cloned()
    }

    /// Whether a string has a format. `entry` is what the table of a `FormatChecker` has for it.
    pub fn is_valid(
        &self,
        entry: &Bound<'_, PyAny>,
        text: &Bound<'_, PyString>,
        patterns: &Patterns,
    ) -> Found<bool> {
        let py = entry.py();
        let entry = sure(entry.cast_exact::<PyTuple>().ok())?;
        sure((entry.len() == 2).then_some(()))?;
        let function = entry.get_item(0)?;
        let (way, _, raises) = sure(self.ways.get(&(function.as_ptr() as usize)))?;
        sure(entry.get_item(1)?.is(raises).then_some(()))?;
        let result = match way {
            Way::Date => return Ok(is_date(&text.to_cow()?)),
            Way::Email => return Ok(text.to_cow()?.contains('@')),
            Way::Regex => patterns.compile(text)?.map(|_| true),
            Way::Call => function.call1((text,)).and_then(|found| found.is_truthy()),
        };
        match result {
            Err(error) if matches!(error.matches(py, raises), Ok(true)) => Ok(false),
            result => Ok(result?),
        }
    }

    /// Whether a function of the library checks the format, so that it accepts everything but strings.
    pub fn is_known(&self, entry: &Bound<'_, PyAny>) -> bool {
        let Ok(entry) = entry.cast_exact::<PyTuple>() else {
            return false;
        };
        let function = entry.get_item(0).map(|function| function.as_ptr() as usize);
        function.is_ok_and(|function| self.ways.contains_key(&function))
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        for (_, function, raises) in self.ways.values() {
            visit.call(function)?;
            visit.call(raises)?;
        }
        visit.call(&self.checker)
    }
}

/// Does what `is_date` does.
fn is_date(text: &str) -> bool {
    let part = |start: usize, end: usize| {
        let digits = text.get(start..end)?;
        digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then_some(())?;
        digits.parse::<u32>().ok()
    };
    let is_split = text.len() == 10 && text.get(4..5) == Some("-") && text.get(7..8) == Some("-");
    let (true, Some(year), Some(month), Some(day)) =
        (is_split, part(0, 4), part(5, 7), part(8, 10))
    else {
        return false;
    };
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => 0,
    };
    year > 0 && (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::is_date;

    #[test]
    fn knows_the_calendar() {
        for text in ["2024-02-29", "0001-01-01", "9999-12-31", "2000-02-29"] {
            assert!(is_date(text), "{text}");
        }
        for text in [
            "2023-02-29",
            "0000-01-01",
            "2024-13-01",
            "2024-1-01",
            "2024-01-00",
            "1900-02-29",
            "２024-01-1",
        ] {
            assert!(!is_date(text), "{text}");
        }
    }
}
