//! The parser of `parser.py`. Whatever it rejects is declined, so that Python raises the error.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::ast;
use crate::lexer::{Kind, Token, tokenize};
use crate::stop::{Step, Stop, Watch};

/// How deep expressions may be inside each other before Python does the work.
const MAX_DEPTH: usize = 64;
const PROJECTION_STOP: u8 = 10;

type Node<'py> = Bound<'py, PyAny>;

struct Parser<'py> {
    py: Python<'py>,
    tokens: Vec<Token<'py>>,
    index: usize,
    depth: usize,
    watch: Watch,
}

fn power(kind: Kind) -> u8 {
    match kind {
        Kind::Pipe => 1,
        Kind::Or => 2,
        Kind::And => 3,
        Kind::Eq | Kind::Gt | Kind::Lt | Kind::Gte | Kind::Lte | Kind::Ne => 5,
        Kind::Flatten => 9,
        Kind::Star => 20,
        Kind::Filter => 21,
        Kind::Dot => 40,
        Kind::Not => 45,
        Kind::Lbrace => 50,
        Kind::Lbracket => 55,
        Kind::Lparen => 60,
        _ => 0,
    }
}

fn type_of<'py>(node: &Node<'py>) -> Step<Bound<'py, PyString>> {
    let node = node.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
    let kind = node
        .get_item(intern!(node.py(), "type"))?
        .ok_or(Stop::Decline)?;
    kind.cast_into::<PyString>().map_err(|_| Stop::Decline)
}

/// Adds a child to a chain that is already there, as the original does.
fn append<'py>(node: &Node<'py>, child: Node<'py>) -> Step<()> {
    let node = node.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
    let children = node
        .get_item(intern!(node.py(), "children"))?
        .ok_or(Stop::Decline)?;
    let children = children.cast_exact::<PyList>().map_err(|_| Stop::Decline)?;
    Ok(children.append(child)?)
}

/// The dictionary for an expression, or nothing if Python has to parse it.
#[pyfunction]
pub fn parse<'py>(
    py: Python<'py>,
    expression: &Bound<'py, PyString>,
    loads: &Bound<'py, PyAny>,
) -> PyResult<Option<Node<'py>>> {
    let Ok(text) = expression.to_cow() else {
        return Ok(None);
    };
    match parse_all(py, &text, loads) {
        Ok(node) => Ok(Some(node)),
        Err(Stop::Decline) => Ok(None),
        Err(Stop::Raise(error)) => Err(error),
    }
}

fn parse_all<'py>(py: Python<'py>, text: &str, loads: &Bound<'py, PyAny>) -> Step<Node<'py>> {
    let mut parser = Parser {
        py,
        tokens: tokenize(py, text, loads)?,
        index: 0,
        depth: 0,
        watch: Watch::default(),
    };
    let parsed = parser.expression(0)?;
    parser.expect(Kind::Eof)?;
    Ok(parsed)
}

impl<'py> Parser<'py> {
    fn lookahead(&self, number: usize) -> Step<Kind> {
        let token = self.tokens.get(self.index + number).ok_or(Stop::Decline)?;
        Ok(token.kind)
    }

    fn current(&self) -> Step<Kind> {
        self.lookahead(0)
    }

    /// Takes the current token and its value.
    fn advance(&mut self) -> Step<(Kind, Option<Node<'py>>)> {
        let token = self.tokens.get(self.index).ok_or(Stop::Decline)?;
        let taken = (token.kind, token.value.clone());
        self.index += 1;
        Ok(taken)
    }

