//! Validates a walk and keeps the original state until the tree is ready.

use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList};

use crate::build::Builder;
use crate::classes::Classes;
use crate::context::Context;
use crate::guard::Guard;
use crate::parse::{End, Parser};
use crate::specs::Specs;
use crate::state::Origin;
use crate::stop::{Found, Stop};
use crate::text::Text;
use crate::values;

pub type Output<'py> = (Bound<'py, PyList>, Bound<'py, PyAny>, usize);

#[derive(Debug)]
pub struct Walker {
    pub classes: Classes,
    pub specs: Specs,
    pub guard: Guard,
}

impl Walker {
    pub fn new(
        walker: &Bound<'_, PyAny>,
        macrospec: &Bound<'_, PyAny>,
        same: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let classes = Classes::new(walker, macrospec)?;
        let specs = Specs::new(macrospec)?;
        let guard = classes.guard(&specs, walker, macrospec, same)?;
        Ok(Self {
            classes,
            specs,
            guard,
        })
    }

    pub fn nodes<'py>(
        &self,
        walker: &Bound<'py, PyAny>,
        pos: &Bound<'py, PyAny>,
        state: &Bound<'py, PyAny>,
    ) -> Found<Output<'py>> {
        let py = walker.py();
        if !walker.get_type().is(&self.classes.walker) {
            return Err(Stop::NotMine);
        }
        self.guard.check(py)?;
        let source = walker_source(walker)?;
        let source = values::text(&source)?;
        let start = pos
            .cast_exact::<PyInt>()
            .map_err(|_| Stop::NotMine)?
            .extract::<usize>()
            .map_err(|_| Stop::NotMine)?;
        let default = walker.getattr(pyo3::intern!(py, "default_parsing_state"))?;
        let default = Origin::read(&default, &self.classes.state, &self.specs)?;
        let explicit = !state.is_none();
        let origins = if explicit {
            vec![
                Origin::read(state, &self.classes.state, &self.specs)?,
                default,
            ]
        } else {
            vec![default]
        };
        self.run(py, &source, start, pos, &origins, explicit)
    }

    fn run<'py>(
        &self,
        py: Python<'py>,
        source: &str,
        start: usize,
        pos: &Bound<'py, PyAny>,
        origins: &[Origin<'py>],
        explicit: bool,
    ) -> Found<Output<'py>> {
        let root = origins.first().ok_or(Stop::NotMine)?;
        let default = origins.last().ok_or(Stop::NotMine)?;
        let default_state = default
            .state(usize::from(explicit))
            .with_mode(default.math, default.nonempty);
        let first_state = if explicit {
            root.state(0)
        } else {
            default_state
        };
        let mut contexts = vec![Context::read(&root.context, &self.specs)?];
        let distinct = !root.context.is(&default.context);
        if distinct {
            contexts.push(Context::read(&default.context, &self.specs)?);
        }
        let indices = [0, usize::from(distinct)];
        let nonempty = origins.iter().map(|origin| origin.nonempty).collect();
        let parse = || {
            let text = Text::new(source)?;
            if start > text.len() {
                return Err(Stop::NotMine);
            }
            let mut parser = Parser::new(
                &text,
                vec![first_state],
                nonempty,
                default_state,
                contexts,
                &self.specs,
            );
            parser.indices = indices;
            let (nodes, end) = parser.list(start, 0, End::Text, 0)?;
            let states = parser.states;
            Ok((text, nodes, end, states))
        };
        let (text, nodes, end, states) = if source.len() >= 4096 {
            py.detach(parse)
        } else {
            parse()
        }?;
        let mut builder = Builder::new(py, &self.classes, &text, &states, origins, explicit);
        let length = end.checked_sub(start).ok_or(Stop::NotMine)?;
        Ok((builder.list(&nodes)?, pos.clone(), length))
    }
}

fn walker_source<'py>(walker: &Bound<'py, PyAny>) -> Found<Bound<'py, PyAny>> {
    let py = walker.py();
    values::named(
        walker,
        &[
            "s",
            "_line_no_calc",
            "debug_nodes",
            "default_parsing_state",
            "tolerant_parsing",
            "strict_braces",
            "_failed_args",
        ],
    )?;
    if values::flag(&walker.getattr(pyo3::intern!(py, "debug_nodes"))?)?
        || !walker.getattr(pyo3::intern!(py, "_failed_args"))?.is_none()
    {
        return Err(Stop::NotMine);
    }
    values::flag(&walker.getattr(pyo3::intern!(py, "tolerant_parsing"))?)?;
    values::flag(&walker.getattr(pyo3::intern!(py, "strict_braces"))?)?;
    Ok(walker.getattr(pyo3::intern!(py, "s"))?)
}
