//! Ranks encodings by how much a text is like their models.

use crate::corrections::{forced, scoring_floor};
use crate::found::Found;
use crate::profile::Profile;
use crate::score::Scores;
use crate::tables::{Encodings, Id, MODEL_LANGUAGES, MODELS, maxima};

/// With fewer different pairs of bytes than this, the original scores all models.
const MIN_PAIRS: usize = 64;

/// The most different encodings there can be.
const ENCODINGS: usize = 128;

/// Ranks the encodings, best first. The original leaves out the ones that cannot win, unless a full ranking is asked for.
pub fn rank(data: &[u8], encodings: &[Id], is_full: bool) -> Vec<Found> {
    let profile = Profile::of(data);
    if profile.norm == 0.0 {
        return Vec::new();
    }
    let scores = Scores::of(&profile);
    let mut found: Vec<Found> = if is_full || profile.pairs.len() < MIN_PAIRS {
        let all = encodings.iter().map(|&id| (id, scores.best(id)));
        all.filter_map(|(id, best)| answer(id, best)).collect()
    } else {
        let best = Contest::run(&profile, &scores, encodings).best;
        let all = encodings.iter().map(|&id| (id, best[id.index()]));
        all.filter_map(|(id, best)| answer(id, (best?.score, Some(best?.language))))
            .collect()
    };
    sort(&mut found);
    found
}

/// Sorts answers by their confidence, highest first. Equal ones keep their order.
pub fn sort(found: &mut [Found]) {
    found.sort_by(|left, right| right.confidence.total_cmp(&left.confidence));
}

fn answer(encoding: Id, (score, language): (f64, Option<u8>)) -> Option<Found> {
    (score > 0.0).then(|| Found {
        language,
        ..Found::new(encoding, score)
    })
}

#[derive(Clone, Copy)]
struct Best {
    score: f64,
    language: u8,
    model: usize,
}

/// The models that the original scores, in its order, and the best ones so far.
struct Contest<'a> {
    scores: &'a Scores,
    best: [Option<Best>; ENCODINGS],
    leader: Option<Id>,
    first: f64,
    second: f64,
}

impl<'a> Contest<'a> {
    fn run(profile: &Profile, scores: &'a Scores, encodings: &[Id]) -> Self {
        let mut contest = Self {
            scores,
            best: [None; ENCODINGS],
            leader: None,
            first: 0.0,
            second: 0.0,
        };
        for &encoding in encodings.iter().filter(|id| id.info().cjk) {
            contest.enter(encoding);
        }
        for (bound, encoding, model) in bounds(profile, encodings) {
            if bound < scoring_floor(contest.first, contest.second) {
                break;
            }
            contest.record(encoding, model);
        }
        let floor = scoring_floor(contest.first, contest.second);
        let mut near = Encodings::default();
        for &encoding in encodings {
            if contest.best[encoding.index()].is_some_and(|best| best.score >= floor) {
                near.add(encoding);
            }
        }
        let wanted = forced(near);
        for &encoding in encodings.iter().filter(|&&id| wanted.has(id)) {
            contest.enter(encoding);
        }
        contest
    }

    fn enter(&mut self, encoding: Id) {
        for model in encoding.models() {
            self.record(encoding, model);
        }
    }

    fn record(&mut self, encoding: Id, model: usize) {
        let score = self.scores.get(model);
        let place = &mut self.best[encoding.index()];
        if place.is_some_and(|it| score < it.score || (score == it.score && model >= it.model)) {
            return;
        }
        let language = MODEL_LANGUAGES[model];
        *place = Some(Best {
            score,
            language,
            model,
        });
        if self.leader == Some(encoding) {
            self.first = score;
        } else if score > self.first {
            self.second = self.first;
            self.first = score;
            self.leader = Some(encoding);
        } else if score > self.second {
            self.second = score;
        }
    }
}

/// Returns the highest score that every model of a single-byte encoding can have, highest first.
fn bounds(profile: &Profile, encodings: &[Id]) -> Vec<(f64, Id, usize)> {
    let mut rows = [0u32; 256];
    for &(pair, weight) in &profile.pairs {
        rows[pair as usize >> 8] += weight as u32;
    }
    let mut dots = [0u32; MODELS];
    for (row, &weight) in rows.iter().enumerate().filter(|(_, weight)| **weight > 0) {
        for (dot, &largest) in dots.iter_mut().zip(maxima(row)) {
            *dot += u32::from(largest) * weight;
        }
    }
    let single = encodings.iter().filter(|id| !id.info().cjk);
    let models = single.flat_map(|&id| id.models().map(move |model| (id, model)));
    let mut bounds: Vec<_> = models
        .map(|(id, model)| {
            let length = crate::tables::norm(model, false);
            let bound = f64::from(dots[model]) / (length * profile.norm);
            (if length > 0.0 { bound } else { 0.0 }, id, model)
        })
        .collect();
    bounds.sort_by(|left, right| right.0.total_cmp(&left.0));
    bounds
}
