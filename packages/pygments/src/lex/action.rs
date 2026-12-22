//! What a rule does with the text that it matched.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::yaml::Indent;
use crate::kind::Kind;

/// The action of a rule.
pub enum Action {
    Nothing,
    Token(Kind),
    Groups(Vec<Part>),
    Using(Using),
    Indent(Indent),
    /// A function that only Python can run.
    Call,
}

/// What happens to one group of a match.
pub enum Part {
    Nothing,
    Token(Kind),
    Using(Using),
    Indent(Indent),
}

/// Another lexer for a part of the text.
pub struct Using {
    /// The class of the lexer, or None for the same one.
    pub class: Option<Py<PyAny>>,
    pub options: Py<PyDict>,
    pub stack: Vec<String>,
}

impl Action {
    /// Read the action of a rule. `groups` is the number of groups in its pattern.
    pub fn read<'py>(
        action: &Bound<'py, PyAny>,
        groups: Option<usize>,
        types: &Types<'py>,
    ) -> PyResult<Self> {
        if action.is_none() {
            return Ok(Self::Nothing);
        }
        if types.is_token(action) {
            return Ok(Self::Token(Kind::of(action)));
        }
        if let Some(using) = Using::read(action, types)? {
            return Ok(Self::Using(using));
        }
        if let Some(indent) = Indent::of(action, types)? {
            return Ok(Self::Indent(indent));
        }
        let parts = match types.note(action, "bygroups")? {
            Some(parts) => read_parts(parts.cast::<PyTuple>()?, types)?,
            None => None,
        };
        Ok(match parts {
            Some(parts) if groups.is_some_and(|groups| parts.len() <= groups) => {
                Self::Groups(parts)
            }
            _ => Self::Call,
        })
    }
}

fn read_parts<'py>(
    actions: &Bound<'py, PyTuple>,
    types: &Types<'py>,
) -> PyResult<Option<Vec<Part>>> {
    let read = |action: Bound<'py, PyAny>| {
        Ok(if action.is_none() {
            Some(Part::Nothing)
        } else if types.is_token(&action) {
            Some(Part::Token(Kind::of(&action)))
        } else if let Some(indent) = Indent::of(&action, types)? {
            Some(Part::Indent(indent))
        } else {
            Using::read(&action, types)?.map(Part::Using)
        })
    };
    actions.iter().map(read).collect()
}

impl Indent {
    fn of<'py>(action: &Bound<'py, PyAny>, types: &Types<'py>) -> PyResult<Option<Self>> {
        let note = types.note(action, "indent")?;
        note.map_or(Ok(None), |note| Self::read(&note))
    }
}

impl Using {
    fn read<'py>(action: &Bound<'py, PyAny>, types: &Types<'py>) -> PyResult<Option<Self>> {
        let Some(marks) = types.note(action, "using")? else {
            return Ok(None);
        };
        let (class, options, stack): (Bound<'py, PyAny>, Bound<'py, PyDict>, Bound<'py, PyAny>) =
            marks.extract()?;
        let Ok(stack) = stack.extract::<Vec<String>>() else {
            return Ok(None);
        };
        Ok(Some(Self {
            class: (!class.is_none()).then(|| class.unbind()),
            options: options.unbind(),
            stack,
        }))
    }
}

/// The Python types that tell actions apart.
pub struct Types<'py> {
    token: Bound<'py, PyAny>,
    function: Bound<'py, PyAny>,
}

impl<'py> Types<'py> {
    pub fn load(py: Python<'py>) -> PyResult<Self> {
        Ok(Self {
            token: py.import("oxiport_pygments.token")?.getattr("_TokenType")?,
            function: py.import("types")?.getattr("FunctionType")?,
        })
    }

    fn is_token(&self, action: &Bound<'py, PyAny>) -> bool {
        action.get_type().is(&self.token)
    }

    /// The data of the note that `bygroups` or `using` left on its function.
    fn note(&self, action: &Bound<'py, PyAny>, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
        if !action.get_type().is(&self.function) {
            return Ok(None);
        }
        let Some(note) = action.getattr_opt("_oxiport_note")? else {
            return Ok(None);
        };
        type Note<'py> = (Bound<'py, PyAny>, String, Bound<'py, PyAny>);
        let Ok((function, kind, data)) = note.extract::<Note<'py>>() else {
            return Ok(None);
        };
        Ok((function.is(action) && kind == name).then_some(data))
    }
}
