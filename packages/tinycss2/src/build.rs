//! Makes the Python objects.

use std::borrow::Cow;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString};

use crate::group::{Kind, Message, Part};
use crate::library::Job;
use crate::nodes::Class;
use crate::scan::{Bracket, Placed, Token, Unit};
use crate::stop::{Found, Stop, Watch};
use crate::write::{escape_string, escape_url, text};

/// Python may refuse to read longer whole numbers.
const LONGEST: usize = 600;

type Any<'py> = Bound<'py, PyAny>;

macro_rules! node {
    ($builder:expr, $class:expr, $place:expr, $($name:ident: $value:expr),* $(,)?) => {{
        let py = $builder.job.py;
        let (line, column) = $place;
        let made = $builder.job.blank($class)?;
        made.setattr(intern!(py, "source_line"), line)?;
        made.setattr(intern!(py, "source_column"), column)?;
        $(made.setattr(intern!(py, stringify!($name)), $value)?;)*
        made
    }};
}

/// Makes objects of the classes in `ast.py`.
pub struct Builder<'l, 'py> {
    job: Job<'l, 'py>,
    pub watch: Watch,
}

/// A block or a function that is not closed yet.
struct Open<'t> {
    token: &'t Placed<'t>,
    /// How many values there are before its first one.
    start: usize,
}

impl<'l, 'py> Builder<'l, 'py> {
    pub fn new(job: Job<'l, 'py>) -> Self {
        Self {
            job,
            watch: Watch::default(),
        }
    }

