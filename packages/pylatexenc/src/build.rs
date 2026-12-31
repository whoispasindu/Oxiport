//! Materializes Python nodes with the constructor's attribute order.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::classes::{Class, Classes};
use crate::state::{Delimiter, Origin, State};
use crate::stop::{Found, Stop, Watch};
use crate::text::Text;
use crate::tree::{Kind, Node};
use crate::values;

pub struct Builder<'a, 'py, 'text> {
    pub py: Python<'py>,
    pub classes: &'text Classes,
    pub watch: Watch,
    text: &'text Text<'a>,
    origins: &'text [Origin<'py>],
    states: &'text [State<'a>],
    made_states: Vec<Option<Bound<'py, PyAny>>>,
}

impl<'a, 'py, 'text> Builder<'a, 'py, 'text> {
    pub fn new(
        py: Python<'py>,
        classes: &'text Classes,
        text: &'text Text<'a>,
        states: &'text [State<'a>],
        origins: &'text [Origin<'py>],
        explicit: bool,
    ) -> Self {
        let mut made_states = vec![None; states.len()];
        if explicit && let (Some(slot), Some(origin)) = (made_states.first_mut(), origins.first()) {
            *slot = Some(origin.object.clone());
        }
        Self {
            py,
            classes,
            watch: Watch::default(),
            text,
            origins,
            states,
            made_states,
        }
    }

    pub fn list(&mut self, nodes: &[Node<'a>]) -> Found<Bound<'py, PyList>> {
        let list = PyList::empty(self.py);
        for node in nodes {
            list.append(self.node(node)?)?;
        }
        Ok(list)
    }

    pub fn node(&mut self, node: &Node<'a>) -> Found<Bound<'py, PyAny>> {
        self.watch.step()?;
        let py = self.py;
        let class = match node.kind {
            Kind::Chars => Class::Chars,
            Kind::Group(..) => Class::Group,
            Kind::Comment(..) => Class::Comment,
            Kind::Macro(..) => Class::Macro,
            Kind::Environment(..) => Class::Environment,
            Kind::Special(..) => Class::Specials,
            Kind::Math(..) => Class::Math,
        };
        let layout = self
            .classes
            .layouts
            .get(class as usize)
            .ok_or(Stop::NotMine)?;
        let (object, dict) = self.make(&layout.class)?;
        dict.set_item(
            pyo3::intern!(py, "parsing_state"),
            self.python_state(node.state)?,
        )?;
        dict.set_item(pyo3::intern!(py, "pos"), node.start)?;
        dict.set_item(
            pyo3::intern!(py, "len"),
            node.end.checked_sub(node.start).ok_or(Stop::NotMine)?,
        )?;
        dict.set_item(pyo3::intern!(py, "_fields"), &layout.fields)?;
        dict.set_item(pyo3::intern!(py, "_redundant_fields"), &layout.redundant)?;
        self.fields(node, &dict)?;
        Ok(object)
    }

    fn fields(&mut self, node: &Node<'a>, dict: &Bound<'py, PyDict>) -> Found<()> {
        let py = self.py;
        match &node.kind {
            Kind::Chars => dict.set_item(
                pyo3::intern!(py, "chars"),
                self.text.slice(node.start, node.end).ok_or(Stop::NotMine)?,
            )?,
            Kind::Group(open, close, nodes) => {
                dict.set_item(pyo3::intern!(py, "nodelist"), self.list(nodes)?)?;
                dict.set_item(
                    pyo3::intern!(py, "delimiters"),
                    (open.to_string(), close.to_string()),
                )?;
            }
            Kind::Comment(value, post) => {
                dict.set_item(pyo3::intern!(py, "comment"), *value)?;
                dict.set_item(pyo3::intern!(py, "comment_post_space"), *post)?;
            }
            Kind::Macro(name, post, args) => {
                let args = self.arguments(args.as_ref())?;
                dict.set_item(pyo3::intern!(py, "macroname"), *name)?;
                dict.set_item(pyo3::intern!(py, "nodeargd"), args.object)?;
                dict.set_item(pyo3::intern!(py, "macro_post_space"), *post)?;
                dict.set_item(pyo3::intern!(py, "nodeoptarg"), args.optional)?;
                dict.set_item(pyo3::intern!(py, "nodeargs"), args.legacy)?;
            }
            Kind::Environment(name, nodes, args) => {
                let name = PyString::new(py, name);
                let args = self.arguments(Some(args))?;
                dict.set_item(pyo3::intern!(py, "environmentname"), &name)?;
                dict.set_item(pyo3::intern!(py, "nodelist"), self.list(nodes)?)?;
                dict.set_item(pyo3::intern!(py, "nodeargd"), args.object)?;
                dict.set_item(pyo3::intern!(py, "envname"), name)?;
                dict.set_item(
                    pyo3::intern!(py, "optargs"),
                    PyList::new(py, [args.optional])?,
                )?;
                dict.set_item(pyo3::intern!(py, "args"), args.legacy)?;
            }
            Kind::Special(spec, args) => {
                dict.set_item(pyo3::intern!(py, "specials_chars"), &spec.chars)?;
                dict.set_item(
                    pyo3::intern!(py, "nodeargd"),
                    self.arguments(args.as_ref())?.object,
                )?;
            }
            Kind::Math(open, close, inner, nodes) => {
                let opening = self
                    .python_state(*inner)?
                    .getattr(pyo3::intern!(py, "math_mode_delimiter"))?;
                let closing = if open == close {
                    opening.clone()
                } else {
                    PyString::intern(py, close.spelling()).into_any()
                };
                dict.set_item(
                    pyo3::intern!(py, "displaytype"),
                    PyString::intern(py, if open.inline() { "inline" } else { "display" }),
                )?;
                dict.set_item(pyo3::intern!(py, "nodelist"), self.list(nodes)?)?;
                dict.set_item(pyo3::intern!(py, "delimiters"), (opening, closing))?;
            }
        }
        Ok(())
    }

    fn python_state(&mut self, index: usize) -> Found<Bound<'py, PyAny>> {
        let py = self.py;
        if let Some(Some(object)) = self.made_states.get(index) {
            return Ok(object.clone());
        }
        let state = self.states.get(index).ok_or(Stop::NotMine)?;
        let origin = self.origins.get(state.origin).ok_or(Stop::NotMine)?;
        let delimiter = match state.delimiter {
            Delimiter::Input => origin.delimiter.clone(),
            Delimiter::None => py.None().into_bound(py),
            Delimiter::Math(math) if math.spelling().starts_with('$') => {
                PyString::intern(py, math.spelling()).into_any()
            }
            Delimiter::Math(math) => PyString::new(py, math.spelling()).into_any(),
            Delimiter::Environment(name) => PyString::new(py, &format!("{{{name}}}")).into_any(),
        };
        let (object, dict) = self.make(&self.classes.state)?;
        dict.set_item(pyo3::intern!(py, "s"), &origin.source)?;
        dict.set_item(pyo3::intern!(py, "latex_context"), &origin.context)?;
        dict.set_item(pyo3::intern!(py, "in_math_mode"), state.math)?;
        dict.set_item(pyo3::intern!(py, "math_mode_delimiter"), delimiter)?;
        dict.set_item(pyo3::intern!(py, "_fields"), &self.classes.state_fields)?;
        *self.made_states.get_mut(index).ok_or(Stop::NotMine)? = Some(object.clone());
        Ok(object)
    }

    pub fn make(&self, class: &Py<PyAny>) -> Found<(Bound<'py, PyAny>, Bound<'py, PyDict>)> {
        let object = self.classes.object_new.bind(self.py).call1((class,))?;
        let dict = values::attrs(&object)?;
        Ok((object, dict))
    }
}
