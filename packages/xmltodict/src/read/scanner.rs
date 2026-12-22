//! Splits a well-formed document into tags and text.

use std::borrow::Cow;
use std::collections::HashSet;

use crate::read::cursor::Cursor;
use crate::read::namespaces::Namespaces;
use crate::read::{prolog, value};
use crate::stop::Stop;

const FEW_ATTRIBUTES: usize = 12;

/// Something that only expat judges, such as a mistake in the document.
#[derive(Debug)]
pub struct Odd;

impl From<Odd> for Stop {
    fn from(_: Odd) -> Self {
        Self::LeaveToPython
    }
}

/// A piece of a document.
pub enum Event<'a> {
    /// A start tag, with its attributes in the scanner.
    Start(Cow<'a, str>),
    /// An end tag.
    End(Cow<'a, str>),
    /// Text or a part of it.
    Text(Cow<'a, str>),
    /// A comment.
    Comment(Cow<'a, str>),
}

/// A name and its value.
pub type Attribute<'a> = (Cow<'a, str>, Cow<'a, str>);

#[derive(PartialEq)]
enum Stage {
    Start,
    AfterDocumentType,
    AfterRoot,
}

/// Reads a document piece by piece.
pub struct Scanner<'a> {
    cursor: Cursor<'a>,
    open: Vec<&'a str>,
    stage: Stage,
    is_empty_element: bool,
    wants_comments: bool,
    namespaces: Option<Namespaces<'a>>,
    /// The attributes of the last start tag.
    pub attributes: Vec<Attribute<'a>>,
    /// The namespaces that the last start tag declares.
    pub declarations: Vec<(&'a str, Option<Cow<'a, str>>)>,
}

impl<'a> Scanner<'a> {
    /// Starts at the beginning of a document. Names get their namespaces, joined by the separator if there is one.
    pub fn new(
        text: &'a str,
        is_utf8: bool,
        separator: Option<char>,
        wants_comments: bool,
    ) -> Result<Self, Odd> {
        let mut cursor = Cursor { rest: text };
        prolog::declaration(&mut cursor, is_utf8)?;
        Ok(Self {
            cursor,
            open: Vec::new(),
            stage: Stage::Start,
            is_empty_element: false,
            wants_comments,
            namespaces: separator.map(Namespaces::new),
            attributes: Vec::new(),
            declarations: Vec::new(),
        })
    }

    /// Reads the next piece.
    pub fn next(&mut self) -> Result<Option<Event<'a>>, Odd> {
        if self.is_empty_element {
            self.is_empty_element = false;
            return self.close().map(Some);
        }
        loop {
            if self.open.is_empty() {
                self.cursor.space();
                if self.cursor.rest.is_empty() && self.stage == Stage::AfterRoot {
                    return Ok(None);
                }
            }
            let event = match self.cursor.rest.as_bytes() {
                [b'<', b'/', ..] => Some(self.end_tag()?),
                [b'<', b'!', ..] => self.declaration()?,
                [b'<', b'?', ..] => self.instruction()?,
                [b'<', ..] => Some(self.start_tag()?),
                _ => Some(self.text()?),
            };
            if event.is_some() {
                return Ok(event);
            }
        }
    }

    fn text(&mut self) -> Result<Event<'a>, Odd> {
        if self.open.is_empty() {
            return Err(Odd);
        }
        let length = self.cursor.rest.find('<').ok_or(Odd)?;
        Ok(Event::Text(value::text(self.cursor.take(length)?)?))
    }

    fn declaration(&mut self) -> Result<Option<Event<'a>>, Odd> {
        if self.cursor.eat("<!--") {
            let comment = value::raw(self.cursor.until("--")?)?;
            self.cursor.expect(">")?;
            return Ok(self.wants_comments.then_some(Event::Comment(comment)));
        }
        if !self.open.is_empty() {
            self.cursor.expect("<![CDATA[")?;
            let text = value::raw(self.cursor.until("]]>")?)?;
            return Ok((!text.is_empty()).then_some(Event::Text(text)));
        }
        if self.stage != Stage::Start {
            return Err(Odd);
        }
        self.stage = Stage::AfterDocumentType;
        self.cursor.expect("<!DOCTYPE")?;
        prolog::document_type(&mut self.cursor, self.namespaces.is_some())?;
        Ok(None)
    }

    fn instruction(&mut self) -> Result<Option<Event<'a>>, Odd> {
        self.cursor.expect("<?")?;
        let target = self.cursor.name()?;
        if target.eq_ignore_ascii_case("xml") || (target.contains(':') && self.namespaces.is_some())
        {
            return Err(Odd);
        }
        if self.cursor.space() {
            value::raw(self.cursor.until("?>")?)?;
        } else {
            self.cursor.expect("?>")?;
        }
        Ok(None)
    }

    fn start_tag(&mut self) -> Result<Event<'a>, Odd> {
        if self.stage == Stage::AfterRoot {
            return Err(Odd);
        }
        self.cursor.expect("<")?;
        let name = self.cursor.name()?;
        self.attributes.clear();
        loop {
            let spaced = self.cursor.space();
            if self.cursor.eat(">") {
                break;
            }
            if self.cursor.eat("/>") {
                self.is_empty_element = true;
                break;
            }
            if !spaced {
                return Err(Odd);
            }
            let attribute = self.cursor.name()?;
            self.cursor.equals()?;
            let value = value::attribute(self.cursor.quoted()?)?;
            self.attributes.push((Cow::Borrowed(attribute), value));
        }
        check_distinct(&self.attributes)?;
        self.open.push(name);
        self.declarations.clear();
        let Some(namespaces) = &mut self.namespaces else {
            return Ok(Event::Start(Cow::Borrowed(name)));
        };
        let depth = self.open.len();
        namespaces.open(depth, &mut self.attributes, &mut self.declarations)?;
        check_distinct(&self.attributes)?;
        Ok(Event::Start(namespaces.element(name)?))
    }

    fn end_tag(&mut self) -> Result<Event<'a>, Odd> {
        self.cursor.expect("</")?;
        self.cursor.expect(self.open.last().ok_or(Odd)?)?;
        self.cursor.space();
        self.cursor.expect(">")?;
        self.close()
    }

    fn close(&mut self) -> Result<Event<'a>, Odd> {
        let depth = self.open.len();
        let name = self.open.pop().ok_or(Odd)?;
        if self.open.is_empty() {
            self.stage = Stage::AfterRoot;
        }
        match &mut self.namespaces {
            None => Ok(Event::End(Cow::Borrowed(name))),
            Some(namespaces) => {
                let name = namespaces.element(name)?;
                namespaces.close(depth);
                Ok(Event::End(name))
            }
        }
    }
}

fn check_distinct(attributes: &[Attribute<'_>]) -> Result<(), Odd> {
    let is_distinct = if attributes.len() <= FEW_ATTRIBUTES {
        let mut later = attributes.iter();
        std::iter::from_fn(|| later.next().map(|(name, _)| (name, later.clone())))
            .all(|(name, mut later)| later.all(|(other, _)| other != name))
    } else {
        let mut seen = HashSet::with_capacity(attributes.len());
        attributes.iter().all(|(name, _)| seen.insert(name))
    };
    if is_distinct { Ok(()) } else { Err(Odd) }
}
