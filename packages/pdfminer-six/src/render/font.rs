//! Reuse metrics only while the same font tables still hold the same values.
use super::geometry::{number, tuple};
use crate::stop::{Found, Stop};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Metric {
    pub text: usize,
    pub width: f64,
    pub displacement: Option<(Option<f64>, f64)>,
}

pub struct Font<'py> {
    widths: Bound<'py, PyDict>,
    mapping: Option<Bound<'py, PyDict>>,
    fallback: Option<Bound<'py, PyDict>>,
    identity: bool,
    scale: f64,
    default: f64,
    disps: Option<(Bound<'py, PyDict>, Bound<'py, PyAny>)>,
    pub descent: f64,
    pub texts: Vec<Bound<'py, PyString>>,
    saved: Bound<'py, PyDict>,
    cache: HashMap<u32, Metric>,
}

fn dict<'py>(obj: Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    obj.cast_into_exact::<PyDict>().map_err(|_| Stop::NotMine)
}

impl<'py> Font<'py> {
    pub fn new(info: &Bound<'py, PyTuple>, vertical: bool) -> Found<Self> {
        let map = info.get_item(1)?;
        let fallback = info.get_item(2)?;
        let disps = if vertical {
            Some((dict(info.get_item(7)?)?, info.get_item(8)?))
        } else {
            None
        };
        if info
            .get_item(5)?
            .is_exact_instance_of::<pyo3::types::PyInt>()
            && info
                .get_item(6)?
                .is_exact_instance_of::<pyo3::types::PyInt>()
        {
            return Err(Stop::NotMine);
        }
        Ok(Self {
            widths: dict(info.get_item(0)?)?,
            identity: map.is(map.py().Ellipsis()),
            mapping: if map.is_none() || map.is(map.py().Ellipsis()) {
                None
            } else {
                Some(dict(map)?)
            },
            fallback: if fallback.is_none() {
                None
            } else {
                Some(dict(fallback)?)
            },
            scale: number(&info.get_item(3)?)?,
            default: number(&info.get_item(4)?)?,
            descent: number(&info.get_item(5)?)? * number(&info.get_item(6)?)?,
            disps,
            texts: Vec::new(),
            saved: dict(info.get_item(11)?)?,
            cache: HashMap::new(),
        })
    }
    fn unicode(&self, cid: u32) -> Found<Bound<'py, PyString>> {
        if self.identity {
            let c = char::from_u32(cid).ok_or(Stop::NotMine)?;
            return Ok(PyString::new(self.widths.py(), c.encode_utf8(&mut [0; 4])));
        }
        for map in [&self.mapping, &self.fallback].into_iter().flatten() {
            if let Some(value) = map.get_item(cid)? {
                let text = value
                    .cast_into_exact::<PyString>()
                    .map_err(|_| Stop::NotMine)?;
                return Ok(text);
            }
        }
        Err(Stop::NotMine)
    }
    fn displacement(&self, value: &Bound<'_, PyAny>) -> Found<Option<(Option<f64>, f64)>> {
        if self.disps.is_none() {
            return Ok(None);
        }
        let pair = tuple(value, 2)?;
        let vx = pair.get_item(0)?;
        Ok(Some((
            if vx.is_none() {
                None
            } else {
                Some(number(&vx)?)
            },
            number(&pair.get_item(1)?)?,
        )))
    }
    pub fn metric(&mut self, cid: u32) -> Found<Metric> {
        if let Some(m) = self.cache.get(&cid) {
            return Ok(*m);
        }
        let s = self.unicode(cid)?;
        let raw = match self.widths.get_item(cid)? {
            Some(v) if !v.is_none() => Some(v),
            _ => self.widths.get_item(&s)?,
        };
        let py = self.widths.py();
        let raw = raw.unwrap_or_else(|| py.None().into_bound(py));
        let disp = match &self.disps {
            Some((table, default)) => table.get_item(cid)?.unwrap_or_else(|| default.clone()),
            None => py.None().into_bound(py),
        };
        let m = self.lookup(cid, &s, &raw, &disp)?;
        self.texts.push(s);
        self.cache.insert(cid, m);
        Ok(m)
    }
    fn lookup(
        &self,
        cid: u32,
        s: &Bound<'py, PyString>,
        raw: &Bound<'py, PyAny>,
        disp: &Bound<'py, PyAny>,
    ) -> Found<Metric> {
        let text = self.texts.len();
        if let Some(old) = self.saved.get_item(cid)?
            && old.get_item(0)?.is(s)
            && old.get_item(1)?.is(raw)
            && old.get_item(2)?.is(disp)
        {
            return Ok(Metric {
                text,
                width: old.get_item(3)?.extract()?,
                displacement: old.get_item(4)?.extract()?,
            });
        }
        s.to_cow().map_err(|_| Stop::NotMine)?;
        let width = if raw.is_none() {
            self.default
        } else {
            number(raw)?
        } * self.scale;
        let displacement = self.displacement(disp)?;
        if !self.identity {
            self.saved
                .set_item(cid, (s, raw, disp, width, displacement))?;
        }
        Ok(Metric {
            text,
            width,
            displacement,
        })
    }
}
