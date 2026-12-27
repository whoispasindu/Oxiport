//! Corrects the ranking where the models alone are not enough.

use pyo3::PyResult;

use crate::bytes::{ByteSet, Counts};
use crate::confusion::{self, BAND, FLOOR_RATIO, STRICT_MAX, arbitrate, promote};
use crate::decode::{self, Decoder};
use crate::found::Found;
use crate::host::Host;
use crate::multibyte::End;
use crate::score::{entries, is_rare};
use crate::tables::{ART, Encodings, Id, MODEL_LANGUAGES};

/// Scores that are closer than this say nothing.
pub const DEAD_HEAT: f64 = 0.0001;
const RARE_MARGIN: f64 = 0.02;
const RARE_MAX: f64 = 0.15;
const REACH: f64 = RARE_MARGIN + 2.0 * BAND;

const MAC_ERA: i64 = 4;
const MAC_MIN_LINES: usize = 3;
const EVIDENCE_MAX: usize = 16384;

const COMMON_LATIN: [Id; 3] = [
    Id::named("iso8859-1"),
    Id::named("iso8859-15"),
    Id::named("cp1252"),
];

/// Rare encodings that need one of these bytes to win against a common one.
const NICHE_LATIN: [(Id, ByteSet); 4] = [
    (
        Id::named("iso8859-10"),
        ByteSet::of(&[
            161, 162, 163, 164, 165, 166, 168, 169, 170, 171, 172, 174, 175, 177, 178, 179, 180,
            181, 182, 184, 185, 186, 187, 188, 189, 190, 191, 192, 199, 200, 202, 204, 209, 210,
            215, 217, 224, 231, 232, 234, 236, 241, 242, 247, 249, 255,
        ]),
    ),
    (
        Id::named("iso8859-14"),
        ByteSet::of(&[
            161, 162, 164, 165, 166, 168, 170, 171, 172, 175, 176, 177, 178, 179, 180, 181, 183,
            184, 185, 186, 187, 188, 189, 190, 191, 208, 215, 222, 240, 247, 254,
        ]),
    ),
    (
        Id::named("cp1254"),
        ByteSet::of(&[208, 221, 222, 240, 253, 254]),
    ),
    (
        Id::named("hp-roman8"),
        ByteSet::of(&[
            192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 209,
            212, 213, 214, 217, 221, 222,
        ]),
    ),
];

const HP_ROMAN8: Id = Id::named("hp-roman8");

/// Punctuation in HP-Roman8 that Latin-1 has other characters for.
const HP_ROMAN8_MARKS: ByteSet = ByteSet::of(&[184, 185, 189, 242, 244, 246, 251, 253]);

const KOI8_R: Id = Id::named("koi8-r");
const KOI8_T: Id = Id::named("koi8-t");
const KOI8_T_BYTES: ByteSet =
    ByteSet::of(&[128, 129, 131, 138, 140, 141, 142, 144, 161, 162, 165, 181]);

const SUPERSETS: [(Id, Id); 2] = [
    (Id::named("shift_jis_2004"), Id::named("cp932")),
    (Id::named("euc_kr"), Id::named("cp949")),
];

/// The bytes that the ranking was made from.
pub struct Evidence<'a> {
    pub data: &'a [u8],
    pub present: ByteSet,
    pub is_truncated: bool,
}

/// Returns the score below which no answer can get to the top.
pub fn scoring_floor(first: f64, second: f64) -> f64 {
    let floor = second - REACH;
    if first < STRICT_MAX {
        floor.min(first * FLOOR_RATIO)
    } else {
        floor
    }
}

/// Returns encodings whose scores the corrections need if one of these is near the top.
pub fn forced(near: Encodings) -> Encodings {
    let mut forced = Encodings::default();
    if NICHE_LATIN.iter().any(|(id, _)| near.has(*id)) {
        COMMON_LATIN.into_iter().for_each(|id| forced.add(id));
    }
    if near.has(KOI8_R) {
        forced.add(KOI8_T);
    }
    forced
}

