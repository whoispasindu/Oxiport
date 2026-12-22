//! Enumeration of every distinct string one edit away from a word, with its hash.

const BASE: u64 = 0x9E37_79B9_7F4A_7C15;

fn code(c: char) -> u64 {
    let mut x = u64::from(u32::from(c)).wrapping_add(0xA076_1D64_78BD_642F);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn push(hash: u64, code: u64) -> u64 {
    hash.wrapping_mul(BASE).wrapping_add(code)
}

/// Polynomial hash of a word, the same value [`Editor::visit`] reports for an edit producing it.
pub fn hash_word(word: &[char]) -> u64 {
    word.iter().fold(0, |hash, &c| push(hash, code(c)))
}

/// Whether at most one deletion, insertion, replacement or swap of neighbours turns one word into the other.
pub fn are_near(first: &[char], second: &[char]) -> bool {
    let same = first.iter().zip(second).take_while(|(a, b)| a == b).count();
    let (first, second) = (&first[same..], &second[same..]);
    match (first, second) {
        ([], rest) | (rest, []) => rest.len() <= 1,
        ([a, first @ ..], [b, second @ ..]) => {
            let is_swap = || matches!((first, second), ([c, x @ ..], [d, y @ ..]) if a == d && b == c && x == y);
            first == second
                || first.first() == Some(b) && first[1..] == *second
                || second.first() == Some(a) && second[1..] == *first
                || is_swap()
        }
    }
}

/// A single edit of a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Leaves the word unchanged.
    Identity,
    /// Removes the character at the position.
    Delete(usize),
    /// Swaps the character at the position with the next one.
    Transpose(usize),
    /// Replaces the character at the position.
    Replace(usize, char),
    /// Inserts a character before the position.
    Insert(usize, char),
}

impl Edit {
    /// Returns `word` with the edit applied. Positions must come from [`Editor::visit`] on `word`.
    pub fn apply(self, word: &[char]) -> Vec<char> {
        let mut edited = Vec::with_capacity(word.len() + 1);
        edited.extend_from_slice(word);
        match self {
            Self::Identity => {}
            Self::Delete(at) => {
                edited.remove(at);
            }
            Self::Transpose(at) => edited.swap(at, at + 1),
            Self::Replace(at, c) => edited[at] = c,
            Self::Insert(at, c) => edited.insert(at, c),
        }
        edited
    }
}

/// The alphabet used for replacements and insertions. Must not contain duplicates.
pub struct Alphabet(Vec<(char, u64)>);

impl Alphabet {
    /// Creates an alphabet from distinct characters.
    pub fn new(letters: impl IntoIterator<Item = char>) -> Self {
        Self(letters.into_iter().map(|c| (c, code(c))).collect())
    }

    /// Whether the character is in the alphabet.
    pub fn contains(&self, c: char) -> bool {
        self.0.iter().any(|&(letter, _)| letter == c)
    }
}

/// Reusable buffers for enumerating edits.
#[derive(Default)]
pub struct Editor {
    codes: Vec<u64>,
    prefix: Vec<u64>,
    suffix: Vec<u64>,
    power: Vec<u64>,
}

impl Editor {
    fn prepare(&mut self, word: &[char]) {
        let len = word.len();
        self.codes.clear();
        self.codes.extend(word.iter().map(|&c| code(c)));
        self.power.resize(len + 1, 1);
        self.prefix.resize(len + 1, 0);
        self.suffix.resize(len + 1, 0);
        self.power[0] = 1;
        self.prefix[0] = 0;
        self.suffix[len] = 0;
        for i in 0..len {
            self.power[i + 1] = self.power[i].wrapping_mul(BASE);
            self.prefix[i + 1] = push(self.prefix[i], self.codes[i]);
        }
        for i in (0..len).rev() {
            self.suffix[i] = self.codes[i]
                .wrapping_mul(self.power[len - 1 - i])
                .wrapping_add(self.suffix[i + 1]);
        }
    }

    fn join(&self, head: u64, tail_at: usize, len: usize) -> u64 {
        head.wrapping_mul(self.power[len - tail_at])
            .wrapping_add(self.suffix[tail_at])
    }

