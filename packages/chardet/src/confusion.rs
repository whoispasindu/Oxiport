//! Tells encodings apart that differ in a few bytes only.

use crate::bytes::ByteSet;
use crate::found::Found;
use crate::profile::Profile;
use crate::score::Scores;
use crate::tables::{ART, Id, MODEL_LANGUAGES, Pair};

/// Encodings that differ in at least this many bytes are not of the same family.
const OTHER_FAMILY: usize = 52;

/// How far the runner-up may be behind the best one.
pub const BAND: f64 = 0.005;
pub const FLOOR_RATIO: f64 = 0.5;
pub const STRICT_MAX: f64 = 0.2;

/// The numbers of the categories of characters that matter.
const UPPERCASE: u8 = 0;
const LOWERCASE: u8 = 1;
const LAST_LETTER: u8 = 4;
const MARKS: std::ops::RangeInclusive<u8> = 5..=6;
const PUNCTUATION: std::ops::RangeInclusive<u8> = 11..=17;

/// How likely a character of every category is in a text.
const LIKELINESS: [i64; 30] = [
    10, 10, 10, 9, 9, 5, 5, 5, 8, 7, 7, 6, 6, 6, 6, 6, 6, 6, 5, 5, 4, 4, 3, 3, 3, 1, 2, 0, 1, 0,
];
const MISPLACED_LETTER: i64 = 2;

const DECISIVE_MARGIN: i64 = 8;
const DECISIVE_EVENTS: usize = 2;
const MAX_VOTES: usize = 256;

/// The two encodings, and the bytes that differ with the categories of their characters.
struct Rivals<'a> {
    first: Id,
    second: Id,
    bytes: ByteSet,
    differences: &'a [u8],
}

impl<'a> Rivals<'a> {
    fn new(first: Id, second: Id, differences: &'a [u8]) -> Self {
        let mut bytes = ByteSet::default();
        differences
            .as_chunks::<3>()
            .0
            .iter()
            .for_each(|entry| bytes.add(entry[0]));
        Self {
            first,
            second,
            bytes,
            differences,
        }
    }

    fn known(pair: &'a Pair) -> Self {
        Self::new(pair.first, pair.second, pair.differences)
    }
}

/// The encoding that fits the letters around the differing bytes better.
#[derive(Default)]
struct Vote {
    winner: Option<Id>,
    is_decisive: bool,
}

#[derive(Default)]
struct Side {
    votes: i64,
    demotion: i64,
    events: usize,
}

/// 0 for what is not a letter, 1 for uppercase letters, 2 for others.
fn letter_kinds(encoding: Id) -> [u8; 256] {
    std::array::from_fn(|byte| match encoding.character(byte as u8).1 {
        UPPERCASE => 1,
        category if category <= LAST_LETTER || MARKS.contains(&category) => 2,
        _ => 0,
    })
}

fn likeliness(category: u8, left: u8, right: u8) -> i64 {
    let is_misplaced = (left == 0 && right == 0) || (category == LOWERCASE && right == 1);
    if category <= LAST_LETTER && is_misplaced {
        return MISPLACED_LETTER;
    }
    LIKELINESS[category as usize]
}

fn vote(data: &[u8], present: &ByteSet, rivals: &Rivals) -> Vote {
    let mut waiting = present.and(&rivals.bytes).len();
    if waiting == 0 {
        return Vote::default();
    }
    let mut categories = [(0, 0); 256];
    for entry in rivals.differences.as_chunks::<3>().0 {
        categories[entry[0] as usize] = (entry[1], entry[2]);
    }
    let kinds = (letter_kinds(rivals.first), letter_kinds(rivals.second));
    let (mut first, mut second) = (Side::default(), Side::default());
    let mut seen = [0; 256];
    for (position, &byte) in data.iter().enumerate() {
        if !rivals.bytes.has(byte) || seen[byte as usize] == MAX_VOTES {
            continue;
        }
        let left = position.checked_sub(1).map_or(0, |at| data[at]) as usize;
        let right = data.get(position + 1).copied().unwrap_or(0) as usize;
        let (one, two) = categories[byte as usize];
        let ours = likeliness(one, kinds.0[left], kinds.0[right]);
        let theirs = likeliness(two, kinds.1[left], kinds.1[right]);
        if ours > theirs {
            first.count(one, two, ours - theirs, theirs);
        } else if theirs > ours {
            second.count(two, one, theirs - ours, ours);
        }
        seen[byte as usize] += 1;
        if seen[byte as usize] == MAX_VOTES {
            waiting -= 1;
            if waiting == 0 {
                break;
            }
        }
    }
    let (winner, side) = match first.votes.cmp(&second.votes) {
        std::cmp::Ordering::Greater => (rivals.first, first),
        std::cmp::Ordering::Less => (rivals.second, second),
        std::cmp::Ordering::Equal => return Vote::default(),
    };
    Vote {
        winner: Some(winner),
        is_decisive: side.demotion >= DECISIVE_MARGIN
            && side.events >= DECISIVE_EVENTS
            && rivals.bytes.len() < OTHER_FAMILY,
    }
}

impl Side {
    /// Counts a byte that is likelier here. A letter does not win against punctuation.
    fn count(&mut self, category: u8, other: u8, margin: i64, other_likeliness: i64) {
        if category <= LAST_LETTER && PUNCTUATION.contains(&other) {
            return;
        }
        self.votes += margin;
        if other <= LAST_LETTER && other_likeliness == MISPLACED_LETTER {
            self.demotion += margin;
            self.events += 1;
        }
    }
}

