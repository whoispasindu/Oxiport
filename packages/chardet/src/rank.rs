//! Ranks encodings by how much a text is like their models.

use crate::corrections::{DEAD_HEAT, forced, scoring_floor};
use crate::found::Found;
use crate::profile::Profile;
use crate::score::{Coverage, Scores};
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
    let mut contest = Contest::new(&profile);
    if is_full || profile.pairs.len() < MIN_PAIRS {
        encodings.iter().for_each(|id| contest.enter(*id));
    } else {
        contest.run(&profile, encodings);
    }
    let known = encodings.iter().filter_map(|&id| {
        let best = contest.best[id.index()].filter(|best| best.score > 0.0)?;
        Some((id, best))
    });
    let mut best: Vec<(Id, Best)> = known.collect();
    keep_dead_heats(&mut best);
    let answer = |(id, best): (Id, Best)| Found {
        language: Some(best.language),
        ..Found::new(id, best.score)
    };
    let mut found: Vec<Found> = best.into_iter().map(answer).collect();
    sort(&mut found);
    found
}

/// Raises the scores of encodings that are as much like the text as the best one, and only know less of it.
fn keep_dead_heats(best: &mut [(Id, Best)]) {
    let (mut top, mut first, mut second) = (0, 0.0, 0.0);
    for (index, (_, it)) in best.iter().enumerate() {
        if it.score > first {
            second = first;
            first = it.score;
            top = index;
        } else if it.score > second {
            second = it.score;
        }
    }
    let Some(&(_, leader)) = best.get(top) else {
        return;
    };
    let floor = scoring_floor(first, second);
    let near = leader.cosine - DEAD_HEAT..=leader.cosine + DEAD_HEAT;
    let is_near = |it: &Best| it.score >= floor && near.contains(&it.cosine);
    let cosines = best.iter().filter(|(_, it)| is_near(it));
    let lead = cosines.fold(leader.cosine, |lead, (_, it)| lead.max(it.cosine));
    for (index, (_, it)) in best.iter_mut().enumerate() {
        if index != top && is_near(it) {
            it.score = it.score.max(first - (lead - it.cosine));
        }
    }
}

/// Sorts answers by their confidence, highest first. Equal ones keep their order.
pub fn sort(found: &mut [Found]) {
    found.sort_by(|left, right| right.confidence.total_cmp(&left.confidence));
}

/// The best model of an encoding.
#[derive(Clone, Copy)]
struct Best {
    /// How much the text is like the model, and how much of it the model knows.
    score: f64,
    /// How much the text is like the model.
    cosine: f64,
    language: u8,
    model: usize,
}

/// The models that the original scores, in its order, and the best ones so far.
struct Contest {
    scores: Scores,
    coverage: Coverage,
    best: [Option<Best>; ENCODINGS],
    leader: Option<Id>,
    first: f64,
    second: f64,
}

impl Contest {
    fn new(profile: &Profile) -> Self {
        Self {
            scores: Scores::of(profile),
            coverage: Coverage::of(profile),
            best: [None; ENCODINGS],
            leader: None,
            first: 0.0,
            second: 0.0,
        }
    }

    /// Scores the models that can get near the top.
    fn run(&mut self, profile: &Profile, encodings: &[Id]) {
        for &encoding in encodings.iter().filter(|id| id.info().cjk) {
            self.enter(encoding);
        }
        for (bound, encoding, model) in bounds(profile, encodings) {
            let floor = scoring_floor(self.first, self.second);
            if bound < floor {
                break;
            }
            let bar = floor.max(self.score(encoding));
            if bound >= bar && self.scores.get(model) >= bar {
                self.record(encoding, model);
            }
        }
        let floor = scoring_floor(self.first, self.second);
        let mut near = Encodings::default();
        for &encoding in encodings {
            if self.best[encoding.index()].is_some_and(|best| best.score >= floor) {
                near.add(encoding);
            }
        }
        let wanted = forced(near);
        for &encoding in encodings.iter().filter(|&&id| wanted.has(id)) {
            self.enter(encoding);
        }
    }

    fn score(&self, encoding: Id) -> f64 {
        self.best[encoding.index()].map_or(0.0, |best| best.score)
    }

    /// Scores the models of an encoding that can be better than its best one so far.
    fn enter(&mut self, encoding: Id) {
        for model in encoding.models() {
            let cosine = self.scores.get(model);
            if cosine > 0.0 && cosine >= self.score(encoding) {
                self.record(encoding, model);
            }
        }
    }

    fn record(&mut self, encoding: Id, model: usize) {
        let cosine = self.scores.get(model);
        let score = cosine * self.coverage.factor(model);
        let place = &mut self.best[encoding.index()];
        if place.is_some_and(|it| score < it.score || (score == it.score && model >= it.model)) {
            return;
        }
        *place = Some(Best {
            score,
            cosine,
            language: MODEL_LANGUAGES[model],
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
