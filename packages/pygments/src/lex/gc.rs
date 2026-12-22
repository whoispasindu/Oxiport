//! Shows Python's garbage collector the objects that a lexer holds.

use pyo3::{PyTraverseError, PyVisit};

use super::action::{Action, Part, Using};
use super::child::Children;
use super::context::Context;
use super::engine::{Engine, Frame, Task};
use super::table::Table;

type Visited = Result<(), PyTraverseError>;

impl Table {
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Visited {
        visit.call(&self.source)?;
        for state in self.states() {
            visit.call(&state.source)?;
        }
        for ready in self.rules() {
            visit.call(&ready.rule)?;
            visit.call(&ready.function)?;
            match &ready.action {
                Action::Using(using) => using.traverse(visit)?,
                Action::Groups(parts) => {
                    for part in parts {
                        if let Part::Using(using) = part {
                            using.traverse(visit)?;
                        }
                    }
                }
                Action::Nothing | Action::Token(_) | Action::Indent(_) | Action::Call => {}
            }
        }
        Ok(())
    }
}

impl Using {
    fn traverse(&self, visit: &PyVisit<'_>) -> Visited {
        visit.call(&self.class)?;
        visit.call(&self.options)
    }
}

impl Engine {
    pub fn traverse(&self, visit: &PyVisit<'_>) -> Visited {
        for task in &self.tasks {
            if let Task::Lex(frame) = task {
                frame.traverse(visit)?;
            }
        }
        self.context
            .as_ref()
            .map_or(Ok(()), |context| context.traverse(visit))?;
        self.children.traverse(visit)
    }
}

impl Frame {
    fn traverse(&self, visit: &PyVisit<'_>) -> Visited {
        visit.call(&self.lexer)?;
        visit.call(&self.table)?;
        visit.call(&self.text)
    }
}

impl Context {
    fn traverse(&self, visit: &PyVisit<'_>) -> Visited {
        visit.call(&self.object)
    }
}

impl Children {
    fn traverse(&self, visit: &PyVisit<'_>) -> Visited {
        for child in self.0.values() {
            visit.call(&child.lexer)?;
            visit.call(&child.table)?;
            visit.call(&child.parent)?;
        }
        Ok(())
    }
}
