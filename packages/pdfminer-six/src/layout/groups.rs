//! Hierarchical grouping with a flat tree and a queue of distances.
use super::{Node, Params, Plan, Rect, plane::Plane};
use crate::stop::{Found, Stop, Watch};
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(PartialEq)]
struct Pair(bool, f64, usize, usize);

impl Eq for Pair {}
impl PartialOrd for Pair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pair {
    fn cmp(&self, b: &Self) -> Ordering {
        self.0
            .cmp(&b.0)
            .then_with(|| self.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal))
            .then(self.2.cmp(&b.2))
            .then(self.3.cmp(&b.3))
    }
}

#[derive(Default)]
struct Queue(BinaryHeap<Reverse<Pair>>);
impl Queue {
    fn add(&mut self, plan: &Plan, i: usize, j: usize) -> Found<()> {
        let a = plan.node(i)?.rect;
        let b = plan.node(j)?.rect;
        let d = a.union(b).area() - a.area() - b.area();
        if self.0.len() == self.0.capacity() {
            self.0.try_reserve(1).map_err(|_| Stop::NotMine)?;
        }
        self.0.push(Reverse(Pair(false, d, i, j)));
        Ok(())
    }
}

fn key(b: Rect, v: bool, f: f64) -> f64 {
    if v {
        -(1.0 + f) * (b.x + b.r) - (1.0 - f) * b.t
    } else {
        (1.0 - f) * b.x - (1.0 + f) * (b.y + b.t)
    }
}

fn merge(plan: &mut Plan, i: usize, j: usize, f: f64) -> Found<()> {
    let a = plan.node(i)?;
    let b = plan.node(j)?;
    let vertical = a.vertical || b.vertical;
    let rect = a.rect.union(b.rect);
    let depth = a.depth.max(b.depth).checked_add(1).ok_or(Stop::NotMine)?;
    if depth > 200 {
        return Err(Stop::NotMine);
    }
    let reverse = key(a.rect, vertical, f) > key(b.rect, vertical, f);
    plan.nodes.push(Node {
        rect,
        vertical,
        children: vec![i, j],
        edges: None,
        depth,
        reverse,
    });
    Ok(())
}

fn tree(plan: &mut Plan, page: Rect, f: f64, w: &mut Watch) -> Found<()> {
    let mut grid = Plane::new(page);
    let mut queue = Queue::default();
    let mut remaining = plan.nodes.len();
    let mut active = Vec::new();
    for (i, b) in plan.nodes.iter().enumerate() {
        grid.add(i, b.rect, w)?;
        active.push(true);
        for j in i.saturating_add(1)..plan.nodes.len() {
            w.step()?;
            queue.add(plan, i, j)?;
        }
    }
    while let Some(Reverse(Pair(skip, d, i, j))) = queue.0.pop() {
        w.step()?;
        if active.get(i) != Some(&true) || active.get(j) != Some(&true) {
            continue;
        }
        let r = plan.node(i)?.rect.union(plan.node(j)?.rect);
        if !skip
            && grid.find(r, w, |k| {
                Ok(k != i && k != j && r.intersects(plan.node(k)?.rect))
            })?
        {
            queue.0.push(Reverse(Pair(true, d, i, j)));
            continue;
        }
        let next = plan.nodes.len();
        grid.remove(i, plan.node(i)?.rect, w)?;
        grid.remove(j, plan.node(j)?.rect, w)?;
        merge(plan, i, j, f)?;
        *active.get_mut(i).ok_or(Stop::NotMine)? = false;
        *active.get_mut(j).ok_or(Stop::NotMine)? = false;
        for (k, &live) in active.iter().enumerate() {
            w.step()?;
            if live {
                queue.add(plan, next, k)?
            }
        }
        grid.add(next, r, w)?;
        active.push(true);
        remaining = remaining.saturating_sub(1);
        if remaining == 1 {
            break;
        }
    }
    Ok(())
}

fn simple(node: &Node) -> (bool, f64, f64) {
    let r = node.rect;
    if node.vertical {
        (false, -r.r, -r.y)
    } else {
        (true, -r.y, r.x)
    }
}

pub fn order(plan: &mut Plan, page: Rect, p: Params, w: &mut Watch) -> Found<()> {
    let Some(f) = p.flow else {
        let mut keys = Vec::new();
        for (i, n) in plan.nodes.iter().enumerate() {
            w.step()?;
            keys.push((simple(n), i));
        }
        keys.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        plan.order = keys.into_iter().map(|(_, i)| i).collect();
        return Ok(());
    };
    if plan.nodes.is_empty() {
        return Ok(());
    }
    tree(plan, page, f, w)?;
    let root = plan.nodes.len().checked_sub(1).ok_or(Stop::NotMine)?;
    plan.roots.push(root);
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        w.step()?;
        let n = plan.node(i)?;
        if n.depth == 0 {
            plan.order.push(i)
        } else if n.reverse {
            stack.extend(n.children.iter().copied())
        } else {
            stack.extend(n.children.iter().rev().copied())
        }
    }
    Ok(())
}
