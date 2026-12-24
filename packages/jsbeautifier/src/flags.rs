//! `BeautifierFlags` and the modes. All frames are in one list, so that they are shared as in the original.

use crate::token::FIRST_FLAGS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    BlockStatement,
    Statement,
    ObjectLiteral,
    ArrayLiteral,
    ForInitializer,
    Conditional,
    Expression,
}

#[derive(Debug, Clone)]
pub struct Flags {
    pub mode: Mode,
    pub parent: Option<usize>,
    pub last_token: usize,
    pub last_word: std::rc::Rc<str>,
    pub declaration_statement: bool,
    pub declaration_assignment: bool,
    pub multiline_frame: bool,
    pub inline_frame: bool,
    pub if_block: bool,
    pub else_block: bool,
    pub class_start_block: bool,
    pub do_block: bool,
    pub do_while: bool,
    pub import_block: bool,
    pub in_case: bool,
    pub in_case_statement: bool,
    pub case_body: bool,
    pub case_block: bool,
    pub indentation_level: i64,
    pub alignment: i64,
    pub line_indent_level: i64,
    pub start_line_index: usize,
    pub ternary_depth: i64,
}

impl Flags {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            parent: None,
            last_token: FIRST_FLAGS,
            last_word: "".into(),
            declaration_statement: false,
            declaration_assignment: false,
            multiline_frame: false,
            inline_frame: false,
            if_block: false,
            else_block: false,
            class_start_block: false,
            do_block: false,
            do_while: false,
            import_block: false,
            in_case: false,
            in_case_statement: false,
            case_body: false,
            case_block: false,
            indentation_level: 0,
            alignment: 0,
            line_indent_level: 0,
            start_line_index: 0,
            ternary_depth: 0,
        }
    }
}

#[derive(Debug)]
pub struct Frames {
    all: Vec<Flags>,
    pub current: usize,
    pub previous: usize,
    store: Vec<usize>,
    /// What stands in when a number is not in the list, which does not happen.
    missing: Flags,
}

impl Frames {
    /// The frames after the first `set_mode`.
    pub fn new(mode: Mode) -> Self {
        let mut flags = Flags::new(mode);
        flags.parent = Some(0);
        Self {
            all: vec![Flags::new(mode), flags],
            current: 1,
            previous: 0,
            store: Vec::new(),
            missing: Flags::new(mode),
        }
    }

    pub fn get(&self, index: usize) -> &Flags {
        self.all.get(index).unwrap_or(&self.missing)
    }

    pub fn get_mut(&mut self, index: usize) -> &mut Flags {
        self.all.get_mut(index).unwrap_or(&mut self.missing)
    }

    pub fn push(&mut self, mode: Mode, added_newline: bool) {
        self.store.push(self.current);
        self.previous = self.current;
        let base = self.get(self.current);
        let mut flags = Flags::new(mode);
        flags.indentation_level = base.indentation_level;
        if !added_newline && base.line_indent_level > flags.indentation_level {
            flags.indentation_level = base.line_indent_level;
        }
        flags.parent = Some(self.current);
        flags.last_token = base.last_token;
        flags.last_word = base.last_word.clone();
        self.all.push(flags);
        self.current = self.all.len() - 1;
    }

    /// Goes back one frame, if there is one.
    pub fn pop(&mut self) -> bool {
        let Some(below) = self.store.pop() else {
            return false;
        };
        self.previous = self.current;
        self.current = below;
        true
    }
}
