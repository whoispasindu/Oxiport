//! Encodings that HTML, XML, CSS and Python source declare.

use std::borrow::Cow;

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

/// Browsers read no page with these, so nobody means them. Text that has them is found by its escape sequences.
const IGNORED: [Id; 2] = [Id::named("utf-7"), Id::named("hz")];

/// Names of UTF-16 that Python does not know.
const UTF_16_NAMES: [&str; 6] = [
    "csunicode",
    "iso-10646-ucs-2",
    "ucs-2",
    "unicode",
    "unicodefeff",
    "unicodefffe",
];

/// The kinds of documents that declare their encoding.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Css,
    Xml,
    Html,
    Mainframe { is_xml: bool },
    Python,
}

impl Kind {
    fn mime(self) -> &'static str {
        match self {
            Self::Css => "text/css",
            Self::Xml | Self::Mainframe { is_xml: true } => "text/xml",
            Self::Html | Self::Mainframe { is_xml: false } => "text/html",
            Self::Python => "text/x-python",
        }
    }
}

/// What a declaration says about the bytes.
enum Verdict {
    Answer(Id),
    /// The encoding fits, but the caller does not want it.
    Unwanted,
    Wrong,
}

/// The input, and what the caller wants.
struct Document<'a, 'h, 'py> {
    host: &'a Host<'h, 'py>,
    counts: &'a Counts,
    data: &'a [u8],
    allowed: Encodings,
}

/// Returns the first declared encoding that fits. Text that is known to be UTF-8 stays UTF-8.
pub fn detect(
    host: &Host,
    data: &[u8],
    counts: &Counts,
    allowed: Encodings,
    utf8: Option<Found>,
) -> PyResult<Option<Found>> {
    let document = Document {
        host,
        counts,
        data,
        allowed,
    };
    let head = document.head();
    let text = if counts.has(b'<') {
        declarations::without_comments(head)
    } else {
        Cow::Borrowed(&[][..])
    };
    let mut wrong = Encodings::default();
    for (name, kind) in names(data, head, &text, counts) {
        let Some(encoding) = document.encoding(&name, kind)? else {
            continue;
        };
        if wrong.has(encoding) {
            continue;
        }
        match document.verdict(encoding)? {
            Verdict::Answer(id) => {
                let found = utf8.filter(|it| it.encoding != Some(id));
                return Ok(Some(Found {
                    mime: Some(kind.mime()),
                    ..found.unwrap_or(Found::new(id, CERTAIN))
                }));
            }
            Verdict::Unwanted => return Ok(None),
            Verdict::Wrong => wrong.add(encoding),
        }
    }
    Ok(None)
}

/// Returns the declared names in the order in which the original looks at them.
fn names<'a>(
    data: &'a [u8],
    head: &'a [u8],
    text: &'a [u8],
    counts: &Counts,
) -> impl Iterator<Item = (Cow<'a, str>, Kind)> {
    let (is_mainframe, is_python) = (counts.has(ebcdic::LESS_THAN), counts.has(b'#'));
    let css = declarations::css(data).map(|name| (Cow::Borrowed(name), Kind::Css));
    let xml = declarations::xml(text).map(|name| (Cow::Borrowed(name), Kind::Xml));
    let html = declarations::html(text).map(|name| (Cow::Borrowed(name), Kind::Html));
    let mainframe = std::iter::once_with(move || is_mainframe.then(|| ebcdic::declarations(head)));
    let mainframe = mainframe.flatten().flatten();
    let mainframe = mainframe.map(|(name, is_xml)| (Cow::Owned(name), Kind::Mainframe { is_xml }));
    let python = std::iter::once_with(move || {
        let name = is_python.then(|| coding::declaration(head)).flatten();
        name.map(|name| (Cow::Borrowed(name), Kind::Python))
    });
    let styled = css.into_iter().chain(xml).chain(html);
    styled.chain(mainframe).chain(python.flatten())
}

