//! Runs all stages of the detection in the order of the original.

use pyo3::PyResult;

use crate::bytes::Counts;
use crate::corrections::{self, Evidence};
use crate::decode::{self, Decoder};
use crate::found::{CERTAIN, Found};
use crate::host::Host;
use crate::rank::{rank, sort};
use crate::structure::Structure;
use crate::tables::{ART, Encodings, Id};
use crate::{escape, language, magic, marks, markup, plain, wide};

/// The bytes that the ranking is corrected with.
pub const EVIDENCE: usize = 256 * 1024;

/// The bytes that the models score.
const SCORED: usize = 16384;

const LIKELY_STRUCTURE: f64 = 0.85;
const LIKELY_COVERAGE: f64 = 0.95;
const MIN_RATIO: f64 = 0.05;
const MIN_HIGH: usize = 2;
const MIN_COVERAGE: f64 = 0.35;
const MIN_LEADS: usize = 4;
const LEADS_MIN_HIGH: usize = 16;

const FALLBACK_CONFIDENCE: f64 = 0.10;
const BINARY: &str = "application/octet-stream";
const TEXT: &str = "text/plain";
const UTF_7: Id = Id::named("utf-7");
const UTF_8: Id = Id::named("utf-8");

/// What the caller wants.
pub struct Request {
    pub allowed: Encodings,
    pub no_match: Option<Id>,
    pub empty: Option<Id>,
    pub is_full: bool,
    pub is_truncated: bool,
}

/// All answers, best first, and the argument whose encoding the caller has excluded.
pub struct Outcome {
    pub found: Vec<Found>,
    pub excluded: Option<&'static str>,
}

/// Finds the encoding. If only the first answer is needed, the others may be incomplete.
pub fn run(host: &Host, data: &[u8], request: &Request, is_first: bool) -> PyResult<Outcome> {
    let mut outcome = answers(host, data, request)?;
    let found = &mut outcome.found;
    if is_first {
        found.truncate(1);
    }
    language::fill(host, data, found)?;
    for answer in found {
        answer.language = answer.language.filter(|language| *language != ART);
        let default = if answer.encoding.is_some() {
            TEXT
        } else {
            BINARY
        };
        answer.mime.get_or_insert(default);
        answer.confidence = answer.confidence.min(1.0);
    }
    Ok(outcome)
}

impl Request {
    fn fallback(&self, wanted: Option<Id>, argument: &'static str) -> Outcome {
        let encoding = wanted.filter(|id| self.allowed.has(*id));
        Outcome {
            found: vec![Found {
                encoding,
                confidence: encoding.map_or(0.0, |_| FALLBACK_CONFIDENCE),
                language: None,
                mime: None,
            }],
            excluded: (encoding != wanted).then_some(argument),
        }
    }

    fn no_match(&self) -> Outcome {
        self.fallback(self.no_match, "no_match_encoding")
    }

    fn allows(&self, found: &Found) -> bool {
        found.encoding.is_some_and(|id| self.allowed.has(id))
    }
}

fn answers(host: &Host, data: &[u8], request: &Request) -> PyResult<Outcome> {
    if data.is_empty() {
        return Ok(request.fallback(request.empty, "empty_input_encoding"));
    }
    let counts = host.free(data.len(), || Counts::of(data))?;
    let (is_utf8, certain) = certain(host, data, &counts, request)?;
    if let Some(found) = certain {
        return Ok(Outcome {
            found: vec![found],
            excluded: None,
        });
    }
    likely(host, data, &counts, request, is_utf8)
}

/// Looks for marks, patterns and declarations. Also tells whether the bytes are UTF-8.
fn certain(
    host: &Host,
    data: &[u8],
    counts: &Counts,
    request: &Request,
) -> PyResult<(bool, Option<Found>)> {
    let is_allowed = |found: &Found| request.allows(found);
    let declared = |utf8| markup::detect(host, data, counts, request.allowed, utf8);
    let mark = marks::detect(host, data, counts, request.is_truncated)?;
    if let Some(found) = mark.filter(is_allowed) {
        let is_ascii = found.encoding == Some(UTF_7);
        let better = if is_ascii { declared(None)? } else { None };
        return Ok((false, better.or(Some(found))));
    }
    if let Some(found) = wide::detect(host, data, counts)?.filter(is_allowed)
        && let Some(encoding) = found.encoding
        && decode::can_all(host, encoding, counts)?
    {
        return Ok((false, magic::detect_in_wide(data).or(Some(found))));
    }
    if let Some(found) = escape::detect(host, data, counts)?.filter(is_allowed) {
        let better = declared(None)?.filter(|it| !(is_iso_2022(it) && is_iso_2022(&found)));
        return Ok((false, better.or(Some(found))));
    }
    if let Some(found) = magic::detect(data) {
        return Ok((false, Some(found)));
    }
    let ascii = plain::ascii(data.len(), counts);
    let (is_utf8, utf8) = if counts.high() == 0 {
        (true, None)
    } else {
        host.free(data.len(), || plain::utf8(data))?
    };
    if utf8.is_none() && ascii.is_none() && plain::is_binary(data.len(), counts) {
        return Ok((is_utf8, Some(Found::file(BINARY, CERTAIN))));
    }
    let utf8 = utf8.filter(is_allowed);
    if let Some(found) = declared(utf8)? {
        return Ok((is_utf8, Some(found)));
    }
    Ok((is_utf8, ascii.filter(is_allowed).or(utf8)))
}

