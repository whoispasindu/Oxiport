//! Render a string into a run of glyphs before changing Python state.
mod font;
pub mod geometry;
mod materialize;

use crate::layout::Rect;
use crate::stop::{Found, Stop, Watch};
use font::{Font, Metric};
use geometry::{Matrix, Number, number, tuple};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyInt, PyList, PyTuple};

pub struct Glyph {
    pub rect: Rect,
    pub text: usize,
    adv: f64,
    e: Number,
    f: Number,
}

#[pyclass(frozen, module = "oxiport_pdfminer._core")]
pub struct Run {
    pub glyphs: Vec<Glyph>,
    vertical: bool,
    upright: bool,
}

struct Pen {
    matrix: Matrix,
    size: f64,
    scale: f64,
    rise: f64,
    chars: f64,
    words: f64,
    dx: f64,
    x: Number,
    y: Number,
    spaced: bool,
    run: Run,
}

impl Pen {
    fn new(args: &Bound<'_, PyTuple>, vertical: bool) -> Found<Self> {
        let matrix = Matrix::read(&args.get_item(1)?)?;
        let pos = tuple(&args.get_item(2)?, 2)?;
        let get = |i| number(&args.get_item(i)?);
        let scale = get(4)?;
        for i in [4, 5, 8] {
            if !args
                .get_item(i)?
                .is_exact_instance_of::<pyo3::types::PyFloat>()
            {
                return Err(Stop::NotMine);
            }
        }
        Ok(Self {
            matrix,
            size: get(3)?,
            scale,
            chars: get(5)?,
            words: get(6)?,
            rise: get(7)?,
            dx: get(8)?,
            x: Number::read(&pos.get_item(0)?)?,
            y: Number::read(&pos.get_item(1)?)?,
            spaced: false,
            run: Run {
                glyphs: Vec::new(),
                vertical,
                upright: matrix.upright(scale),
            },
        })
    }
    fn shift(&mut self, delta: f64) {
        if self.run.vertical {
            self.y.shift(delta)
        } else {
            self.x.shift(delta)
        }
        self.spaced = true;
    }
    fn draw(&mut self, cid: u32, m: Metric, descent: f64) -> Found<()> {
        if self.spaced {
            self.shift(self.chars)
        }
        let (e, f) = self.matrix.translate(self.x, self.y)?;
        let adv = m.width * self.size * self.scale;
        let bounds = if let Some((vx, vy)) = m.displacement {
            let x = -vx.map_or(self.size * 0.5, |v| v * self.size * 0.001);
            let t = (1000.0 - vy) * self.size * 0.001 + self.rise;
            Rect {
                x,
                y: t + adv,
                r: x + self.size,
                t,
            }
        } else {
            let y = descent * self.size + self.rise;
            Rect {
                x: 0.0,
                y,
                r: adv,
                t: y + self.size,
            }
        };
        let rect = self.matrix.project(e.value, f.value, bounds)?;
        self.run.glyphs.push(Glyph {
            rect,
            adv,
            e,
            f,
            text: m.text,
        });
        self.shift(adv);
        if cid == 32 && self.words != 0.0 {
            self.shift(self.words)
        }
        Ok(())
    }

    fn long(
        &mut self,
        bytes: &Bound<'_, PyBytes>,
        font: &mut Font<'_>,
        w: &mut Watch,
    ) -> Found<()> {
        let mut metrics = [None; 256];
        for &c in bytes.as_bytes() {
            w.step()?;
            let slot = metrics.get_mut(usize::from(c)).ok_or(Stop::NotMine)?;
            if slot.is_none() {
                *slot = Some(font.metric(u32::from(c))?);
            }
        }
        let data = bytes.as_bytes();
        let descent = font.descent;
        bytes.py().detach(|| {
            for &c in data {
                w.step()?;
                let m = metrics
                    .get(usize::from(c))
                    .copied()
                    .flatten()
                    .ok_or(Stop::NotMine)?;
                self.draw(u32::from(c), m, descent)?;
            }
            Ok(())
        })
    }
    fn cid_bytes(
        &mut self,
        bytes: &Bound<'_, PyBytes>,
        font: &mut Font<'_>,
        cid_font: &Bound<'_, PyAny>,
        watch: &mut Watch,
    ) -> Found<()> {
        if let Ok(map) = cid_font.cast_exact::<pyo3::types::PyDict>() {
            return crate::cmap::decode(map, bytes.as_bytes(), watch, |cid| {
                self.draw(cid, font.metric(cid)?, font.descent)
            });
        }
        let py = bytes.py();
        let decline = |e: PyErr| {
            if e.is_instance_of::<pyo3::exceptions::PyException>(py) {
                Stop::NotMine
            } else {
                Stop::Raised(e)
            }
        };
        let decoded = cid_font.call_method1("decode", (bytes,)).map_err(decline)?;
        for id in decoded.try_iter()? {
            watch.step()?;
            let id = id.map_err(decline)?;
            if !id.is_exact_instance_of::<PyInt>() {
                return Err(Stop::NotMine);
            }
            let cid = id.extract::<u32>().map_err(|_| Stop::NotMine)?;
            self.draw(cid, font.metric(cid)?, font.descent)?;
        }
        Ok(())
    }

    fn consume(
        &mut self,
        seq: &Bound<'_, PyAny>,
        font: &mut Font<'_>,
        cid_font: &Bound<'_, PyAny>,
    ) -> Found<()> {
        if !seq.is_exact_instance_of::<PyList>() && !seq.is_exact_instance_of::<PyTuple>() {
            return Err(Stop::NotMine);
        }
        let mut watch = Watch::default();
        for item in seq.try_iter()? {
            watch.step()?;
            let item = item?;
            if let Ok(bytes) = item.cast_exact::<PyBytes>() {
                if cid_font.is_none() && bytes.as_bytes().len() > 4096 {
                    self.long(bytes, font, &mut watch)?;
                } else if cid_font.is_none() {
                    for &cid in bytes.as_bytes() {
                        watch.step()?;
                        let id = u32::from(cid);
                        self.draw(id, font.metric(id)?, font.descent)?;
                    }
                } else {
                    self.cid_bytes(bytes, font, cid_font, &mut watch)?;
                }
            } else {
                self.shift(-(number(&item)? * self.dx));
            }
        }
        Ok(())
    }
}

pub fn make<'py>(
    args: &Bound<'py, PyTuple>,
    info: &Bound<'py, PyTuple>,
    vertical: bool,
) -> Found<Bound<'py, PyTuple>> {
    let py = args.py();
    let mut pen = Pen::new(args, vertical)?;
    let mut font = Font::new(info, vertical)?;
    pen.consume(&args.get_item(0)?, &mut font, &info.get_item(9)?)?;
    let pos = tuple(&args.get_item(2)?, 2)?;
    let x = if !pen.spaced || vertical {
        pos.get_item(0)?
    } else {
        pen.x.object(py)
    };
    let y = if !pen.spaced || !vertical {
        pos.get_item(1)?
    } else {
        pen.y.object(py)
    };
    let context = (
        PyTuple::new(py, font.texts)?,
        args.get_item(1)?,
        info.get_item(10)?,
        args.get_item(9)?,
        args.get_item(10)?,
    );
    Ok(((x, y), (Bound::new(py, pen.run)?, context)).into_pyobject(py)?)
}
