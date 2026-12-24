//! How hard a symbol is to read, by the four rules of the standard as the library applies them.

use crate::lines::Line;

/// All rows and all columns of a full symbol.
#[derive(Clone)]
pub struct Plane<const N: usize> {
    pub rows: Vec<Line<N>>,
    pub columns: Vec<Line<N>>,
}

impl<const N: usize> Plane<N> {
    /// A symbol without dark cells.
    pub fn new(side: usize) -> Self {
        Self {
            rows: vec![Line::EMPTY; side],
            columns: vec![Line::EMPTY; side],
        }
    }

    /// Make a cell dark or light.
    pub fn set(&mut self, row: usize, column: usize, is_dark: bool) {
        if let (Some(across), Some(down)) = (self.rows.get_mut(row), self.columns.get_mut(column)) {
            across.set(column, is_dark);
            down.set(row, is_dark);
        }
    }

    /// The points that the symbol loses.
    pub fn lost_points(&self) -> usize {
        let side = self.rows.len();
        let pairs = Line::first(side - 1);
        let places = Line::first(side - 10);
        let lines = self.rows.iter().chain(&self.columns);
        let lost: usize = lines
            .map(|line| runs(*line, pairs) + 40 * finder_likes(*line, places))
            .sum();
        let squares: usize = self
            .rows
            .iter()
            .zip(self.rows.iter().skip(1))
            .map(|(a, b)| squares(*a, *b, pairs))
            .sum();
        lost + 3 * squares + self.balance()
    }

    fn balance(&self) -> usize {
        let dark: usize = self.rows.iter().map(|line| line.count()).sum();
        let share = dark as f64 / (self.rows.len() * self.rows.len()) as f64;
        ((share * 100.0 - 50.0).abs() / 5.0) as usize * 10
    }
}

/// Two points less than the length of each run of five or more cells of one color.
fn runs<const N: usize>(line: Line<N>, pairs: Line<N>) -> usize {
    let same = !(line ^ line.skip(1)) & pairs;
    let three = same & same.skip(1);
    let five = three & three.skip(2);
    let ends = five & !five.skip(1);
    five.count() + 2 * ends.count()
}

/// How often the line looks like the large squares, with four light cells before or after it.
fn finder_likes<const N: usize>(line: Line<N>, places: Line<N>) -> usize {
    let at = |index| line.skip(index);
    let middle = places & !at(1) & at(4) & !at(5) & at(6) & !at(9);
    let before = line & at(2) & at(3) & !(at(7) | at(8) | at(10));
    let after = !(line | at(2) | at(3)) & at(7) & at(8) & at(10);
    (middle & (before | after)).count()
}

/// How many squares of two by two cells have one color.
fn squares<const N: usize>(line: Line<N>, next: Line<N>, pairs: Line<N>) -> usize {
    let down = !(line ^ next);
    let across = !(line ^ line.skip(1));
    (down & down.skip(1) & across & pairs).count()
}
