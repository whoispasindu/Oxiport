//! Text indexed by Python character offsets.

use crate::stop::{Found, Watch};

#[derive(Debug)]
pub struct Text<'a> {
    source: &'a str,
    offsets: Option<Vec<usize>>,
}

impl<'a> Text<'a> {
    pub fn new(source: &'a str) -> Found<Self> {
        let offsets = if source.is_ascii() {
            None
        } else {
            let mut watch = Watch::default();
            let mut offsets = Vec::new();
            for (byte, _) in source.char_indices() {
                watch.step()?;
                offsets.push(byte);
            }
            offsets.push(source.len());
            Some(offsets)
        };
        Ok(Self { source, offsets })
    }

    pub fn len(&self) -> usize {
        self.offsets
            .as_ref()
            .map_or(self.source.len(), |o| o.len().saturating_sub(1))
    }

    fn byte(&self, at: usize) -> Option<usize> {
        match &self.offsets {
            Some(offsets) => offsets.get(at).copied(),
            None => Some(at),
        }
    }

    pub fn at(&self, at: usize) -> Option<char> {
        if self.offsets.is_none() {
            return self.source.as_bytes().get(at).copied().map(char::from);
        }
        self.suffix(at)?.chars().next()
    }

    pub fn slice(&self, start: usize, end: usize) -> Option<&'a str> {
        self.source.get(self.byte(start)?..self.byte(end)?)
    }

    pub fn starts(&self, at: usize, pattern: &str) -> bool {
        self.suffix(at)
            .is_some_and(|rest| rest.starts_with(pattern))
    }

    fn suffix(&self, at: usize) -> Option<&'a str> {
        self.source.get(self.byte(at)?..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_positions() -> Found<()> {
        let text = Text::new("aβ😀")?;
        assert_eq!(text.len(), 3);
        assert_eq!(text.at(2), Some('😀'));
        assert_eq!(text.slice(1, 3), Some("β😀"));
        assert_eq!(text.slice(0, 4), None);
        Ok(())
    }
}