/// Corrects the ranking, in the order of the original.
pub fn correct(evidence: &Evidence, found: &mut Vec<Found>) {
    prefer_superset(evidence, found);
    prefer_common(evidence, found);
    prefer_common_language(found);
    confusion::resolve(evidence.data, &evidence.present, found);
    demote_niche_latin(evidence, found);
    prefer_koi8_t(evidence, found);
    prefer_mac(evidence, found);
}

/// Returns the best answer's encoding if there are others.
fn leader(found: &[Found]) -> Option<(Found, Id)> {
    let top = *found.first()?;
    (found.len() > 1).then_some((top, top.encoding?))
}

/// Returns the other answers that are at most this far behind the best one.
fn followers(found: &[Found], distance: f64) -> impl Iterator<Item = (usize, Found, Id)> {
    let top = found[0].confidence;
    found
        .iter()
        .copied()
        .enumerate()
        .skip(1)
        .take_while(move |(_, it)| top - it.confidence <= distance)
        .filter_map(|(index, it)| Some((index, it, it.encoding?)))
}

/// Returns 1 for the most common encodings, and higher numbers for older ones.
fn age(encoding: Id) -> i64 {
    let era = encoding.info().era;
    era & -era
}

fn prefer_superset(evidence: &Evidence, found: &mut [Found]) {
    let Some((_, encoding)) = leader(found) else {
        return;
    };
    let superset = SUPERSETS.iter().find(|(id, _)| *id == encoding);
    let Some(&(_, wanted)) = superset else { return };
    let better = followers(found, DEAD_HEAT).find(|(_, _, id)| *id == wanted);
    if let Some((index, _, _)) = better
        && decode::can(Decoder::of(wanted), evidence.data, &evidence.present) == Some(true)
    {
        promote(found, index);
    }
}

fn prefer_common(evidence: &Evidence, found: &mut [Found]) {
    let Some((top, encoding)) = leader(found) else {
        return;
    };
    let mut best = None;
    let mut least = age(encoding);
    for (index, other, id) in followers(found, DEAD_HEAT) {
        if age(id) < least {
            least = age(id);
            best = Some((index, other, id));
        }
    }
    let Some((index, other, rival)) = best else {
        return;
    };
    if has_evidence(evidence.data, encoding, top.language) {
        let languages = confusion::languages_of([&top, &other]);
        let shared = confusion::comparable(encoding, rival, languages);
        let bytes = confusion::differing(encoding, rival);
        let rivals = ((encoding, shared), (rival, shared));
        let winner = arbitrate(evidence.data, &evidence.present, rivals.0, rivals.1, &bytes);
        if winner != Some(rival) {
            return;
        }
    }
    promote(found, index);
}

/// Whether the model of the encoding knows any pair of bytes in the text that is not ASCII.
fn has_evidence(data: &[u8], encoding: Id, language: Option<u8>) -> bool {
    let models = encoding.models();
    let window = &data[..data.len().min(EVIDENCE_MAX)];
    let mut seen = vec![0u64; 1024];
    window.windows(2).any(|pair| {
        if pair.is_ascii() {
            return false;
        }
        let number = u16::from_be_bytes([pair[0], pair[1]]);
        let (part, bit) = (&mut seen[number as usize >> 6], 1 << (number & 63));
        if *part & bit != 0 {
            return false;
        }
        *part |= bit;
        entries(number, &models)
            .any(|(model, _)| language.is_none_or(|it| it == MODEL_LANGUAGES[model]))
    })
}

fn prefer_common_language(found: &mut [Found]) {
    let Some((top, _)) = leader(found) else {
        return;
    };
    if !top.language.is_some_and(is_rare) || top.confidence >= RARE_MAX {
        return;
    }
    let common = followers(found, RARE_MARGIN)
        .find(|(_, other, _)| other.language.is_some_and(|it| !is_rare(it)));
    if let Some((index, _, _)) = common {
        promote(found, index);
    }
}

