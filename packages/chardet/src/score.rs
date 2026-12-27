//! How much a text is like the models of the original.

use std::ops::Range;

use crate::profile::Profile;
use crate::tables::{ART, Id, MODEL_LANGUAGES, MODELS, RARE, ROOM, norm, weights};

/// Text in a rare language needs to win by this much if there are only a few bytes.
const THIN_MARGIN: f64 = 0.06;

/// The scores of a text for some models.
pub struct Scores {
    dots: [u64; ROOM],
    norm: f64,
    is_language: bool,
}

/// How much of a text the models know, looking at the pairs of bytes that are not ASCII and part of words.
pub struct Coverage {
    seen: [u64; ROOM],
    all: u64,
    text: u64,
}

impl Coverage {
    pub fn of(profile: &Profile) -> Self {
        let mut coverage = Self {
            seen: [0; ROOM],
            all: 0,
            text: 0,
        };
        for &(pair, weight) in &profile.pairs {
            coverage.text += weight;
            if is_evidence(pair) {
                coverage.all += weight;
                for (model, _) in entries(pair, &(0..MODELS)) {
                    coverage.seen[model & (ROOM - 1)] += weight;
                }
            }
        }
        coverage
    }

    /// Returns the number from 0 to 1 that the score of a model is multiplied by.
    pub fn factor(&self, model: usize) -> f64 {
        if self.all == 0 {
            return 1.0;
        }
        let known = self.text - (self.all - self.seen[model]);
        let share = known as f64 / self.text as f64;
        share * share.sqrt()
    }
}

fn is_evidence(pair: u16) -> bool {
    let bytes = pair.to_be_bytes();
    let is_known = |byte: &u8| {
        !byte.is_ascii()
            || byte.is_ascii_alphabetic()
            || matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
    };
    !bytes.is_ascii() && bytes.iter().all(is_known)
}

impl Scores {
    /// Scores a text for all models.
    pub fn of(profile: &Profile) -> Self {
        Self::within(profile, 0..MODELS)
    }

    /// Scores a text for a range of models.
    pub fn within(profile: &Profile, models: Range<usize>) -> Self {
        let mut dots = [0; ROOM];
        for &(pair, weight) in &profile.pairs {
            for (model, value) in entries(pair, &models) {
                dots[model & (ROOM - 1)] += u64::from(value) * weight;
            }
        }
        Self {
            dots,
            norm: profile.norm,
            is_language: false,
        }
    }

    /// Scores a text for the languages of an encoding.
    pub fn of_languages(profile: &Profile, encoding: Id) -> Self {
        Self {
            is_language: true,
            ..Self::within(profile, encoding.models())
        }
    }

    pub fn get(&self, model: usize) -> f64 {
        let length = norm(model, self.is_language) * self.norm;
        if length == 0.0 {
            return 0.0;
        }
        self.dots[model] as f64 / length
    }

    /// Returns the best score of an encoding, and the language of the model that has it.
    pub fn best(&self, encoding: Id) -> (f64, Option<u8>) {
        self.best_of(encoding, |_| true)
    }

    /// Returns the best score of the encoding's models for some languages.
    pub fn best_of(&self, encoding: Id, is_wanted: impl Fn(u8) -> bool) -> (f64, Option<u8>) {
        let mut best = (0.0, None);
        for model in encoding.models() {
            let language = MODEL_LANGUAGES[model];
            if is_wanted(language) {
                let score = self.get(model);
                if score > best.0 {
                    best = (score, Some(language));
                }
            }
        }
        best
    }

    /// Returns the best language. If there are only a few bytes, a rare one has to be clearly better than the others.
    pub fn language(&self, encoding: Id, is_thin: bool) -> Option<u8> {
        let (score, language) = self.best(encoding);
        if is_thin && language.is_some_and(is_rare) {
            let (other, common) = self.best_of(encoding, |it| !is_rare(it) && it != ART);
            if common.is_some() && score - other < THIN_MARGIN {
                return common;
            }
        }
        language
    }
}

/// Whether few people write the language.
pub fn is_rare(language: u8) -> bool {
    RARE >> language & 1 == 1
}

/// Returns the models in a range that have a pair of bytes, and its weight in them.
pub fn entries(pair: u16, models: &Range<usize>) -> impl Iterator<Item = (usize, u8)> {
    let number = |entry: &[u8; 3]| u16::from_le_bytes([entry[0], entry[1]]) as usize;
    let all = weights(pair);
    let (start, end) = (models.start, models.end);
    let first = if start == 0 {
        0
    } else {
        all.partition_point(|entry| number(entry) < start)
    };
    all[first..]
        .iter()
        .map(move |entry| (number(entry), entry[2]))
        .take_while(move |(model, _)| *model < end)
}
