//! Position of the most recently shown text and pending changes to the text matrix.

use super::show::Text;
use crate::stop::Found;
use crate::text::crlf_eval::{LineSpan, Metrics, evaluate, py_max_num, py_min_num};
use crate::text::matrix::{Num, Num::Float, orient_nums};

pub type Matrix = [Num; 6];
pub const IDENTITY: Matrix = [
    Float(1.),
    Float(0.),
    Float(0.),
    Float(1.),
    Float(0.),
    Float(0.),
];

pub struct Position {
    pub tm: Matrix,
    previous: Matrix,
    span: Option<LineSpan>,
    pub pending: Option<Metrics>,
    pub width: f64,
    pub height: f64,
    pub orientations: Vec<i32>,
}

impl Position {
    pub fn new(orientations: Vec<i32>) -> Self {
        Self {
            tm: IDENTITY,
            previous: IDENTITY,
            span: None,
            pending: None,
            width: 0.,
            height: 0.,
            orientations,
        }
    }

    pub fn translate(&mut self, x: f64, y: f64) {
        let [a, b, c, d, e, f] = self.tm.map(Num::as_f64);
        self.tm[4] = Float(e + (x * a + y * c));
        self.tm[5] = Float(f + (x * b + y * d));
    }

    pub fn next_line(&mut self, leading: f64) {
        let [_, _, c, d, e, f] = self.tm.map(Num::as_f64);
        self.tm[4] = Float(e - leading * c);
        self.tm[5] = Float(f - leading * d);
    }

    pub fn moved(&mut self, metrics: Metrics) {
        let width = std::mem::take(&mut self.width) / 1000.;
        let pending = self.pending.get_or_insert(metrics);
        pending.str_widths = Float(pending.str_widths.as_f64() + width);
    }

    pub fn check(&mut self, text: &mut Text, m: Matrix, metrics: Metrics) -> Found<()> {
        let angle = orient_nums(&m);
        let axis = if matches!(angle, 0 | 180) { 5 } else { 4 };
        let span = self.span.as_ref().filter(|s| s.axis_index == axis);
        let dec = evaluate(&self.previous, &m, angle, &metrics, span)?;
        if !self.orientations.contains(&angle) {
            return Ok(());
        }
        let last = text.last();
        let keep = last.is_some_and(|c| c != '\n');
        let mut bounds = (dec.axis, dec.axis);
        if dec.distance > dec.threshold {
            if keep {
                text.flush();
                text.output.push('\n');
            }
        } else {
            let gap =
                (metrics.spacewidth.as_f64() + metrics.str_widths.as_f64()) * dec.scales.prev_x;
            if (dec.moved_height.abs() > dec.threshold || dec.moved_width >= gap)
                && last.is_some_and(|c| c != ' ')
            {
                text.run.push(' ');
            }
            if keep && let Some((lo, hi)) = span.and_then(|s| s.bounds) {
                bounds = (py_min_num(lo, dec.axis)?, py_max_num(hi, dec.axis)?);
            }
        }
        self.span = Some(LineSpan {
            axis_index: axis,
            bounds: Some(bounds),
        });
        self.previous = m;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn metrics() -> Metrics {
        Metrics {
            font_size: Float(10.),
            str_widths: Float(0.),
            spacewidth: Float(2.),
            str_height: Float(10.),
        }
    }
    #[test]
    fn waits_for_text_and_keeps_the_first_move() -> Found<()> {
        let mut pos = Position::new(vec![0]);
        let mut text = Text::default();
        text.run.push('A');
        pos.width = 3000.;
        pos.translate(4., 0.);
        pos.moved(metrics());
        pos.translate(1., 0.);
        pos.moved(metrics());
        let m = pos.pending.take().ok_or(crate::stop::Stop::NotMine)?;
        assert_eq!(m.str_widths, Float(3.));
        pos.check(&mut text, pos.tm, m)?;
        assert_eq!(text.run, "A ");
        pos.next_line(9.);
        assert!(pos.check(&mut text, pos.tm, metrics()).is_ok());
        assert_eq!(text.output, "A \n");
        Ok(())
    }
}