/// Returns the languages that an encoding has models for, as bits.
fn languages(encoding: Id) -> u64 {
    let models = &MODEL_LANGUAGES[encoding.models()];
    models.iter().fold(0, |all, language| all | 1 << language)
}

/// Returns the languages of answers, as bits.
pub fn languages_of(answers: [&Found; 2]) -> u64 {
    let known = answers.into_iter().filter_map(|found| found.language);
    known.fold(0, |all, language| all | 1 << language)
}

/// Returns the languages whose models can be compared, or nothing if all have to be.
pub fn comparable(first: Id, second: Id, wanted: u64) -> Option<u64> {
    let (ours, theirs) = (languages(first), languages(second));
    let shared = ours & theirs;
    if wanted == 0 || wanted & !shared != 0 {
        return None;
    }
    let art = 1 << ART;
    Some(if (ours | theirs) & art != 0 {
        shared | art
    } else {
        shared
    })
}

/// Returns the encoding whose models fit the differing bytes better.
fn compare(
    data: &[u8],
    present: &ByteSet,
    rivals: &Rivals,
    first: Option<u64>,
    second: Option<u64>,
) -> Option<Id> {
    if data.len() < 2 || present.and(&rivals.bytes).is_empty() {
        return None;
    }
    let profile = Profile::around(data, &rivals.bytes);
    let best = |id: Id, wanted: Option<u64>| {
        let is_wanted = |language: u8| wanted.is_none_or(|bits| bits >> language & 1 == 1);
        let scores = Scores::within(&profile, id.models());
        scores.best_of(id, is_wanted).0
    };
    let (ours, theirs) = (best(rivals.first, first), best(rivals.second, second));
    if ours == theirs {
        return None;
    }
    Some(if ours > theirs {
        rivals.first
    } else {
        rivals.second
    })
}

fn compare_languages(data: &[u8], present: &ByteSet, rivals: &Rivals, wanted: u64) -> Option<Id> {
    let shared = comparable(rivals.first, rivals.second, wanted);
    compare(data, present, rivals, shared, shared)
}

/// Returns the better one of two encodings that are easily confused.
pub fn pair_winner(
    data: &[u8],
    present: &ByteSet,
    one: Id,
    other: Id,
    languages: u64,
) -> Option<Id> {
    winner(data, present, &Pair::of(one, other)?, languages, true)
}

fn winner(
    data: &[u8],
    present: &ByteSet,
    pair: &Pair,
    languages: u64,
    is_near: bool,
) -> Option<Id> {
    let rivals = Rivals::known(pair);
    let vote = vote(data, present, &rivals);
    if vote.is_decisive {
        return vote.winner;
    }
    let better = compare_languages(data, present, &rivals, languages);
    if is_near && rivals.bytes.len() < OTHER_FAMILY {
        return better.or(vote.winner);
    }
    better.filter(|_| better == vote.winner)
}

/// Decides between two encodings by the given bytes.
pub fn arbitrate(
    data: &[u8],
    present: &ByteSet,
    (first, first_languages): (Id, Option<u64>),
    (second, second_languages): (Id, Option<u64>),
    bytes: &ByteSet,
) -> Option<Id> {
    let differences: Vec<u8> = (0..=u8::MAX)
        .filter(|&byte| bytes.has(byte))
        .flat_map(|byte| [byte, first.character(byte).1, second.character(byte).1])
        .collect();
    let rivals = Rivals::new(first, second, &differences);
    compare(data, present, &rivals, first_languages, second_languages)
        .or_else(|| vote(data, present, &rivals).winner)
}

/// Returns the bytes that are not ASCII and differ in two encodings.
pub fn differing(first: Id, second: Id) -> ByteSet {
    let mut set = ByteSet::default();
    for byte in 128..=u8::MAX {
        if first.character(byte).0 != second.character(byte).0 {
            set.add(byte);
        }
    }
    set
}

/// Compares the best answer with the next ones that it is easily confused with, and puts the better one first.
pub fn resolve(data: &[u8], present: &ByteSet, found: &mut [Found]) {
    let Some(&top) = found.first() else { return };
    let Some(mut encoding) = top.encoding else {
        return;
    };
    if top.language == Some(ART) {
        return;
    }
    let (mut best, mut champion) = (0, top);
    for (index, &candidate) in found.iter().enumerate().skip(1) {
        let Some(other) = candidate.encoding else {
            continue;
        };
        let is_near = index == 1 || top.confidence - candidate.confidence <= BAND;
        let is_low = candidate.confidence < top.confidence * FLOOR_RATIO;
        if !is_near && (top.confidence >= STRICT_MAX || is_low) {
            break;
        }
        let Some(pair) = Pair::of(encoding, other) else {
            continue;
        };
        let languages = languages_of([&champion, &candidate]);
        if winner(data, present, &pair, languages, is_near) != Some(other) {
            continue;
        }
        (best, champion, encoding) = (index, candidate, other);
        if is_near {
            break;
        }
    }
    promote(found, best);
}

/// Moves an answer to the top, with the confidence of the one that was there.
pub fn promote(found: &mut [Found], index: usize) {
    if index > 0 {
        let confidence = found[0].confidence;
        found[..=index].rotate_right(1);
        found[0].confidence = confidence;
    }
}
