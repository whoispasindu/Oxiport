//! Encodings that HTML, XML and Python source declare.

use pyo3::PyResult;

use crate::bytes::Counts;
use crate::declarations::{self, coding, ebcdic};
use crate::decode::{self, Decoder};
use crate::found::{CERTAIN, Found};
use crate::host::Host;
use crate::multibyte::Codec;
use crate::structure::Structure;
use crate::tables::{Encodings, Id};

/// Declarations have to be within this many bytes.
const SCANNED: usize = 4096;

const MAINFRAME: i64 = 32;

const UTF_8: Id = Id::named("utf-8");
const LATIN_1: Id = Id::named("iso8859-1");
const CP1252: Id = Id::named("cp1252");
const EUC_KR: Id = Id::named("euc_kr");
const SHIFT_JIS_2004: Id = Id::named("shift_jis_2004");
const CP932: Id = Id::named("cp932");
const CP949: Id = Id::named("cp949");

/// Text that has one of these encodings cannot declare it in ASCII.
const CONTRADICTIONS: [Id; 6] = [
    Id::named("utf-16"),
    Id::named("utf-16-be"),
    Id::named("utf-16-le"),
    Id::named("utf-32"),
    Id::named("utf-32-be"),
    Id::named("utf-32-le"),
];

const HTML: &str = "text/html";
const XML: &str = "text/xml";
const PYTHON: &str = "text/x-python";

/// The input, and what Python has to do.
struct Document<'a, 'h, 'py> {
    host: &'a Host<'h, 'py>,
    counts: &'a Counts,
    data: &'a [u8],
}

/// Finds the first declared encoding that can decode the bytes.
pub fn detect(host: &Host, data: &[u8], counts: &Counts) -> PyResult<Option<Found>> {
    let document = Document { host, counts, data };
    let head = document.head();
    if counts.has(b'<') {
        let head = declarations::without_comments(head);
        if let Some(name) = declarations::xml(&head)
            && !name.is_empty()
            && let Some(found) = document.declared(document.markup(name)?, XML)?
        {
            return Ok(Some(found));
        }
        for name in declarations::html(&head) {
            if let Some(found) = document.declared(document.markup(name)?, HTML)? {
                return Ok(Some(found));
            }
        }
    }
    if counts.has(ebcdic::LESS_THAN) {
        for (name, is_xml) in ebcdic::declarations(head) {
            let encoding = document.lookup(&name)?;
            let mime = if is_xml { XML } else { HTML };
            if let Some(id) = encoding.filter(|id| id.info().era & MAINFRAME != 0)
                && decode::can_all(host, id, counts)?
            {
                return Ok(Some(answer(id, mime)));
            }
        }
    }
    if counts.has(b'#')
        && let Some(name) = coding::declaration(head)
    {
        return document.declared(document.source(name)?, PYTHON);
    }
    Ok(None)
}

fn answer(encoding: Id, mime: &'static str) -> Found {
    Found {
        mime: Some(mime),
        ..Found::new(encoding, CERTAIN)
    }
}

/// Returns the larger encoding that is used for one, and the codec that users see for it.
fn superset(encoding: Id) -> Option<(Decoder, Id)> {
    match encoding {
        SHIFT_JIS_2004 => Some((Decoder::Multi(Codec::SHIFT_JIS), CP932)),
        EUC_KR => Some((Decoder::of(EUC_KR), CP949)),
        _ => None,
    }
}

impl Document<'_, '_, '_> {
    fn head(&self) -> &[u8] {
        &self.data[..self.data.len().min(SCANNED)]
    }

    fn lookup(&self, name: &str) -> PyResult<Option<Id>> {
        match Id::labelled(&name.to_ascii_lowercase()) {
            Some(id) => Ok(Some(id)),
            None => self.host.lookup(name),
        }
    }

    /// Returns the encoding for a name in HTML or XML.
    fn markup(&self, name: &str) -> PyResult<Option<Id>> {
        if name.eq_ignore_ascii_case("x-user-defined") {
            return Ok(Some(CP1252));
        }
        let encoding = self.lookup(name)?;
        let is_wrong = encoding.is_some_and(|id| CONTRADICTIONS.contains(&id));
        Ok(if is_wrong { Some(UTF_8) } else { encoding })
    }

    /// Returns the encoding for a name in Python source, which Python shortens first.
    fn source(&self, name: &str) -> PyResult<Option<Id>> {
        let short = name[..name.len().min(12)]
            .to_ascii_lowercase()
            .replace('_', "-");
        let is = |known: &str| {
            let rest = short.strip_prefix(known);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        };
        if is("utf-8") {
            Ok(Some(UTF_8))
        } else if is("latin-1") || is("iso-8859-1") || is("iso-latin-1") {
            Ok(Some(LATIN_1))
        } else {
            self.lookup(name)
        }
    }

    /// Returns the declared encoding, or the larger one that is used for it, if it can decode the bytes.
    fn declared(&self, encoding: Option<Id>, mime: &'static str) -> PyResult<Option<Found>> {
        let Some(encoding) = encoding else {
            return Ok(None);
        };
        if decode::can_all(self.host, encoding, self.counts)? {
            return Ok(Some(answer(encoding, mime)));
        }
        if let Some((_, larger)) = superset(encoding)
            && decode::can_all(self.host, larger, self.counts)?
        {
            return Ok(Some(answer(larger, mime)));
        }
        Ok(None)
    }
}

/// Returns the larger encoding for a declared one if the bytes fit it better.
pub fn promote(
    host: &Host,
    data: &[u8],
    counts: &Counts,
    found: Found,
    allowed: Encodings,
) -> PyResult<Found> {
    let Some(encoding) = found.encoding else {
        return Ok(found);
    };
    let Some((shown, larger)) = superset(encoding).filter(|(_, id)| allowed.has(*id)) else {
        return Ok(found);
    };
    let head = &data[..data.len().min(SCANNED)];
    let ratio = |id: Id| Structure::of(head, id).map_or(0.0, |structure| structure.ratio);
    let is_better = ratio(larger) > ratio(encoding);
    if !is_better && decode::with(host, shown, counts)? == Some(true) {
        return Ok(found);
    }
    Ok(if decode::can_all(host, larger, counts)? {
        Found {
            encoding: Some(larger),
            ..found
        }
    } else {
        found
    })
}
