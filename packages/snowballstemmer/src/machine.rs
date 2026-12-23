//! The state a stemmer works on: the text, the positions in it and its own variables.

/// The Rust code cannot go on; the original Python code has to do the whole call.
#[derive(Debug)]
pub struct Bail;

/// A result, or the reason to leave the call to Python.
pub type Step<T> = Result<T, Bail>;

/// The deepest a routine may call itself before Python does the word, and raises its `RecursionError` if it must.
const DEEPEST: usize = 50;

/// The counterpart of the attributes of a `BaseStemmer`. Positions count characters.
pub struct Machine {
    pub text: Vec<char>,
    pub cursor: isize,
    pub limit: isize,
    pub limit_backward: isize,
    pub bra: isize,
    pub ket: isize,
    /// Whether the text is a new one, not the word that came in.
    pub is_changed: bool,
    /// How many characters the changes of the text have moved so far.
    pub copied: usize,
    depth: usize,
    values: Vec<isize>,
    written: Vec<usize>,
}

impl Machine {
    pub fn new(values: Vec<isize>) -> Self {
        Self {
            text: Vec::new(),
            cursor: 0,
            limit: 0,
            limit_backward: 0,
            bra: 0,
            ket: 0,
            is_changed: false,
            copied: 0,
            depth: 0,
            values,
            written: Vec::new(),
        }
    }

    /// Does what `set_current` does. The variables stay, as they do on the Python object.
    pub fn set_current(&mut self, word: &str) {
        self.text.clear();
        self.text.extend(word.chars());
        self.cursor = 0;
        self.limit = self.len();
        self.limit_backward = 0;
        self.bra = 0;
        self.ket = 0;
        self.is_changed = false;
        self.copied = 0;
        self.depth = 0;
    }

    /// Calls a routine from inside itself.
    pub fn again(&mut self, routine: fn(&mut Self) -> Step<bool>) -> Step<bool> {
        if self.depth == DEEPEST {
            return Err(Bail);
        }
        self.depth += 1;
        let result = routine(self);
        self.depth -= 1;
        result
    }

    pub fn len(&self) -> isize {
        self.text.len() as isize
    }

    /// The character at a position. Python counts negative positions from the end, which is left to it.
    pub fn char_at(&self, position: isize) -> Step<char> {
        let index = usize::try_from(position).map_err(|_| Bail)?;
        self.text.get(index).copied().ok_or(Bail)
    }

    pub fn var(&self, index: usize) -> isize {
        self.values.get(index).copied().unwrap_or_default()
    }

    pub fn set_var(&mut self, index: usize, value: isize) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = value;
            if !self.written.contains(&index) {
                self.written.push(index);
            }
        }
    }

    /// The variables that were set, in the order of their first change.
    pub fn written(&self) -> impl Iterator<Item = (usize, isize)> {
        self.written.iter().map(|&index| (index, self.var(index)))
    }
}
