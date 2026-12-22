//! Converts between positions in bytes and in characters.

const BLOCK: usize = 128;

/// The number of characters before each block of a text. Empty for ASCII texts, where both positions are the same.
#[derive(Default)]
pub struct Positions(Vec<usize>);

impl Positions {
    pub fn new(text: &str) -> Self {
        if text.is_ascii() {
            return Self::default();
        }
        let blocks = text.as_bytes().chunks(BLOCK);
        let counts = blocks.scan(0, |total, block| {
            let before = *total;
            *total += count(block);
            Some(before)
        });
        Self(counts.collect())
    }

    /// The number of characters before a byte position.
    pub fn character(&self, text: &str, byte: usize) -> usize {
        let block = byte / BLOCK;
        let Some(before) = self.0.get(block).or(self.0.last()) else {
            return byte;
        };
        let start = block.min(self.0.len() - 1) * BLOCK;
        before + count(text.as_bytes().get(start..byte).unwrap_or_default())
    }

    /// The byte position after a number of characters, at most the end of the text.
    pub fn byte(&self, text: &str, character: usize) -> usize {
        let block = self.0.partition_point(|&before| before <= character);
        let Some(before) = block.checked_sub(1).and_then(|block| self.0.get(block)) else {
            return character.min(text.len());
        };
        let start = (block - 1) * BLOCK;
        let rest = text.as_bytes().get(start..).unwrap_or_default();
        rest.iter()
            .enumerate()
            .filter(|(_, byte)| is_start(**byte))
            .nth(character - before)
            .map_or(text.len(), |(step, _)| start + step)
    }
}

fn count(bytes: &[u8]) -> usize {
    bytes.iter().filter(|byte| is_start(**byte)).count()
}

/// Whether a byte is the first one of a character.
fn is_start(byte: u8) -> bool {
    byte & 0xc0 != 0x80
}
