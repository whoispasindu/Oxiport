//! Matrix translation retains integer coordinates until the first float.
use crate::layout::Rect;
use crate::stop::{Found, Stop};
use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt, PyTuple};

#[derive(Clone, Copy)]
pub struct Number {
    pub value: f64,
    pub integer: bool,
}

impl Number {
    pub fn read(x: &Bound<'_, PyAny>) -> Found<Self> {
        let integer = x.is_exact_instance_of::<PyInt>();
        if !integer && !x.is_exact_instance_of::<PyFloat>() {
            return Err(Stop::NotMine);
        }
        let value = x.extract::<f64>().map_err(|_| Stop::NotMine)?;
        if !value.is_finite() || value.abs() > 1e12 {
            return Err(Stop::NotMine);
        }
        Ok(Self { value, integer })
    }
    pub fn object(self, py: Python<'_>) -> Bound<'_, PyAny> {
        if self.integer {
            PyInt::new(py, self.value as i64).into_any()
        } else {
            PyFloat::new(py, self.value).into_any()
        }
    }
    fn product(self, b: Self) -> Found<Self> {
        Self::make(self.value * b.value, self.integer && b.integer)
    }
    fn plus(self, b: Self) -> Found<Self> {
        Self::make(self.value + b.value, self.integer && b.integer)
    }
    fn make(value: f64, integer: bool) -> Found<Self> {
        if integer && value.abs() >= 9007199254740992.0 {
            return Err(Stop::NotMine);
        }
        Ok(Self {
            value: if integer && value == 0.0 { 0.0 } else { value },
            integer,
        })
    }
    pub fn shift(&mut self, delta: f64) {
        self.value += delta;
        self.integer = false;
    }
}

pub fn number(obj: &Bound<'_, PyAny>) -> Found<f64> {
    if let Ok(n) = obj.cast_exact::<PyFloat>() {
        let value = n.value();
        return if value.abs() <= 1e12 {
            Ok(value)
        } else {
            Err(Stop::NotMine)
        };
    }
    Ok(Number::read(obj)?.value)
}

pub fn tuple<'py>(obj: &Bound<'py, PyAny>, n: usize) -> Found<Bound<'py, PyTuple>> {
    let t = obj.cast_exact::<PyTuple>().map_err(|_| Stop::NotMine)?;
    if t.len() != n {
        return Err(Stop::NotMine);
    }
    Ok(t.clone())
}

#[derive(Clone, Copy)]
pub struct Matrix {
    a: Number,
    b: Number,
    c: Number,
    d: Number,
    e: Number,
    f: Number,
}

impl Matrix {
    pub fn read(m: &Bound<'_, PyAny>) -> Found<Self> {
        let t = tuple(m, 6)?;
        let get = |i| Number::read(&t.get_item(i)?);
        Ok(Self {
            a: get(0)?,
            b: get(1)?,
            c: get(2)?,
            d: get(3)?,
            e: get(4)?,
            f: get(5)?,
        })
    }
    pub fn translate(self, x: Number, y: Number) -> Found<(Number, Number)> {
        Ok((
            x.product(self.a)?.plus(y.product(self.c)?)?.plus(self.e)?,
            x.product(self.b)?.plus(y.product(self.d)?)?.plus(self.f)?,
        ))
    }
    pub fn upright(self, scale: f64) -> bool {
        self.a.value * self.d.value * scale > 0. && self.b.value * self.c.value <= 0.
    }
    pub fn project(self, e: f64, f: f64, r: Rect) -> Found<Rect> {
        let x = |u, v| self.a.value * u + self.c.value * v + e;
        let y = |u, v| self.b.value * u + self.d.value * v + f;
        let xs = [x(r.x, r.y), x(r.x, r.t), x(r.r, r.y), x(r.r, r.t)];
        let ys = [y(r.x, r.y), y(r.r, r.y), y(r.r, r.t), y(r.x, r.t)];
        let min = |a: f64, b: f64| if b < a { b } else { a };
        let max = |a: f64, b: f64| if b > a { b } else { a };
        Rect {
            x: xs.into_iter().fold(f64::INFINITY, min),
            r: xs.into_iter().fold(f64::NEG_INFINITY, max),
            y: ys.into_iter().fold(f64::INFINITY, min),
            t: ys.into_iter().fold(f64::NEG_INFINITY, max),
        }
        .check()
    }
}
