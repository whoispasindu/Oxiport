//! `TreeInterpreter` of `visitor.py`, for data of built-in types.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString, PyType};

use crate::functions::{self, Argument};
use crate::kind::{Value, classify, equals, is_false};
use crate::stop::{Step, Stop, Watch};
use crate::tree::{Compare, Node, read};

type Object<'py> = Bound<'py, PyAny>;

pub struct Interpreter<'py> {
    pub py: Python<'py>,
    pub ordered: Bound<'py, PyType>,
    /// Whether dictionaries are made with `OrderedDict`.
    ordered_results: bool,
    pub watch: Watch,
    /// The functions object of the Python interpreter.
    functions: Object<'py>,
    /// Asks Python whether a function is still the one of the library.
    may_use: Object<'py>,
    /// The functions that it said this about.
    allowed: Vec<String>,
}

/// What Python knows about the search that is running.
#[derive(FromPyObject)]
pub struct Settings<'py> {
    ordered_results: bool,
    functions: Object<'py>,
    may_use: Object<'py>,
    /// What to give back if Python has to do the work.
    declined: Object<'py>,
}

/// The result of a job, or `declined` if Python has to do it.
fn answer<'py>(
    py: Python<'py>,
    settings: Settings<'py>,
    job: impl FnOnce(&mut Interpreter<'py>) -> Step<Object<'py>>,
) -> PyResult<Object<'py>> {
    let mut interpreter = Interpreter {
        py,
        ordered: ordered_type(py)?,
        ordered_results: settings.ordered_results,
        watch: Watch::default(),
        functions: settings.functions,
        may_use: settings.may_use,
        allowed: Vec::new(),
    };
    match job(&mut interpreter) {
        Ok(result) => Ok(result),
        Err(Stop::Decline) => Ok(settings.declined),
        Err(Stop::Raise(error)) => Err(error),
    }
}

/// The loop of the three projections: `each` for the elements that meet the condition.
#[pyfunction]
pub fn project<'py>(
    py: Python<'py>,
    each: &Object<'py>,
    condition: Option<Object<'py>>,
    elements: &Object<'py>,
    settings: Settings<'py>,
) -> PyResult<Object<'py>> {
    answer(py, settings, |interpreter| {
        let elements = elements.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
        let condition = condition.as_ref().map(read).transpose()?;
        interpreter.project(elements, condition.as_ref(), &read(each)?)
    })
}

/// The loop of `flatten`.
#[pyfunction]
pub fn flatten<'py>(
    py: Python<'py>,
    elements: &Object<'py>,
    settings: Settings<'py>,
) -> PyResult<Object<'py>> {
    answer(py, settings, |interpreter| interpreter.flatten(elements))
}

/// A function of the library with its arguments. Expressions among them are of the type `expref`.
#[pyfunction]
pub fn call<'py>(
    py: Python<'py>,
    name: &str,
    arguments: &Bound<'py, PyList>,
    expref: &Bound<'py, PyType>,
    settings: Settings<'py>,
) -> PyResult<Object<'py>> {
    answer(py, settings, |interpreter| {
        let mut bodies = Vec::new();
        for argument in arguments {
            let body = if argument.get_type().is(expref) {
                Some(read(&argument.getattr(intern!(py, "expression"))?)?)
            } else {
                None
            };
            bodies.push((argument, body));
        }
        let resolved: Vec<_> = bodies
            .iter()
            .map(|(value, body)| match body {
                Some(body) => Argument::Expref(body),
                None => Argument::Value(value.clone()),
            })
            .collect();
        functions::call(interpreter, name, &resolved)
    })
}

/// `collections.OrderedDict`, imported only once.
fn ordered_type(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    static ORDERED: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    if let Some(found) = ORDERED.get(py) {
        return Ok(found.bind(py).clone());
    }
    let found = py
        .import("collections")?
        .getattr("OrderedDict")?
        .cast_into::<PyType>()?;
    let _ = ORDERED.set(py, found.clone().unbind());
    Ok(found)
}

impl<'py> Interpreter<'py> {
    /// Declines if the program has changed the function.
    pub fn check_function(&mut self, name: &str) -> Step<()> {
        if self.allowed.iter().any(|allowed| allowed == name) {
            return Ok(());
        }
        if !self.may_use.call1((name, &self.functions))?.is_truthy()? {
            return Err(Stop::Decline);
        }
        self.allowed.push(name.to_owned());
        Ok(())
    }

