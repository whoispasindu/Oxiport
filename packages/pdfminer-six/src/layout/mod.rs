//! Page layout without Python objects.
mod boxes;
mod groups;
mod lines;
mod plane;

use crate::stop::{Found, Stop, Watch};

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub t: f64,
}

impl Rect {
    pub fn width(self) -> f64 {
        self.r - self.x
    }
    pub fn height(self) -> f64 {
        self.t - self.y
    }
    pub fn area(self) -> f64 {
        self.width() * self.height()
    }
    pub fn check(self) -> Found<Self> {
        if [self.x, self.y, self.r, self.t]
            .iter()
            .all(|x| x.abs() < 2147483647.0)
        {
            Ok(self)
        } else {
            Err(Stop::NotMine)
        }
    }
    pub fn union(self, b: Self) -> Self {
        Self {
            x: self.x.min(b.x),
            y: self.y.min(b.y),
            r: self.r.max(b.r),
            t: self.t.max(b.t),
        }
    }
    pub fn intersects(self, b: Self) -> bool {
        self.r > b.x && b.r > self.x && self.t > b.y && b.t > self.y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub overlap: f64,
    pub chars: f64,
    pub words: f64,
    pub margin: f64,
    pub vertical: bool,
    pub flow: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Letter {
    pub rect: Rect,
    pub blank: bool,
    pub empty: bool,
}

impl Letter {
    pub fn new(rect: Rect, s: &str) -> Self {
        Self {
            rect,
            blank: s
                .chars()
                .all(|c| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)),
            empty: s.is_empty(),
        }
    }
}

#[derive(Debug)]
pub struct Line {
    pub rect: Rect,
    pub vertical: bool,
    pub items: Vec<Option<usize>>,
    pub edges: [usize; 4],
    pub blank: bool,
    pub empty: bool,
}

#[derive(Debug)]
pub struct Node {
    pub rect: Rect,
    pub vertical: bool,
    pub children: Vec<usize>,
    pub edges: Option<[usize; 4]>,
    pub depth: usize,
    pub reverse: bool,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub lines: Vec<Line>,
    pub empties: Vec<usize>,
    pub nodes: Vec<Node>,
    pub order: Vec<usize>,
    pub roots: Vec<usize>,
}

impl Plan {
    pub fn line(&self, i: usize) -> Found<&Line> {
        self.lines.get(i).ok_or(Stop::NotMine)
    }
    pub fn node(&self, i: usize) -> Found<&Node> {
        self.nodes.get(i).ok_or(Stop::NotMine)
    }
}

pub fn analyze(letters: &[Letter], page: Rect, p: Params) -> Found<Plan> {
    let mut watch = Watch::default();
    let mut plan = Plan::default();
    lines::split(&mut plan, letters, p, &mut watch)?;
    boxes::collect(&mut plan, page, p, &mut watch)?;
    groups::order(&mut plan, page, p, &mut watch)?;
    Ok(plan)
}