/// Returns the larger encoding that is used for one, and the codec that users see for the smaller one.
fn superset(encoding: Id) -> Option<(Decoder, Id)> {
    match encoding {
        SHIFT_JIS_2004 => Some((Decoder::Multi(Codec::SHIFT_JIS), CP932)),
        EUC_KR => Some((Decoder::of(EUC_KR), CP949)),
        _ => None,
    }
}

/// Whether text in this encoding cannot have declarations that can be read as ASCII.
fn is_contradiction(encoding: Id) -> bool {
    CONTRADICTIONS.contains(&encoding)
}

/// Whether a declaration in ASCII cannot mean this encoding.
fn is_ignored(encoding: Id) -> bool {
    IGNORED.contains(&encoding) || encoding.info().era & MAINFRAME != 0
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

    /// Returns the encoding that a name in a document means.
    fn encoding(&self, name: &str, kind: Kind) -> PyResult<Option<Id>> {
        match kind {
            Kind::Css | Kind::Xml if name.is_empty() => Ok(None),
            Kind::Css | Kind::Xml | Kind::Html => self.markup(name),
            Kind::Python => self.source(name),
            Kind::Mainframe { .. } => {
                let encoding = self.lookup(name)?;
                Ok(encoding.filter(|id| id.info().era & MAINFRAME != 0))
            }
        }
    }

    /// Returns the encoding for a name in HTML, XML or CSS.
    fn markup(&self, name: &str) -> PyResult<Option<Id>> {
        let short = name.to_ascii_lowercase();
        if short == "x-user-defined" {
            return Ok(Some(CP1252));
        }
        if UTF_16_NAMES.contains(&short.as_str()) {
            return Ok(Some(UTF_8));
        }
        let encoding = self.lookup(name)?.filter(|id| !is_ignored(*id));
        Ok(encoding.map(|id| if is_contradiction(id) { UTF_8 } else { id }))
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
            let encoding = self.lookup(name)?;
            Ok(encoding.filter(|id| !is_ignored(*id) && !is_contradiction(*id)))
        }
    }

    fn can_decode(&self, encoding: Id) -> PyResult<bool> {
        decode::can_all(self.host, encoding, self.counts)
    }

    /// Finds out whether the declared encoding fits, or the larger one that is used for it.
    fn verdict(&self, encoding: Id) -> PyResult<Verdict> {
        let is_wanted = self.allowed.has(encoding);
        let Some((shown, larger)) = superset(encoding) else {
            return Ok(match self.can_decode(encoding)? {
                true if is_wanted => Verdict::Answer(encoding),
                true => Verdict::Unwanted,
                false => Verdict::Wrong,
            });
        };
        let is_larger_wanted = self.allowed.has(larger);
        if is_wanted && is_larger_wanted {
            return self.better(encoding, shown, larger);
        }
        if self.can_decode(encoding)? {
            return Ok(if is_wanted {
                Verdict::Answer(encoding)
            } else {
                Verdict::Unwanted
            });
        }
        Ok(match self.can_decode(larger)? {
            true if is_larger_wanted => Verdict::Answer(larger),
            true => Verdict::Unwanted,
            false => Verdict::Wrong,
        })
    }

    /// Chooses the encoding that the bytes fit better. The codec that users see has to decode them.
    fn better(&self, encoding: Id, shown: Decoder, larger: Id) -> PyResult<Verdict> {
        let ratio = |id| Structure::of(self.head(), id).map_or(0.0, |structure| structure.ratio);
        if ratio(larger) <= ratio(encoding)
            && decode::with(self.host, shown, self.counts)? == Some(true)
        {
            return Ok(Verdict::Answer(encoding));
        }
        for id in [larger, encoding] {
            if self.can_decode(id)? {
                return Ok(Verdict::Answer(id));
            }
        }
        Ok(Verdict::Wrong)
    }
}
