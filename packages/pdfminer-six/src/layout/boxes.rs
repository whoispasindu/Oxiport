//! Merge neighboring lines, preserving the first occurrence of each member.
use super::{Line, Node, Params, Plan, Rect, plane::Plane};
use crate::stop::{Found, Watch};
use std::collections::{HashMap, HashSet};

impl Line {
    fn region(&self, ratio: f64) -> (Rect, f64) {
        let a = self.rect;
        if self.vertical {
            let d = ratio * a.width();
            (
                Rect {
                    x: a.x - d,
                    r: a.r + d,
                    ..a
                },
                d,
            )
        } else {
            let d = ratio * a.height();
            (
                Rect {
                    y: a.y - d,
                    t: a.t + d,
                    ..a
                },
                d,
            )
        }
    }
    fn neighbor(&self, b: &Self, d: f64) -> bool {
        if self.vertical != b.vertical {
            return false;
        }
        let a = self.rect;
        let b = b.rect;
        if self.vertical {
            (a.width() - b.width()).abs() <= d && close(a.y, a.t, b.y, b.t, d)
        } else {
            (a.height() - b.height()).abs() <= d && close(a.x, a.r, b.x, b.r, d)
        }
    }
}

fn close(a: f64, b: f64, c: f64, d: f64, tol: f64) -> bool {
    (a - c).abs() <= tol || (b - d).abs() <= tol || ((a + b) / 2.0 - (c + d) / 2.0).abs() <= tol
}

#[derive(Default)]
struct Clusters {
    owners: HashMap<usize, usize>,
    members: HashMap<usize, Vec<usize>>,
}

impl Clusters {
    fn merge(&mut self, i: usize, neighbors: Vec<usize>, w: &mut Watch) -> Found<()> {
        let mut seen = HashSet::from([i]);
        let mut group = vec![i];
        for j in neighbors {
            w.step()?;
            if seen.insert(j) {
                group.push(j)
            }
            if let Some(old) = self.owners.get(&j).and_then(|id| self.members.remove(id)) {
                for k in old {
                    w.step()?;
                    if seen.insert(k) {
                        group.push(k)
                    }
                }
            }
        }
        for &k in &group {
            w.step()?;
            self.owners.insert(k, i);
        }
        self.members.insert(i, group);
        Ok(())
    }
}

pub fn collect(plan: &mut Plan, page: Rect, p: Params, w: &mut Watch) -> Found<()> {
    let mut grid = Plane::new(page);
    let mut clusters = Clusters::default();
    for (i, line) in plan.lines.iter().enumerate() {
        w.step()?;
        if line.is_empty() {
            plan.empties.push(i)
        } else {
            grid.add(i, line.rect, w)?
        }
    }
    for (i, line) in plan.lines.iter().enumerate() {
        w.step()?;
        if line.is_empty() {
            continue;
        }
        let (region, d) = line.region(p.margin);
        let mut neighbors = Vec::new();
        grid.find(region, w, |j| {
            let b = plan.line(j)?;
            if region.intersects(b.rect) && line.neighbor(b, d) {
                neighbors.push(j)
            }
            Ok(false)
        })?;
        clusters.merge(i, neighbors, w)?;
    }
    finish(plan, clusters, w)
}

fn finish(plan: &mut Plan, mut clusters: Clusters, w: &mut Watch) -> Found<()> {
    for (i, line) in plan.lines.iter().enumerate() {
        w.step()?;
        if let Some(mut children) = clusters
            .owners
            .get(&i)
            .and_then(|id| clusters.members.remove(id))
        {
            let first = *children.first().ok_or(crate::stop::Stop::NotMine)?;
            let mut edges = [first; 4];
            let mut rect = plan.line(first)?.rect;
            let mut keys = HashMap::new();
            for &j in &children {
                w.step()?;
                let b = plan.line(j)?.rect;
                for (edge, change) in
                    edges
                        .iter_mut()
                        .zip([b.x < rect.x, b.y < rect.y, b.r > rect.r, b.t > rect.t])
                {
                    if change {
                        *edge = j
                    }
                }
                rect = rect.union(b);
                keys.insert(j, if line.vertical { -b.r } else { -b.t });
            }
            children.sort_by(|a, b| {
                keys.get(a)
                    .partial_cmp(&keys.get(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            plan.nodes.push(Node {
                rect,
                children,
                edges: Some(edges),
                vertical: line.vertical,
                depth: 0,
                reverse: false,
            });
        }
    }
    Ok(())
}
