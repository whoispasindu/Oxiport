//! Grid cells in row order, with objects in insertion order.
use super::Rect;
use crate::stop::{Found, Stop, Watch};
use std::collections::{HashMap, HashSet};

type Cell = (i64, i64);
pub struct Plane {
    page: Rect,
    cells: HashMap<Cell, Vec<usize>>,
}

fn span(start: f64, end: f64) -> std::ops::Range<i64> {
    (start as i64).div_euclid(50)..((end + 50.0) as i64).div_euclid(50)
}

impl Plane {
    pub fn new(page: Rect) -> Self {
        Self {
            page,
            cells: HashMap::new(),
        }
    }
    fn range(&self, r: Rect) -> Found<impl Iterator<Item = Cell> + use<>> {
        let p = self.page;
        let x = span(p.x.max(r.x), p.r.min(r.r));
        let y = span(p.y.max(r.y), p.t.min(r.t));
        let count = if p.intersects(r) {
            x.clone().count().saturating_mul(y.clone().count())
        } else {
            0
        };
        if count > 1000000 {
            return Err(Stop::NotMine);
        }
        Ok(y.flat_map(move |j| x.clone().map(move |i| (i, j)))
            .take(count))
    }
    pub fn add(&mut self, i: usize, r: Rect, w: &mut Watch) -> Found<()> {
        for cell in self.range(r)? {
            w.step()?;
            self.cells.entry(cell).or_default().push(i);
        }
        Ok(())
    }
    pub fn remove(&mut self, i: usize, r: Rect, w: &mut Watch) -> Found<()> {
        for cell in self.range(r)? {
            w.step()?;
            if let Some(items) = self.cells.get_mut(&cell) {
                for (index, &id) in items.iter().enumerate() {
                    w.step()?;
                    if i == id {
                        items.remove(index);
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn find(
        &self,
        r: Rect,
        w: &mut Watch,
        mut visit: impl FnMut(usize) -> Found<bool>,
    ) -> Found<bool> {
        let mut seen = HashSet::new();
        for cell in self.range(r)? {
            w.step()?;
            if let Some(items) = self.cells.get(&cell) {
                for &i in items {
                    w.step()?;
                    if seen.insert(i) && visit(i)? {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}