    /// Calls `visit` once for each distinct string one edit away from `word`, with its hash.
    pub fn visit(&mut self, word: &[char], alphabet: &Alphabet, mut visit: impl FnMut(u64, Edit)) {
        self.prepare(word);
        let len = word.len();
        let mut identity = false;

        for at in 0..len {
            if at == 0 || word[at] != word[at - 1] {
                visit(self.join(self.prefix[at], at + 1, len), Edit::Delete(at));
            }
            if at + 1 < len {
                if word[at] == word[at + 1] {
                    identity = true;
                } else {
                    let head = push(push(self.prefix[at], self.codes[at + 1]), self.codes[at]);
                    visit(self.join(head, at + 2, len), Edit::Transpose(at));
                }
            }
            let base = self.join(push(self.prefix[at], 0), at + 1, len);
            let scale = self.power[len - at - 1];
            for &(c, code) in &alphabet.0 {
                if c != word[at] {
                    let hash = base.wrapping_add(code.wrapping_mul(scale));
                    visit(hash, Edit::Replace(at, c));
                }
            }
            identity = identity || alphabet.contains(word[at]);
        }
        if identity {
            visit(self.prefix[len], Edit::Identity);
        }
        for at in 0..=len {
            let base = self.join(push(self.prefix[at], 0), at, len);
            let scale = self.power[len - at];
            for &(c, code) in &alphabet.0 {
                if at == 0 || c != word[at - 1] {
                    let hash = base.wrapping_add(code.wrapping_mul(scale));
                    visit(hash, Edit::Insert(at, c));
                }
            }
        }
    }

    /// Returns every distinct string one edit away from `word`.
    pub fn edits(&mut self, word: &[char], alphabet: &Alphabet) -> Vec<Vec<char>> {
        let mut edits = Vec::new();
        self.visit(word, alphabet, |_, edit| edits.push(edit.apply(word)));
        edits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn reference(word: &[char], letters: &[char]) -> HashSet<Vec<char>> {
        let mut all = HashSet::new();
        for i in 0..=word.len() {
            let (left, right) = word.split_at(i);
            if !right.is_empty() {
                all.insert([left, &right[1..]].concat());
                for &c in letters {
                    all.insert([left, &[c], &right[1..]].concat());
                }
            }
            if right.len() > 1 {
                all.insert([left, &[right[1], right[0]], &right[2..]].concat());
            }
            for &c in letters {
                all.insert([left, &[c], right].concat());
            }
        }
        all
    }

    #[test]
    fn near_words() {
        let all = words(&['a', 'b', 'c'], 4);
        for word in &all {
            let edits = reference(word, &['a', 'b', 'c']);
            for other in &all {
                assert_eq!(
                    are_near(word, other),
                    word == other || edits.contains(other),
                    "{word:?} {other:?}"
                );
            }
        }
    }

    fn words(letters: &[char], max_len: usize) -> Vec<Vec<char>> {
        let mut words = vec![vec![]];
        let mut start = 0;
        for _ in 0..max_len {
            let end = words.len();
            for i in start..end {
                for &c in letters {
                    let mut word: Vec<char> = words[i].clone();
                    word.push(c);
                    words.push(word);
                }
            }
            start = end;
        }
        words
    }

    #[test]
    fn edits_match_the_reference_without_duplicates() {
        let mut editor = Editor::default();
        for letters in [&['a', 'b'][..], &['b', 'é'][..], &[][..]] {
            let alphabet = Alphabet::new(letters.iter().copied());
            for word in words(&['a', 'b', 'é'], 6) {
                let edits = editor.edits(&word, &alphabet);
                let unique: HashSet<_> = edits.iter().cloned().collect();
                assert_eq!(unique.len(), edits.len(), "{word:?}");
                assert_eq!(unique, reference(&word, letters), "{word:?}");
            }
        }
    }

    #[test]
    fn visited_hashes_match_the_edited_words() {
        let mut editor = Editor::default();
        let alphabet = Alphabet::new(['a', 'b', 'ñ']);
        for word in words(&['a', 'b', 'c'], 5) {
            editor.visit(&word, &alphabet, |hash, edit| {
                assert_eq!(hash, hash_word(&edit.apply(&word)), "{word:?} {edit:?}");
            });
        }
    }
}