fn is_iso_2022(found: &Found) -> bool {
    let name = found.encoding.map(|id| id.info().name);
    name.is_some_and(|name| name.starts_with("iso2022"))
}

/// Scores the encodings that can decode the bytes.
fn likely(
    host: &Host,
    data: &[u8],
    counts: &Counts,
    request: &Request,
    is_utf8: bool,
) -> PyResult<Outcome> {
    let is_long = data.len() > EVIDENCE;
    let evidence = &data[..data.len().min(EVIDENCE)];
    let mut candidates = request.allowed;
    if is_long && !is_utf8 {
        candidates.remove(UTF_8);
    }
    let (evidence, mut found) = host.free(evidence.len(), || {
        let counts = if is_long {
            &Counts::of(evidence)
        } else {
            counts
        };
        let evidence = Evidence {
            data: evidence,
            present: counts.set(),
            is_truncated: request.is_truncated || is_long,
        };
        let mut found = ranking(&evidence, counts.high(), candidates, request.is_full);
        corrections::correct(&evidence, &mut found);
        (evidence, found)
    })?;
    corrections::prefer_decodable(host, &evidence, &mut found)?;
    if is_long {
        let mut valid = found.len();
        for (index, id) in found.iter().map(|it| it.encoding).enumerate() {
            if let Some(id) = id
                && decode::can_all(host, id, counts)?
            {
                valid = index;
                break;
            }
        }
        found.drain(..valid);
    }
    if found.is_empty() {
        return Ok(request.no_match());
    }
    Ok(Outcome {
        found,
        excluded: None,
    })
}

/// Ranks the encodings that can decode the bytes and whose structure the bytes have.
fn ranking(evidence: &Evidence, high: usize, allowed: Encodings, is_full: bool) -> Vec<Found> {
    let data = evidence.data;
    let mut single = Vec::new();
    let mut multi = Vec::new();
    for id in allowed.iter().filter(|id| !id.models().is_empty()) {
        if decode::can(Decoder::of(id), data, &evidence.present) != Some(true) {
            continue;
        }
        if !id.info().cjk {
            single.push(id);
        } else if let Some(structure) = Structure::of(data, id)
            && let Some(coverage) = coverage(&structure, high)
        {
            multi.push((id, structure.ratio, coverage));
        }
    }
    let scored = &data[..data.len().min(SCORED)];
    multi.sort_by(|left, right| right.1.total_cmp(&left.1));
    if !multi.first().is_some_and(|it| it.1 >= LIKELY_STRUCTURE) {
        let all: Vec<Id> = allowed
            .iter()
            .filter(|id| single.contains(id) || multi.iter().any(|it| it.0 == *id))
            .collect();
        return rank(scored, &all, is_full);
    }
    let all: Vec<Id> = multi.iter().map(|it| it.0).chain(single).collect();
    let mut found = rank(scored, &all, is_full);
    for answer in &mut found {
        let known = multi.iter().find(|it| Some(it.0) == answer.encoding);
        if let Some((_, _, coverage)) = known.filter(|it| it.2 >= LIKELY_COVERAGE) {
            answer.confidence *= 1.0 + coverage;
        }
    }
    sort(&mut found);
    found
}

/// Returns the share of bytes in multi-byte characters if the bytes really have such characters.
fn coverage(structure: &Structure, high: usize) -> Option<f64> {
    if structure.ratio < MIN_RATIO || high < MIN_HIGH {
        return None;
    }
    let coverage = structure.bytes as f64 / high as f64;
    let is_varied = high < LEADS_MIN_HIGH || structure.leads >= MIN_LEADS;
    (coverage >= MIN_COVERAGE && is_varied).then_some(coverage)
}
