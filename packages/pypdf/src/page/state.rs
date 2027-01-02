//! Plain text extraction without visitors. Only visitors observe the memo matrices and font resources.

use super::fonts::Fonts;
use super::moves::{IDENTITY, Matrix, Position};
use super::reader::Value;
use super::show::Text;
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::text::crlf_eval::{Metrics, py_min_f64};
use crate::text::matrix::{Num::Float, mult_nums, orient_nums};
use pyo3::types::PyDictMethods;
use std::rc::Rc;

#[derive(Clone)]
pub struct Graphics {
    cm: Matrix,
    font: Rc<str>,
    pub size: f64,
    pub scale: f64,
    pub character: f64,
    pub word: f64,
    leading: f64,
}

pub struct State<'a, 'py> {
    g: Graphics,
    stack: Vec<Graphics>,
    pos: Position,
    threshold: f64,
    previous: Option<f64>,
    pub text: Text,
    pub fonts: Fonts<'a, 'py>,
    watch: Watch,
}

fn number(value: Option<&Value<'_>>, default: f64) -> f64 {
    if let Some(Value::Number(n)) = value {
        *n
    } else {
        default
    }
}

fn matrix(args: &[Value<'_>]) -> Found<Option<Matrix>> {
    let mut m = IDENTITY;
    for (slot, v) in m.iter_mut().zip(args) {
        match v {
            Value::Number(n) => *slot = Float(*n),
            Value::Bytes(_) => return Err(NotMine),
            _ => return Ok(None),
        }
    }
    Ok((args.len() >= 6).then_some(m))
}

impl<'a, 'py> State<'a, 'py> {
    pub fn new(orientations: Vec<i32>, fonts: Fonts<'a, 'py>) -> Self {
        Self {
            g: Graphics {
                cm: IDENTITY,
                font: Rc::default(),
                size: 12.,
                scale: 1.,
                character: 0.,
                word: 0.,
                leading: 0.,
            },
            stack: Vec::new(),
            pos: Position::new(orientations),
            threshold: 119.,
            previous: None,
            text: Text::default(),
            fonts,
            watch: Watch::default(),
        }
    }

    fn metrics(&self) -> Metrics {
        let t = self
            .previous
            .map_or(self.threshold, |old| py_min_f64(self.threshold, old));
        Metrics {
            font_size: Float(self.g.size),
            str_widths: Float(0.),
            spacewidth: Float(t * self.g.size / 1000.),
            str_height: Float(self.pos.height),
        }
    }

    fn select(&mut self, args: &[Value<'_>]) -> Found<()> {
        if !self.text.empty() {
            self.previous = Some(self.threshold);
            self.text.flush();
        }
        let name = match args.first() {
            Some(Value::Name(n))
                if self.fonts.resources.contains(*n)? && self.fonts.fonts.contains(*n)? =>
            {
                *n
            }
            Some(Value::Array(_) | Value::Other) => return Err(NotMine),
            _ => "?",
        };
        self.threshold = self.fonts.get(name)?.threshold();
        self.g.font = name.into();
        if matches!(args.get(1), Some(Value::Bytes(_))) {
            return Err(NotMine);
        }
        self.g.size = number(args.get(1), self.g.size);
        Ok(())
    }

    fn show(&mut self, arg: Option<&Value<'_>>) -> Found<()> {
        self.watch.step()?;
        let m = mult_nums(&self.pos.tm, &self.g.cm)?;
        if let Some(metrics) = self.pos.pending.take() {
            self.pos.check(&mut self.text, m, metrics)?;
        }
        if let Some(v @ (Value::Bytes(_) | Value::Name(_))) = arg {
            self.previous = None;
            if self.pos.orientations.contains(&orient_nums(&m)) {
                let classes = self.fonts.classes;
                let font = self.fonts.get(&self.g.font)?;
                self.pos.width += match v {
                    Value::Bytes(bytes) => {
                        font.show(bytes, &mut self.text, &self.g, classes, &mut self.watch)?
                    }
                    Value::Name(s) => {
                        self.text.run.push_str(s);
                        font.literal(s, &self.g, classes)?
                    }
                    _ => return Err(NotMine),
                };
            }
            self.pos.height = self.g.size;
        }
        let metrics = self.metrics();
        self.pos.check(&mut self.text, m, metrics)?;
        Ok(())
    }

    fn array(&mut self, args: &[Value<'_>]) -> Found<()> {
        let Some(Value::Array(items)) = args.first() else {
            return Ok(());
        };
        for value in items {
            self.watch.step()?;
            match value {
                Value::Bytes(_) => self.show(Some(value))?,
                Value::Number(n) => {
                    let width = self.pos.width - n * self.g.size * self.g.scale;
                    if -n >= self.threshold
                        && self.text.last().is_some_and(|c| c != ' ' && c != '\n')
                    {
                        self.show(Some(&Value::Name(" ")))?;
                    }
                    self.pos.width = width;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn movement(&mut self, op: &[u8], args: &[Value<'_>]) -> Found<()> {
        match op {
            b"Tm" => self.pos.tm = matrix(args)?.unwrap_or(IDENTITY),
            b"Td" | b"TD" => {
                if op == b"TD" {
                    if args.len() < 2 {
                        return Ok(());
                    }
                    if let Some(Value::Number(y)) = args.get(1) {
                        self.g.leading = -y
                    }
                }
                self.pos
                    .translate(number(args.first(), 0.), number(args.get(1), 0.));
            }
            _ => self.pos.next_line(self.g.leading),
        }
        self.pos.moved(self.metrics());
        Ok(())
    }

    pub fn operation(&mut self, op: &[u8], args: &[Value<'_>]) -> Found<()> {
        self.watch.step()?;
        let first = args.first();
        match op {
            b"BT" => {
                self.pos.tm = IDENTITY;
                self.text.flush()
            }
            b"ET" => self.text.flush(),
            b"q" => self.stack.push(self.g.clone()),
            b"Q" => match self.stack.pop() {
                Some(saved) => self.g = saved,
                None => self.g.cm = IDENTITY,
            },
            b"cm" => {
                self.text.flush();
                self.g.cm = match matrix(args)? {
                    Some(m) => mult_nums(&m, &self.g.cm)?,
                    None => IDENTITY,
                };
            }
            b"Tz" => self.g.scale = number(first, 100.) / 100.,
            b"Tc" => self.g.character = number(first, 0.),
            b"Tw" => self.g.word = number(first, 0.),
            b"TL" => self.g.leading = number(first, 0.),
            b"Tf" => self.select(args)?,
            b"Td" | b"TD" | b"Tm" | b"T*" => self.movement(op, args)?,
            b"Tj" => self.show(first)?,
            b"TJ" => self.array(args)?,
            b"'" | b"\"" => {
                let arg = if op == b"\"" {
                    if args.len() < 3 {
                        return Ok(());
                    }
                    self.g.word = number(first, 0.);
                    self.g.character = number(args.get(1), 0.);
                    args.get(2)
                } else {
                    first
                };
                self.movement(op, args)?;
                self.show(arg)?;
            }
            _ => {}
        }
        Ok(())
    }
}
