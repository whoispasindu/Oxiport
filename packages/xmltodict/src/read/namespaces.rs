//! Puts namespaces in front of names, as expat does.

use std::borrow::Cow;

use crate::read::scanner::{Attribute, Odd};

const XML: &str = "http://www.w3.org/XML/1998/namespace";
const MOST_BINDINGS: usize = 256;
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

struct Binding<'a> {
    depth: usize,
    prefix: &'a str,
    uri: Option<Cow<'a, str>>,
}

/// The namespaces that count at a place in the document.
pub struct Namespaces<'a> {
    separator: char,
    bindings: Vec<Binding<'a>>,
}

impl<'a> Namespaces<'a> {
    /// Knows only the namespace of `xml:`.
    pub fn new(separator: char) -> Self {
        let xml = Binding {
            depth: 0,
            prefix: "xml",
            uri: Some(Cow::Borrowed(XML)),
        };
        Self {
            separator,
            bindings: vec![xml],
        }
    }

    /// Takes the declarations out of the attributes of a start tag and names the other attributes in full.
    pub fn open(
        &mut self,
        depth: usize,
        attributes: &mut Vec<Attribute<'a>>,
        declarations: &mut Vec<(&'a str, Option<Cow<'a, str>>)>,
    ) -> Result<(), Odd> {
        let mut others = Vec::with_capacity(attributes.len());
        for (name, value) in attributes.drain(..) {
            let Cow::Borrowed(name) = name else {
                return Err(Odd);
            };
            let prefix = match split(name)? {
                (None, "xmlns") => "",
                (Some("xmlns"), prefix) => prefix,
                _ => {
                    others.push((name, value));
                    continue;
                }
            };
            let uri = self.checked(prefix, value)?;
            declarations.push((prefix, uri.clone()));
            self.bindings.push(Binding { depth, prefix, uri });
            if self.bindings.len() > MOST_BINDINGS {
                return Err(Odd);
            }
        }
        for (name, value) in others {
            let name = match split(name)? {
                (None, _) => Cow::Borrowed(name),
                (Some(prefix), local) => self.full(prefix, local)?,
            };
            attributes.push((name, value));
        }
        Ok(())
    }

    fn checked(&self, prefix: &str, uri: Cow<'a, str>) -> Result<Option<Cow<'a, str>>, Odd> {
        let is_reserved = matches!(prefix, "xml" | "xmlns") || matches!(&*uri, XML | XMLNS);
        let is_ambiguous = self.separator != ':' && uri.contains(self.separator);
        match (is_reserved || is_ambiguous, prefix, &*uri) {
            (true, ..) => Err(Odd),
            (_, "", "") => Ok(None),
            (_, _, "") => Err(Odd),
            _ => Ok(Some(uri)),
        }
    }

    /// Names an element in full.
    pub fn element(&self, name: &'a str) -> Result<Cow<'a, str>, Odd> {
        match split(name)? {
            (Some(prefix), local) => self.full(prefix, local),
            (None, local) => match self.find("") {
                Some(Some(uri)) => Ok(self.join(uri, local)),
                _ => Ok(Cow::Borrowed(name)),
            },
        }
    }

    /// Forgets the declarations of an element.
    pub fn close(&mut self, depth: usize) {
        while self.bindings.pop_if(|last| last.depth == depth).is_some() {}
    }

    fn full(&self, prefix: &str, local: &str) -> Result<Cow<'a, str>, Odd> {
        let uri = self.find(prefix).flatten().ok_or(Odd)?;
        Ok(self.join(uri, local))
    }

    fn find(&self, prefix: &str) -> Option<Option<&str>> {
        let binding = self.bindings.iter().rfind(|each| each.prefix == prefix)?;
        Some(binding.uri.as_deref())
    }

    fn join(&self, uri: &str, local: &str) -> Cow<'a, str> {
        Cow::Owned(format!("{uri}{}{local}", self.separator))
    }
}

fn split(name: &str) -> Result<(Option<&str>, &str), Odd> {
    let Some((prefix, local)) = name.split_once(':') else {
        return Ok((None, name));
    };
    let starts_well = crate::chars::name_length(local) == local.len();
    if prefix.is_empty() || local.is_empty() || local.contains(':') || !starts_well {
        return Err(Odd);
    }
    Ok((Some(prefix), local))
}