    fn none(&self) -> Object<'py> {
        self.py.None().into_bound(self.py)
    }

    fn boolean(&self, flag: bool) -> Step<Object<'py>> {
        Ok(flag
            .into_pyobject(self.py)
            .map_err(PyErr::from)?
            .to_owned()
            .into_any())
    }

    pub fn list(&self, items: Vec<Object<'py>>) -> Step<Object<'py>> {
        Ok(PyList::new(self.py, items)?.into_any())
    }

    fn is_false(&self, value: &Object<'py>) -> Step<bool> {
        is_false(&classify(value, &self.ordered))
    }

    pub fn visit(&mut self, node: &Node<'py>, value: &Object<'py>) -> Step<Object<'py>> {
        match node {
            Node::Chain(children) => {
                let mut result = value.clone();
                for child in children {
                    result = self.visit(child, &result)?;
                }
                Ok(result)
            }
            Node::Current => Ok(value.clone()),
            Node::Field(name) => match classify(value, &self.ordered) {
                Value::Dict(dict) | Value::Ordered(dict) => {
                    Ok(dict.get_item(name)?.unwrap_or_else(|| self.none()))
                }
                Value::Other => Err(Stop::Decline),
                _ => Ok(self.none()),
            },
            Node::Literal(literal) => Ok(literal.clone()),
            Node::Index(position) => self.index(*position, value),
            Node::Slice(slice) => match classify(value, &self.ordered) {
                Value::List(list) => Ok(list.as_any().get_item(slice)?),
                Value::Other => Err(Stop::Decline),
                _ => Ok(self.none()),
            },
            Node::Comparator(compare, sides) => self.comparator(*compare, sides, value),
            Node::Or(sides) => {
                let [left, right] = &**sides;
                let matched = self.visit(left, value)?;
                if self.is_false(&matched)? {
                    self.visit(right, value)
                } else {
                    Ok(matched)
                }
            }
            Node::And(sides) => {
                let [left, right] = &**sides;
                let matched = self.visit(left, value)?;
                if self.is_false(&matched)? {
                    Ok(matched)
                } else {
                    self.visit(right, value)
                }
            }
            Node::Not(inner) => self.negate(&inner[0], value),
            Node::Expref(_) => Err(Stop::Decline),
            Node::Pair(inner) => self.visit(&inner[0], value),
            Node::Flatten(base) => {
                let base = self.visit(&base[0], value)?;
                self.flatten(&base)
            }
            Node::Projection(sides) => self.projection(sides, value),
            Node::ValueProjection(sides) => self.value_projection(sides, value),
            Node::Filter(children) => self.filter(children, value),
            Node::Call(name, arguments) => self.function(name, arguments, value),
            Node::Dict(pairs) => self.dict(pairs, value),
            Node::List(children) => {
                if value.is_none() {
                    return Ok(self.none());
                }
                let items = children
                    .iter()
                    .map(|child| self.visit(child, value))
                    .collect::<Step<Vec<_>>>()?;
                self.list(items)
            }
        }
    }

    fn function(
        &mut self,
        name: &Bound<'py, PyString>,
        arguments: &[Node<'py>],
        value: &Object<'py>,
    ) -> Step<Object<'py>> {
        let mut resolved = Vec::with_capacity(arguments.len());
        for argument in arguments {
            resolved.push(match argument {
                Node::Expref(body) => Argument::Expref(&body[0]),
                _ => Argument::Value(self.visit(argument, value)?),
            });
        }
        functions::call(self, &name.to_cow()?, &resolved)
    }

    fn index(&mut self, position: isize, value: &Object<'py>) -> Step<Object<'py>> {
        let list = match classify(value, &self.ordered) {
            Value::List(list) => list,
            Value::Other => return Err(Stop::Decline),
            _ => return Ok(self.none()),
        };
        let from_start = if position < 0 {
            list.len().checked_sub(position.unsigned_abs())
        } else {
            Some(position.unsigned_abs()).filter(|&place| place < list.len())
        };
        match from_start {
            Some(place) => Ok(list.get_item(place)?),
            None => Ok(self.none()),
        }
    }

    fn comparator(
        &mut self,
        compare: Compare,
        [first, second]: &[Node<'py>; 2],
        value: &Object<'py>,
    ) -> Step<Object<'py>> {
        let left = self.visit(first, value)?;
        let right = self.visit(second, value)?;
        let result = match compare {
            Compare::Eq => return self.boolean(equals(&left, &right, &self.ordered)?),
            Compare::Ne => return self.boolean(!equals(&left, &right, &self.ordered)?),
            _ if !(self.is_comparable(&left)? && self.is_comparable(&right)?) => {
                return Ok(self.none());
            }
            Compare::Lt => left.rich_compare(&right, pyo3::basic::CompareOp::Lt)?,
            Compare::Gt => left.rich_compare(&right, pyo3::basic::CompareOp::Gt)?,
            Compare::Lte => left.rich_compare(&right, pyo3::basic::CompareOp::Le)?,
            Compare::Gte => left.rich_compare(&right, pyo3::basic::CompareOp::Ge)?,
        };
        Ok(result)
    }

    fn is_comparable(&self, value: &Object<'py>) -> Step<bool> {
        match classify(value, &self.ordered) {
            Value::Number(_) | Value::Str(_) => Ok(true),
            Value::Other => Err(Stop::Decline),
            _ => Ok(false),
        }
    }

    fn negate(&mut self, inner: &Node<'py>, value: &Object<'py>) -> Step<Object<'py>> {
        let result = self.visit(inner, value)?;
        let kind = classify(&result, &self.ordered);
        let negated = !matches!(kind, Value::Number(_)) && is_false(&kind)?;
        self.boolean(negated)
    }

    fn flatten(&mut self, base: &Object<'py>) -> Step<Object<'py>> {
        let list = match classify(base, &self.ordered) {
            Value::List(list) => list,
            Value::Other => return Err(Stop::Decline),
            _ => return Ok(self.none()),
        };
        let mut merged = Vec::new();
        for element in list {
            self.watch.step(self.py)?;
            match classify(&element, &self.ordered) {
                Value::List(inner) => merged.extend(inner.iter()),
                Value::Other => return Err(Stop::Decline),
                _ => merged.push(element),
            }
        }
        self.list(merged)
    }

    /// The results of `each` for the elements, without those that are `None`.
    fn project(
        &mut self,
        elements: &Bound<'py, PyList>,
        condition: Option<&Node<'py>>,
        each: &Node<'py>,
    ) -> Step<Object<'py>> {
        let mut collected = Vec::new();
        for element in elements {
            self.watch.step(self.py)?;
            if let Some(condition) = condition {
                let matched = self.visit(condition, &element)?;
                if self.is_false(&matched)? {
                    continue;
                }
            }
            let current = self.visit(each, &element)?;
            if !current.is_none() {
                collected.push(current);
            }
        }
        self.list(collected)
    }

    fn projection(
        &mut self,
        [base, each]: &[Node<'py>; 2],
        value: &Object<'py>,
    ) -> Step<Object<'py>> {
        let base = self.visit(base, value)?;
        match classify(&base, &self.ordered) {
            Value::List(list) => self.project(list, None, each),
            Value::Other => Err(Stop::Decline),
            _ => Ok(self.none()),
        }
    }

    fn filter(
        &mut self,
        [base, each, condition]: &[Node<'py>; 3],
        value: &Object<'py>,
    ) -> Step<Object<'py>> {
        let base = self.visit(base, value)?;
        match classify(&base, &self.ordered) {
            Value::List(list) => self.project(list, Some(condition), each),
            Value::Other => Err(Stop::Decline),
            _ => Ok(self.none()),
        }
    }

    fn value_projection(
        &mut self,
        [base, each]: &[Node<'py>; 2],
        value: &Object<'py>,
    ) -> Step<Object<'py>> {
        let base = self.visit(base, value)?;
        let values = match classify(&base, &self.ordered) {
            Value::Dict(dict) => dict.values(),
            Value::Ordered(_) => {
                let view = base.call_method0(intern!(self.py, "values"))?;
                PyList::new(self.py, view.try_iter()?.collect::<PyResult<Vec<_>>>()?)?
            }
            Value::Other => return Err(Stop::Decline),
            _ => return Ok(self.none()),
        };
        self.project(&values, None, each)
    }

    fn dict(
        &mut self,
        pairs: &[(Bound<'py, PyString>, Node<'py>)],
        value: &Object<'py>,
    ) -> Step<Object<'py>> {
        if value.is_none() {
            return Ok(self.none());
        }
        let collected = if self.ordered_results {
            self.ordered.call0()?
        } else {
            PyDict::new(self.py).into_any()
        };
        for (key, node) in pairs {
            let found = self.visit(node, value)?;
            collected.set_item(key, found)?;
        }
        Ok(collected)
    }
}