    /// The objects for the tokens of a text.
    pub fn tokens(&mut self, tokens: &[Placed<'_>]) -> Found<Vec<Any<'py>>> {
        let mut values = Vec::new();
        let mut open = Vec::new();
        for token in tokens {
            self.watch.step()?;
            match &token.token {
                Token::Open(_) | Token::Function(_) => open.push(Open {
                    token,
                    start: values.len(),
                }),
                Token::Close => self.close(&mut open, &mut values)?,
                _ => values.push(self.token(token)?),
            }
        }
        while !open.is_empty() {
            self.close(&mut open, &mut values)?;
        }
        Ok(values)
    }

    fn close(&self, open: &mut Vec<Open<'_>>, values: &mut Vec<Any<'py>>) -> Found<()> {
        let Open { token, start } = open.pop().ok_or(Stop::NotMine)?;
        let place = (token.line, token.column);
        let content = PyList::new(self.job.py, values.drain(start..))?;
        values.push(match &token.token {
            Token::Function(name) => {
                let (name, lower) = self.name(name);
                node!(self, Class::Function, place, name: name, lower_name: lower, arguments: content)
            }
            Token::Open(bracket) => {
                let class = match bracket {
                    Bracket::Round => Class::Round,
                    Bracket::Square => Class::Square,
                    Bracket::Curly => Class::Curly,
                };
                node!(self, class, place, content: content)
            }
            _ => return Err(Stop::NotMine),
        });
        Ok(())
    }

    /// A name and the same in lower case.
    fn name(&self, name: &str) -> (Bound<'py, PyString>, Bound<'py, PyString>) {
        let made = PyString::new(self.job.py, name);
        let lower = if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
            PyString::new(self.job.py, &name.to_ascii_lowercase())
        } else {
            made.clone()
        };
        (made, lower)
    }

    fn token(&self, token: &Placed<'_>) -> Found<Any<'py>> {
        let place = (token.line, token.column);
        Ok(match &token.token {
            Token::Space(value) => node!(self, Class::Space, place, value: value),
            Token::Comment(value) => node!(self, Class::Comment, place, value: value),
            Token::Literal(value) => node!(self, Class::Literal, place, value: value),
            Token::Ident(value) => {
                let (value, lower) = self.name(value);
                node!(self, Class::Ident, place, value: value, lower_value: lower)
            }
            Token::At(value) => {
                let (value, lower) = self.name(value);
                node!(self, Class::AtKeyword, place, value: value, lower_value: lower)
            }
            Token::Hash(value, is_identifier) => {
                node!(self, Class::Hash, place, value: &**value, is_identifier: is_identifier)
            }
            Token::Text(value, is_closed) => {
                let shown = escape_string(value, *is_closed);
                node!(self, Class::Text, place, value: &**value, representation: shown)
            }
            Token::Url(value, is_closed) => {
                let shown = escape_url(value, *is_closed);
                node!(self, Class::Url, place, value: &**value, representation: shown)
            }
            Token::Range(start, end) => {
                node!(self, Class::Range, place, start: start, end: end)
            }
            Token::Number(digits, unit) => self.number(place, digits, unit)?,
            Token::Error(kind, message) => {
                node!(self, Class::Error, place, kind: kind, message: message)
            }
            Token::Open(_) | Token::Function(_) | Token::Close => return Err(Stop::NotMine),
        })
    }

    fn number(&self, place: (usize, usize), digits: &str, unit: &Unit<'_>) -> Found<Any<'py>> {
        let value: f64 = digits.parse().map_err(|_| Stop::NotMine)?;
        let is_integer = !digits.contains(['.', 'e', 'E']);
        let whole = is_integer.then(|| self.whole(digits)).transpose()?;
        let class = match unit {
            Unit::Nothing => Class::Number,
            Unit::Percent => Class::Percentage,
            Unit::Name(_) => Class::Dimension,
        };
        let made = node!(
            self, class, place,
            value: value, int_value: whole, is_integer: is_integer, representation: digits,
        );
        if let Unit::Name(unit) = unit {
            let (unit, lower) = self.name(unit);
            made.setattr(intern!(self.job.py, "unit"), unit)?;
            made.setattr(intern!(self.job.py, "lower_unit"), lower)?;
        }
        Ok(made)
    }

    fn whole(&self, digits: &str) -> Found<Any<'py>> {
        let py = self.job.py;
        if let Ok(value) = digits.parse::<i64>() {
            return Ok(value.into_pyobject(py).map_err(PyErr::from)?.into_any());
        }
        if digits.len() > LONGEST {
            return Err(Stop::NotMine);
        }
        Ok(py.get_type::<pyo3::types::PyInt>().call1((digits,))?)
    }

    /// What matters about objects for the grouping.
    pub fn kinds(&self, values: &[Any<'py>]) -> Found<Vec<Kind>> {
        let mut kinds = Vec::with_capacity(values.len());
        let mut is_after_bang = false;
        for value in values {
            let kind = self.kind(value, is_after_bang)?;
            if !matches!(kind, Kind::Space | Kind::Comment) {
                is_after_bang = kind == Kind::Bang;
            }
            kinds.push(kind);
        }
        Ok(kinds)
    }

    fn kind(&self, value: &Any<'py>, is_after_bang: bool) -> Found<Kind> {
        let py = self.job.py;
        Ok(match self.job.class_of(value)? {
            Class::Space => Kind::Space,
            Class::Comment => Kind::Comment,
            Class::AtKeyword => Kind::AtKeyword,
            Class::Curly => Kind::Curly,
            Class::Ident if is_after_bang => {
                match &*text(value, intern!(py, "lower_value"))?.to_cow()? {
                    "important" => Kind::Important,
                    _ => Kind::Ident,
                }
            }
            Class::Ident => Kind::Ident,
            Class::Literal => match &*text(value, intern!(py, "value"))?.to_cow()? {
                ";" => Kind::Semicolon,
                ":" => Kind::Colon,
                "!" => Kind::Bang,
                "<!--" | "-->" => Kind::Html,
                _ => Kind::Other,
            },
            _ => Kind::Other,
        })
    }

    /// The object for a part of a list of tokens.
    pub fn part(&self, values: &[Any<'py>], part: Part) -> Found<Any<'py>> {
        let py = self.job.py;
        let get = |at: usize| values.get(at).ok_or(Stop::NotMine);
        let list = |range| {
            let part = values.get(range).ok_or(Stop::NotMine)?;
            Ok::<_, Stop>(PyList::new(py, part)?)
        };
        let content = |at| Ok::<_, Stop>(get(at)?.getattr(intern!(py, "content"))?);
        Ok(match part {
            Part::Empty => {
                node!(self, Class::Error, (1, 1), kind: "empty", message: "Input is empty")
            }
            Part::Token(at) => get(at)?.clone(),
            Part::AtRule {
                keyword,
                prelude,
                block,
            } => {
                let keyword = get(keyword)?;
                node!(
                    self, Class::AtRule, place(keyword)?,
                    at_keyword: keyword.getattr(intern!(py, "value"))?,
                    lower_at_keyword: keyword.getattr(intern!(py, "lower_value"))?,
                    prelude: list(prelude)?,
                    content: block.map(content).transpose()?,
                )
            }
            Part::Rule {
                first,
                prelude,
                block,
            } => {
                let place = place(get(first)?)?;
                node!(self, Class::Rule, place, prelude: list(prelude)?, content: content(block)?)
            }
            Part::Declaration {
                name,
                value,
                is_important,
            } => {
                let name = get(name)?;
                node!(
                    self, Class::Declaration, place(name)?,
                    name: name.getattr(intern!(py, "value"))?,
                    lower_name: name.getattr(intern!(py, "lower_value"))?,
                    value: list(value)?,
                    important: is_important,
                )
            }
            Part::Error { at, kind, message } => {
                let token = get(at)?;
                let message = self.message(token, message)?;
                node!(self, Class::Error, place(token)?, kind: kind, message: &*message)
            }
        })
    }

    fn message(&self, token: &Any<'py>, message: Message) -> Found<Cow<'static, str>> {
        let kind = self.job.class_of(token)?.kind();
        Ok(match message {
            Message::Fixed(text) => text.into(),
            Message::NoName => format!("Expected <ident> for declaration name, got {kind}.").into(),
            Message::Extra => {
                format!("Expected a single rule, got {kind} after the first rule.").into()
            }
        })
    }
}

/// Where a token is.
fn place<'py>(token: &Any<'py>) -> PyResult<(Any<'py>, Any<'py>)> {
    let py = token.py();
    Ok((
        token.getattr(intern!(py, "source_line"))?,
        token.getattr(intern!(py, "source_column"))?,
    ))
}
