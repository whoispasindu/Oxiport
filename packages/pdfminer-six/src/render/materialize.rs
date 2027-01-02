//! Build real LTChar objects with the original attribute and reference order.
use super::Run;
use crate::stop::Watch;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

#[pymethods]
impl Run {
    fn objects<'py>(
        &self,
        ctx: &Bound<'py, PyTuple>,
        make: Bound<'py, PyAny>,
        cls: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyList>> {
        let py = ctx.py();
        let m = ctx.get_item(1)?;
        let (a, b, c, d) = (
            m.get_item(0)?,
            m.get_item(1)?,
            m.get_item(2)?,
            m.get_item(3)?,
        );
        let list = PyList::empty(py);
        let mut watch = Watch::default();
        for g in &self.glyphs {
            watch.step()?;
            let matrix = (&a, &b, &c, &d, g.e.object(py), g.f.object(py));
            let r = g.rect;
            let bbox = (r.x, r.y, r.r, r.t);
            let obj = make.call1((
                &cls,
                ctx,
                g.text,
                matrix,
                g.adv,
                self.upright,
                bbox,
                self.vertical,
            ))?;
            list.append(obj)?;
        }
        Ok(list)
    }
}
