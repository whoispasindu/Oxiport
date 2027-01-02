//! Group consecutive letters and insert word spaces.
use super::{Letter, Line, Params, Plan, Rect};
use crate::stop::{Found, Stop, Watch};

fn aligned(a: Rect, b: Rect, p: Params) -> bool {
    let dy = (a.y - b.t).abs().min((a.t - b.y).abs());
    let dx = if b.x <= a.r && a.x <= b.r {
        0.0
    } else {
        (a.x - b.r).abs().min((a.r - b.x).abs())
    };
    b.y <= a.t
        && a.y <= b.t
        && a.height().min(b.height()) * p.overlap < dy
        && dx < a.width().max(b.width()) * p.chars
}

fn swap(a: Rect) -> Rect {
    Rect {
        x: a.y,
        y: a.x,
        r: a.t,
        t: a.r,
    }
}

impl Line {
    fn new(first: usize, letter: Letter, vertical: bool) -> Self {
        Self {
            vertical,
            rect: letter.rect,
            items: vec![Some(first)],
            edges: [first; 4],
            blank: letter.blank,
            empty: letter.empty,
        }
    }
    fn add(&mut self, i: usize, a: Rect, letter: Letter, words: f64) {
        let b = letter.rect;
        let m = words * b.width().max(b.height());
        if words != 0.0
            && (if self.vertical {
                b.t + m < a.y
            } else {
                a.r < b.x - m
            })
        {
            self.items.push(None);
            self.empty = false;
        }
        self.items.push(Some(i));
        let r = self.rect;
        for (edge, change) in
            self.edges
                .iter_mut()
                .zip([b.x < r.x, b.y < r.y, b.r > r.r, b.t > r.t])
        {
            if change {
                *edge = i;
            }
        }
        self.rect = r.union(b);
        self.blank &= letter.blank;
        self.empty &= letter.empty;
    }
    pub fn is_empty(&self) -> bool {
        self.rect.width() <= 0.0 || self.rect.height() <= 0.0 || self.blank && !self.empty
    }
}

pub fn split(plan: &mut Plan, letters: &[Letter], p: Params, watch: &mut Watch) -> Found<()> {
    if p.words < 0.0 {
        for letter in letters {
            watch.step()?;
            let r = letter.rect;
            let m = p.words * r.width().max(r.height());
            if r.x - m > 2147483647.0 || r.t + m < -2147483647.0 {
                return Err(Stop::NotMine);
            }
        }
    }
    let mut iter = letters.iter().copied().enumerate();
    let Some((mut j, mut prev)) = iter.next() else {
        return Ok(());
    };
    let mut current: Option<Line> = None;
    for (i, next) in iter {
        watch.step()?;
        let a = prev.rect;
        let b = next.rect;
        let h = aligned(a, b, p);
        let v = p.vertical && aligned(swap(a), swap(b), p);
        if let Some(line) = &mut current {
            if if line.vertical { v } else { h } {
                line.add(i, a, next, p.words);
            } else {
                plan.lines.push(current.take().ok_or(Stop::NotMine)?);
            }
        } else if v != h {
            let mut line = Line::new(j, prev, v);
            line.add(i, a, next, p.words);
            current = Some(line);
        } else {
            plan.lines.push(Line::new(j, prev, false));
        }
        j = i;
        prev = next;
    }
    plan.lines
        .push(current.unwrap_or_else(|| Line::new(j, prev, false)));
    Ok(())
}
