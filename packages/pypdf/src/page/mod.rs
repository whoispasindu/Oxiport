//! Extract one temporary content stream, calling Python only for forms and font data.

mod fonts;
mod moves;
mod reader;
mod show;
mod state;

use crate::library::{Library, convert::exact_usize};
use crate::stop::{Found, Stop::NotMine};
use fonts::{Fonts, dict, string};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyInt, PyTuple};
use reader::{Limits, Value};
use state::State;

/// Longer pages are scanned without the GIL.
const DETACH: usize = 4096;

fn orientations(obj: &Bound<'_, PyAny>) -> Found<Vec<i32>> {
    let values = obj.cast_exact::<PyTuple>().map_err(|_| NotMine)?;
    if values.len() > 64 {
        return Err(NotMine);
    }
    values
        .iter()
        .map(|v| {
            if !v.is_exact_instance_of::<PyInt>() {
                return Err(NotMine);
            }
            v.extract().map_err(|_| NotMine)
        })
        .collect()
}

impl Library {
    fn custom(&self, py: Python<'_>) -> Found<[String; 3]> {
        let module = self.content.text.bind(py);
        let get = |name: &str| string(&module.get_item(name).map_err(|_| NotMine)?);
        Ok([
            get("CUSTOM_RTL_MIN")?,
            get("CUSTOM_RTL_MAX")?,
            get("CUSTOM_RTL_SPECIAL_CHARS")?,
        ])
    }

    fn form(
        &self,
        state: &mut State<'_, '_>,
        callback: &Bound<'_, PyAny>,
        name: &str,
    ) -> Found<()> {
        let py = callback.py();
        state.text.flush();
        if !state.text.output.is_empty() && !state.text.output.ends_with('\n') {
            state.text.output.push('\n');
        }
        let operand = self.content.name_object.bind(py).call1((name,))?;
        let result = callback.call1((operand,))?;
        if !result.is_none() {
            state.text.output.push_str(&string(&result)?)
        }
        self.guard.check_page(py)?;
        state.text.custom = self.custom(py)?;
        state.fonts.cache.clear();
        Ok(())
    }

    pub(crate) fn page(
        &self,
        data: &Bound<'_, PyAny>,
        angles: &Bound<'_, PyAny>,
        resources: &Bound<'_, PyAny>,
        fonts: &Bound<'_, PyAny>,
        callback: &Bound<'_, PyAny>,
    ) -> Found<String> {
        let py = data.py();
        self.guard.check_page(py)?;
        let bytes = data
            .cast_exact::<PyBytes>()
            .map_err(|_| NotMine)?
            .as_bytes();
        let cfg = self.content.get_configuration.bind(py).call0()?;
        let limits = Limits {
            budget: exact_usize(&cfg.getattr("stream_parsing_work_maximum_count")?)?,
            array: exact_usize(&cfg.getattr("array_maximum_element_count")?)?,
            dictionary: exact_usize(&cfg.getattr("dictionary_maximum_element_count")?)?,
        };
        let ops = if bytes.len() > DETACH {
            py.detach(|| reader::read(bytes, limits))?
        } else {
            reader::read(bytes, limits)?
        };
        let fonts = Fonts {
            classes: &self.content,
            resources: dict(resources.clone())?,
            fonts: dict(fonts.clone())?,
            cache: Default::default(),
        };
        let mut state = State::new(orientations(angles)?, fonts);
        state.text.custom = self.custom(py)?;
        for op in ops {
            state.operation(op.op, &op.args)?;
            if op.op == b"Do"
                && let Some(Value::Name(name)) = op.args.first()
            {
                self.form(&mut state, callback, name)?;
            }
        }
        state.text.flush();
        Ok(state.text.output)
    }
}