fn demote_niche_latin(evidence: &Evidence, found: &mut Vec<Found>) {
    let Some((top, encoding)) = leader(found) else {
        return;
    };
    let Some((_, bytes)) = NICHE_LATIN.iter().find(|(id, _)| *id == encoding) else {
        return;
    };
    let common = |it: &Found| it.encoding.is_some_and(|id| COMMON_LATIN.contains(&id));
    let candidates = || (1..found.len()).filter(|&index| common(&found[index]));
    let best = candidates().map(|index| found[index].confidence);
    let best = best.fold(f64::NEG_INFINITY, f64::max);
    let near = candidates().filter(|&index| best - found[index].confidence <= DEAD_HEAT);
    let Some(index) = near.min_by_key(|&index| found[index].encoding.map(age)) else {
        return;
    };
    let target = found[index];
    if !is_demoted(evidence, (top, encoding), target, bytes) {
        return;
    }
    promote(found, index);
    let (mut demoted, mut others): (Vec<_>, Vec<_>) =
        (found.drain(1..)).partition(|it| it.encoding == Some(encoding));
    let last = others.last().map_or(top.confidence, |it| it.confidence);
    for it in &mut demoted {
        it.confidence = it.confidence.min(last);
    }
    found.append(&mut others);
    found.append(&mut demoted);
}

fn is_demoted(evidence: &Evidence, top: (Found, Id), target: Found, bytes: &ByteSet) -> bool {
    let Some(other) = target.encoding else {
        return false;
    };
    let (top, encoding) = top;
    let has = |bytes| !evidence.present.and(bytes).is_empty();
    let bytes = if has(bytes) {
        if top.confidence - target.confidence > BAND {
            return false;
        }
        bytes
    } else if encoding == HP_ROMAN8 && has(&HP_ROMAN8_MARKS) {
        &HP_ROMAN8_MARKS
    } else {
        return true;
    };
    let only = |found: &Found| found.language.map(|language| 1 << language);
    let rivals = ((encoding, only(&top)), (other, only(&target)));
    let winner = arbitrate(evidence.data, &evidence.present, rivals.0, rivals.1, bytes);
    winner != Some(encoding)
}

fn prefer_koi8_t(evidence: &Evidence, found: &mut [Found]) {
    let is_first = found.first().is_some_and(|it| it.encoding == Some(KOI8_R));
    if is_first
        && let Some(index) = found.iter().position(|it| it.encoding == Some(KOI8_T))
        && !evidence.present.and(&KOI8_T_BYTES).is_empty()
    {
        promote(found, index);
    }
}

/// Prefers an old Mac encoding if the lines end like on an old Mac.
fn prefer_mac(evidence: &Evidence, found: &mut [Found]) {
    let Some((top, encoding)) = leader(found) else {
        return;
    };
    let present = &evidence.present;
    if age(encoding) == MAC_ERA
        || top.language == Some(ART)
        || present.has(b'\n')
        || !present.has(b'\r')
        || Counts::of(evidence.data).count(b'\r') < MAC_MIN_LINES
    {
        return;
    }
    let mac = followers(found, BAND).find(|(_, _, id)| age(*id) == MAC_ERA);
    if let Some((index, other, id)) = mac {
        let languages = confusion::languages_of([&top, &other]);
        let winner = confusion::pair_winner(evidence.data, present, encoding, id, languages);
        if winner != Some(encoding) {
            promote(found, index);
        }
    }
}

/// If the best answer cannot decode the last character, prefers one that can decode everything.
pub fn prefer_decodable(host: &Host, evidence: &Evidence, found: &mut [Found]) -> PyResult<()> {
    let Some((_, encoding)) = leader(found) else {
        return Ok(());
    };
    let data = evidence.data;
    let end = &data[data.len().saturating_sub(4)..];
    if evidence.is_truncated || end.is_ascii() || !can_be_unfinished(data, encoding) {
        return Ok(());
    }
    if !host.is_unfinished(encoding)? {
        return Ok(());
    }
    for index in 1..found.len() {
        if let Some(id) = found[index].encoding
            && host.decodes_completely(id)?
        {
            promote(found, index);
            break;
        }
    }
    Ok(())
}

fn can_be_unfinished(data: &[u8], encoding: Id) -> bool {
    match Decoder::of(encoding) {
        Decoder::Single(_) => false,
        Decoder::Utf8 => std::str::from_utf8(data).is_err(),
        Decoder::Multi(codec) => codec.check(data) == End::Unfinished,
        Decoder::Wide(_) | Decoder::Python => true,
    }
}
