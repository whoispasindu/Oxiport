//! Reading the packed tables that `scripts/phonenumbers_tables.py` writes.

use std::cmp::Ordering;

const NO_LANGUAGE: u32 = 0xff;

fn number(bytes: &[u8], position: usize) -> u32 {
    let start = position * 4;
    bytes
        .get(start..start + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}

fn short_number(bytes: &[u8], position: usize) -> usize {
    let start = position * 2;
    bytes
        .get(start..start + 2)
        .and_then(|bytes| bytes.try_into().ok())
        .map_or(0, |bytes| usize::from(u16::from_le_bytes(bytes)))
}

fn sections<const N: usize>(table: &'static [u8]) -> [&'static [u8]; N] {
    let mut start = N * 4;
    std::array::from_fn(|position| {
        let end = start + number(table, position) as usize;
        let section = table.get(start..end).unwrap_or_default();
        start = end;
        section
    })
}

/// Parts of different lengths, one after the other.
#[derive(Clone, Copy, Debug)]
struct Slices {
    bytes: &'static [u8],
    count: usize,
}

impl Slices {
    fn new(bytes: &'static [u8]) -> Self {
        let last = |position| (position + 1) * 4 + number(bytes, position) as usize == bytes.len();
        let count = (0..bytes.len() / 4).find(|&position| last(position));
        let count = count.unwrap_or_default();
        Self { bytes, count }
    }

    fn get(&self, position: usize) -> &'static [u8] {
        let texts = (self.count + 1) * 4;
        let start = texts + number(self.bytes, position) as usize;
        let end = texts + number(self.bytes, position + 1) as usize;
        self.bytes.get(start..end).unwrap_or_default()
    }

    fn text(&self, position: usize) -> &'static str {
        std::str::from_utf8(self.get(position)).unwrap_or_default()
    }

    fn position(&self, wanted: &str) -> Option<usize> {
        (0..self.count).find(|&position| self.text(position) == wanted)
    }
}

/// A table of prefixes and what is known about the numbers that start with them.
#[derive(Clone, Copy, Debug)]
pub struct Prefixes {
    prefixes: &'static [u8],
    entries: &'static [u8],
    items: Slices,
    languages: Slices,
    strings: Slices,
}

/// The languages or texts of one prefix.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    items: &'static [u8],
    languages: Slices,
    strings: Slices,
}

/// Compare a prefix with digits as texts; a shorter text that is the start of the other comes first.
fn compare(prefix: u32, digits: &[u8]) -> Ordering {
    let mut buffer = [0; 10];
    let mut start = buffer.len();
    let mut rest = prefix;
    while rest > 0 {
        start -= 1;
        if let Some(place) = buffer.get_mut(start) {
            *place = b'0' + (rest % 10) as u8;
        }
        rest /= 10;
    }
    buffer.get(start..).unwrap_or_default().cmp(digits)
}

impl Prefixes {
    /// Open a packed table.
    pub fn new(table: &'static [u8]) -> Self {
        let [prefixes, entries, items, languages, strings] = sections(table);
        Self {
            prefixes,
            entries,
            items: Slices::new(items),
            languages: Slices::new(languages),
            strings: Slices::new(strings),
        }
    }

    /// The number of prefixes.
    pub fn len(&self) -> usize {
        self.prefixes.len() / 4
    }

    /// The prefix at a position.
    pub fn prefix(&self, position: usize) -> u32 {
        number(self.prefixes, position)
    }

    /// The number of different entries.
    pub fn entry_count(&self) -> usize {
        self.items.count
    }

    /// Which entry belongs to the prefix at a position.
    pub fn entry_number(&self, position: usize) -> usize {
        short_number(self.entries, position)
    }

    /// An entry.
    pub fn entry(&self, number: usize) -> Entry {
        Entry {
            items: self.items.get(number),
            languages: self.languages,
            strings: self.strings,
        }
    }

    /// The number of the entry of exactly this prefix.
    pub fn find(&self, prefix: &[u8]) -> Option<usize> {
        let (mut low, mut high) = (0, self.len());
        while low < high {
            let middle = low + (high - low) / 2;
            match compare(self.prefix(middle), prefix) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Some(self.entry_number(middle)),
            }
        }
        None
    }
}

impl Entry {
    /// All languages with their texts. Time zones have no language.
    pub fn items(self) -> impl Iterator<Item = (Option<&'static str>, &'static str)> {
        (0..self.items.len() / 4).map(move |position| {
            let item = number(self.items, position);
            let language = item & NO_LANGUAGE;
            let language =
                (language != NO_LANGUAGE).then(|| self.languages.text(language as usize));
            (language, self.strings.text((item >> 8) as usize))
        })
    }

    /// The text in a language.
    pub fn get(self, language: &str) -> Option<&'static str> {
        self.items()
            .find(|(own, _)| *own == Some(language))
            .map(|(_, text)| text)
    }
}

/// A table of the names of regions in many languages.
#[derive(Clone, Copy, Debug)]
pub struct Names {
    regions: Slices,
    languages: Slices,
    numbers: &'static [u8],
    strings: Slices,
}

impl Names {
    /// Open a packed table.
    pub fn new(table: &'static [u8]) -> Self {
        let [regions, languages, numbers, strings] = sections(table);
        Self {
            regions: Slices::new(regions),
            languages: Slices::new(languages),
            numbers,
            strings: Slices::new(strings),
        }
    }

    /// The name of a region, which can be a reference such as `*en`, and None for an unknown language.
    pub fn get(&self, region: &str, language: &str) -> Option<&'static str> {
        let region = self.regions.position(region)?;
        Some(self.name(region, self.languages.position(language)?))
    }

    fn name(&self, region: usize, language: usize) -> &'static str {
        let number = short_number(self.numbers, region * self.languages.count + language);
        self.strings.text(number)
    }

    /// All regions with their names by language.
    pub fn all(
        &self,
    ) -> impl Iterator<
        Item = (
            &'static str,
            impl Iterator<Item = (&'static str, &'static str)>,
        ),
    > {
        (0..self.regions.count).map(move |region| {
            let names = (0..self.languages.count)
                .map(move |language| (self.languages.text(language), self.name(region, language)));
            (self.regions.text(region), names)
        })
    }
}
