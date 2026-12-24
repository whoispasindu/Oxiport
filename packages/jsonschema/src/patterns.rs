//! Regular expressions, which Python itself compiles and searches for.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use pyo3::{PyTraverseError, PyVisit, intern};

use crate::stop::{Found, Stop};

/// As many as the module `re` keeps.
const LIMIT: usize = 512;

/// The patterns that were used lately, with the function that searches for each.
#[derive(Debug)]
pub struct Patterns {
    searches: Py<PyDict>,
    compile: Py<PyAny>,
}

impl Patterns {
    pub fn new(re: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            searches: PyDict::new(re.py()).unbind(),
            compile: re.getattr("compile")?.unbind(),
        })
    }

    /// Does what `re.search` does.
    pub fn is_in(&self, pattern: &Bound<'_, PyString>, text: &Bound<'_, PyString>) -> Found<bool> {
        let searches = self.searches.bind(pattern.py());
        let search = match searches.get_item(pattern)? {
            Some(search) => search,
            None => self.compile(pattern)??,
        };
        Ok(!search.call1((text,))?.is_none())
    }

    /// Compiles a pattern. The inner error is the one that Python gives for the pattern.
    pub fn compile<'py>(
        &self,
        pattern: &Bound<'py, PyString>,
    ) -> Found<PyResult<Bound<'py, PyAny>>> {
        let py = pattern.py();
        let searches = self.searches.bind(py);
        if let Some(search) = searches.get_item(pattern)? {
            return Ok(Ok(search));
        }
        if can_warn(&pattern.to_cow()?) {
            return Err(Stop::Unsure);
        }
        let compiled = match self.compile.bind(py).call1((pattern,)) {
            Ok(compiled) => compiled,
            Err(error) => return Ok(Err(error)),
        };
        if searches.len() >= LIMIT {
            searches.clear();
        }
        let search = compiled.getattr(intern!(py, "search"))?;
        searches.set_item(pattern, &search)?;
        Ok(Ok(search))
    }

    pub fn traverse(&self, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.searches)?;
        visit.call(&self.compile)
    }
}

/// Whether Python may give a warning for a pattern, which has to come from the original code.
fn can_warn(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut is_set = false;
    let mut place = 0;
    while let Some(&byte) = bytes.get(place) {
        let rest = bytes.get(place + 1..).unwrap_or_default();
        match byte {
            b'\\' => place += 1,
            b'[' if !is_set => {
                if rest.starts_with(b"[") {
                    return true;
                }
                is_set = true;
                let is_not = rest.starts_with(b"^");
                let start = rest.get(usize::from(is_not)..).unwrap_or_default();
                place += usize::from(is_not) + usize::from(start.starts_with(b"]"));
            }
            b']' => is_set = false,
            b'-' | b'&' | b'~' | b'|' if is_set && rest.first() == Some(&byte) => return true,
            b'(' if !is_set && has_odd_start(rest, place) => return true,
            _ => {}
        }
        place += 1;
    }
    false
}

/// Whether there is a condition, a comment, the flag for comments, or flags for the whole pattern after its start.
fn has_odd_start(rest: &[u8], place: usize) -> bool {
    let Some(rest) = rest.strip_prefix(b"?") else {
        return false;
    };
    let flags = rest.split(|byte| !b"aiLmsux-".contains(byte)).next();
    if rest.starts_with(b"#") || flags.is_some_and(|flags| flags.contains(&b'x')) {
        return true;
    }
    let end = rest.iter().position(|byte| !byte.is_ascii_alphabetic());
    let end = end.and_then(|end| rest.get(end).map(|byte| (end, *byte)));
    rest.starts_with(b"(") || (place > 0 && matches!(end, Some((1.., b')'))))
}

#[cfg(test)]
mod tests {
    use super::can_warn;

    #[test]
    fn finds_patterns_with_warnings() {
        for pattern in [
            "[[a]",
            "[a--b]",
            "[a||b]",
            "a(?i)b",
            "(a)?(?(1)b)",
            "[]--]",
            "[^]&&]",
            "(?#[)[[a]",
            "(?x)#[\n[[a]",
            "(?i-x:a)",
        ] {
            assert!(can_warn(pattern), "{pattern}");
        }
        for pattern in [
            "^[a-z]+$",
            "a||b",
            "(?i)a",
            "(?:a)(?=b)",
            r"\[[a]",
            "(?P<a>b)",
            "[^[]",
            "a(?i:b)",
            "(?<=x)a",
            "(?P<x>a)",
            "",
        ] {
            assert!(!can_warn(pattern), "{pattern}");
        }
    }
}
