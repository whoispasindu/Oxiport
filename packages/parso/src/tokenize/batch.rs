//! One complete line of a Python token generator.

use super::{Kind, Scanner};
use crate::library::Data;
use crate::lines;
use crate::stop::{Found, Stop, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyTuple};

pub(crate) type Batch<'py> = (Bound<'py, PyList>, bool, usize, String, bool);

impl Data {
    pub(crate) fn batch<'py>(
        &self,
        line: &Bound<'py, PyAny>,
        indents: &Bound<'py, PyAny>,
        state: &Bound<'py, PyTuple>,
    ) -> Found<Batch<'py>> {
        let py = line.py();
        let text = lines::text(line)?;
        let (row, col, fresh, level, prefix, walrus): (i64, usize, bool, usize, String, bool) =
            state.extract().map_err(|_| Stop::NotMine)?;
        let mut scanner = Scanner::new(walrus);
        scanner.indents.clear();
        let mut watch = Watch::default();
        for item in indents
            .cast_exact::<PyList>()
            .map_err(|_| Stop::NotMine)?
            .iter()
        {
            watch.step()?;
            let value = item
                .cast_exact::<PyInt>()
                .map_err(|_| Stop::NotMine)?
                .extract()
                .map_err(|_| Stop::NotMine)?;
            scanner.indents.push(value);
        }
        scanner.level = level;
        scanner.fresh = fresh;
        scanner.prefix = prefix;
        let input = text.get(col..).ok_or(Stop::NotMine)?;
        if input.len() >= 8192 {
            py.detach(|| scanner.line(input, row, col))?;
        } else {
            scanner.line(input, row, col)?;
        }
        if !scanner.complete() {
            return Err(Stop::NotMine);
        }
        let (batch, changes) = self.make_tokens(line, &mut scanner)?;
        Ok((batch, scanner.fresh, scanner.level, scanner.prefix, changes))
    }

    fn make_tokens<'py>(
        &self,
        line: &Bound<'py, PyAny>,
        scanner: &mut Scanner,
    ) -> Found<(Bound<'py, PyList>, bool)> {
        let py = line.py();
        let text = lines::text(line)?;
        let mut batch = Vec::with_capacity(scanner.tokens.len());
        let mut changes = false;
        let mut watch = Watch::default();
        let mut shared = None;
        for t in scanner.tokens.drain(..) {
            watch.step()?;
            let indent = matches!(t.kind, Kind::Indent | Kind::Dedent);
            changes |= indent || t.kind == Kind::BadDedent;
            let kind = self.types.get(t.kind as usize).ok_or(Stop::NotMine)?;
            let position = match shared.take() {
                Some(p) if !matches!(t.kind, Kind::BadDedent | Kind::Error) => p,
                _ => t.pos.into_pyobject(py)?,
            };
            if indent {
                shared = Some(position.clone());
            }
            let cls = self.token.bind(py);
            let token = if t.value == text {
                cls.call1((kind, line, position, t.prefix))?
            } else {
                cls.call1((kind, t.value, position, t.prefix))?
            };
            batch.push(token);
        }
        Ok((PyList::new(py, batch)?, changes))
    }
}