    fn value(&mut self) -> Step<Node<'py>> {
        self.advance()?.1.ok_or(Stop::Decline)
    }

    fn expect(&mut self, kind: Kind) -> Step<()> {
        if self.advance()?.0 == kind {
            Ok(())
        } else {
            Err(Stop::Decline)
        }
    }

    fn expression(&mut self, binding_power: u8) -> Step<Node<'py>> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Stop::Decline);
        }
        let mut left = self.prefix()?;
        while binding_power < power(self.current()?) {
            self.watch.step(self.py)?;
            let kind = self.advance()?.0;
            left = self.infix(kind, left)?;
        }
        self.depth -= 1;
        Ok(left)
    }

    fn prefix(&mut self) -> Step<Node<'py>> {
        let py = self.py;
        let (kind, value) = self.advance()?;
        match kind {
            Kind::Literal => Ok(ast::value_first(
                py,
                "literal",
                &value.ok_or(Stop::Decline)?,
            )?),
            Kind::Unquoted => self.field(value),
            Kind::Quoted if self.current()? != Kind::Lparen => self.field(value),
            Kind::Star => self.star(),
            Kind::Filter => {
                let left = ast::identity(py)?;
                self.filter(left)
            }
            Kind::Lbrace => self.multi_select_dict(),
            Kind::Lparen => {
                let inner = self.expression(0)?;
                self.expect(Kind::Rparen)?;
                Ok(inner)
            }
            Kind::Flatten => {
                let left = ast::identity(py)?;
                self.flatten(left)
            }
            Kind::Not => self.wrap("not_expression", power(Kind::Not)),
            Kind::Lbracket => self.bracket(),
            Kind::Current => Ok(ast::node(py, "current", &[])?),
            Kind::Expref => self.wrap("expref", power(Kind::Expref)),
            _ => Err(Stop::Decline),
        }
    }

    fn infix(&mut self, kind: Kind, left: Node<'py>) -> Step<Node<'py>> {
        match kind {
            Kind::Dot => self.dot(left),
            Kind::Pipe => self.binary("pipe", kind, left),
            Kind::Or => self.binary("or_expression", kind, left),
            Kind::And => self.binary("and_expression", kind, left),
            Kind::Eq => self.comparator("eq", kind, left),
            Kind::Ne => self.comparator("ne", kind, left),
            Kind::Gt => self.comparator("gt", kind, left),
            Kind::Gte => self.comparator("gte", kind, left),
            Kind::Lt => self.comparator("lt", kind, left),
            Kind::Lte => self.comparator("lte", kind, left),
            Kind::Flatten => self.flatten(left),
            Kind::Filter => self.filter(left),
            Kind::Lbracket => self.index_or_star(left),
            Kind::Lparen => self.call(&left),
            _ => Err(Stop::Decline),
        }
    }

    fn field(&mut self, value: Option<Node<'py>>) -> Step<Node<'py>> {
        let value = value.ok_or(Stop::Decline)?;
        Ok(ast::valued(self.py, "field", &[], &value)?)
    }

    fn wrap(&mut self, kind: &str, binding_power: u8) -> Step<Node<'py>> {
        let inner = self.expression(binding_power)?;
        Ok(ast::node(self.py, kind, &[inner])?)
    }

    fn binary(&mut self, name: &str, kind: Kind, left: Node<'py>) -> Step<Node<'py>> {
        let right = self.expression(power(kind))?;
        Ok(ast::node(self.py, name, &[left, right])?)
    }

    fn comparator(&mut self, name: &str, kind: Kind, left: Node<'py>) -> Step<Node<'py>> {
        let right = self.expression(power(kind))?;
        let name = PyString::new(self.py, name).into_any();
        Ok(ast::valued(self.py, "comparator", &[left, right], &name)?)
    }

    fn star(&mut self) -> Step<Node<'py>> {
        let left = ast::identity(self.py)?;
        let right = if self.current()? == Kind::Rbracket {
            ast::identity(self.py)?
        } else {
            self.projection_rhs(power(Kind::Star))?
        };
        Ok(ast::node(self.py, "value_projection", &[left, right])?)
    }

    fn flatten(&mut self, left: Node<'py>) -> Step<Node<'py>> {
        let flat = ast::node(self.py, "flatten", &[left])?;
        let right = self.projection_rhs(power(Kind::Flatten))?;
        Ok(ast::node(self.py, "projection", &[flat, right])?)
    }

    fn filter(&mut self, left: Node<'py>) -> Step<Node<'py>> {
        let condition = self.expression(0)?;
        self.expect(Kind::Rbracket)?;
        let right = if self.current()? == Kind::Flatten {
            ast::identity(self.py)?
        } else {
            self.projection_rhs(power(Kind::Filter))?
        };
        Ok(ast::node(
            self.py,
            "filter_projection",
            &[left, right, condition],
        )?)
    }

    fn bracket(&mut self) -> Step<Node<'py>> {
        match (self.current()?, self.lookahead(1)) {
            (Kind::Number | Kind::Colon, _) => {
                let left = ast::identity(self.py)?;
                let (right, sliced) = self.index_expression()?;
                self.project_if_slice(left, right, sliced)
            }
            (Kind::Star, Ok(Kind::Rbracket)) => {
                self.index += 2;
                let left = ast::identity(self.py)?;
                let right = self.projection_rhs(power(Kind::Star))?;
                Ok(ast::node(self.py, "projection", &[left, right])?)
            }
            _ => self.multi_select_list(),
        }
    }

    /// An index or a slice, and whether it is a slice.
    fn index_expression(&mut self) -> Step<(Node<'py>, bool)> {
        if self.current()? == Kind::Colon || self.lookahead(1)? == Kind::Colon {
            return Ok((self.slice()?, true));
        }
        let value = self.value()?;
        let node = ast::value_first(self.py, "index", &value)?;
        self.expect(Kind::Rbracket)?;
        Ok((node, false))
    }

    fn slice(&mut self) -> Step<Node<'py>> {
        let none = self.py.None().into_bound(self.py);
        let mut parts = [none.clone(), none.clone(), none];
        let mut index = 0;
        while self.current()? != Kind::Rbracket && index < 3 {
            match self.current()? {
                Kind::Colon => {
                    index += 1;
                    if index == 3 {
                        return Err(Stop::Decline);
                    }
                    self.index += 1;
                }
                Kind::Number => {
                    let value = self.value()?;
                    *parts.get_mut(index).ok_or(Stop::Decline)? = value;
                }
                _ => return Err(Stop::Decline),
            }
        }
        self.expect(Kind::Rbracket)?;
        Ok(ast::node(self.py, "slice", &parts)?)
    }

    fn project_if_slice(
        &mut self,
        left: Node<'py>,
        right: Node<'py>,
        sliced: bool,
    ) -> Step<Node<'py>> {
        let chain = ast::node(self.py, "index_expression", &[left, right])?;
        if !sliced {
            return Ok(chain);
        }
        let rest = self.projection_rhs(power(Kind::Star))?;
        Ok(ast::node(self.py, "projection", &[chain, rest])?)
    }

    fn index_or_star(&mut self, left: Node<'py>) -> Step<Node<'py>> {
        if matches!(self.current()?, Kind::Number | Kind::Colon) {
            let (right, sliced) = self.index_expression()?;
            if type_of(&left)?.to_cow()? == "index_expression" {
                append(&left, right)?;
                return Ok(left);
            }
            return self.project_if_slice(left, right, sliced);
        }
        self.expect(Kind::Star)?;
        self.expect(Kind::Rbracket)?;
        let right = self.projection_rhs(power(Kind::Star))?;
        Ok(ast::node(self.py, "projection", &[left, right])?)
    }

    fn dot(&mut self, left: Node<'py>) -> Step<Node<'py>> {
        if self.current()? == Kind::Star {
            self.index += 1;
            let right = self.projection_rhs(power(Kind::Dot))?;
            return Ok(ast::node(self.py, "value_projection", &[left, right])?);
        }
        let right = self.dot_rhs(power(Kind::Dot))?;
        if type_of(&left)?.to_cow()? == "subexpression" {
            append(&left, right)?;
            return Ok(left);
        }
        Ok(ast::node(self.py, "subexpression", &[left, right])?)
    }

    fn call(&mut self, left: &Node<'py>) -> Step<Node<'py>> {
        if type_of(left)?.to_cow()? != "field" {
            return Err(Stop::Decline);
        }
        let left = left.cast_exact::<PyDict>().map_err(|_| Stop::Decline)?;
        let name = left
            .get_item(intern!(self.py, "value"))?
            .ok_or(Stop::Decline)?;
        let mut arguments = Vec::new();
        while self.current()? != Kind::Rparen {
            let argument = self.expression(0)?;
            if self.current()? == Kind::Comma {
                self.index += 1;
            }
            arguments.push(argument);
        }
        self.expect(Kind::Rparen)?;
        Ok(ast::valued(
            self.py,
            "function_expression",
            &arguments,
            &name,
        )?)
    }

    fn multi_select_list(&mut self) -> Step<Node<'py>> {
        let mut items = vec![self.expression(0)?];
        while self.current()? != Kind::Rbracket {
            self.expect(Kind::Comma)?;
            items.push(self.expression(0)?);
        }
        self.index += 1;
        Ok(ast::node(self.py, "multi_select_list", &items)?)
    }

    fn multi_select_dict(&mut self) -> Step<Node<'py>> {
        let mut pairs = Vec::new();
        loop {
            let (kind, name) = self.advance()?;
            if !matches!(kind, Kind::Quoted | Kind::Unquoted) {
                return Err(Stop::Decline);
            }
            self.expect(Kind::Colon)?;
            let value = self.expression(0)?;
            let name = name.ok_or(Stop::Decline)?;
            pairs.push(ast::valued(self.py, "key_val_pair", &[value], &name)?);
            match self.current()? {
                Kind::Comma => self.index += 1,
                Kind::Rbrace => {
                    self.index += 1;
                    break;
                }
                _ => {}
            }
        }
        Ok(ast::node(self.py, "multi_select_dict", &pairs)?)
    }

    fn dot_rhs(&mut self, binding_power: u8) -> Step<Node<'py>> {
        match self.current()? {
            Kind::Quoted | Kind::Unquoted | Kind::Star => self.expression(binding_power),
            Kind::Lbracket => {
                self.index += 1;
                self.multi_select_list()
            }
            Kind::Lbrace => {
                self.index += 1;
                self.multi_select_dict()
            }
            _ => Err(Stop::Decline),
        }
    }

    fn projection_rhs(&mut self, binding_power: u8) -> Step<Node<'py>> {
        match self.current()? {
            kind if power(kind) < PROJECTION_STOP => Ok(ast::identity(self.py)?),
            Kind::Lbracket | Kind::Filter => self.expression(binding_power),
            Kind::Dot => {
                self.index += 1;
                self.dot_rhs(binding_power)
            }
            _ => Err(Stop::Decline),
        }
    }
}
