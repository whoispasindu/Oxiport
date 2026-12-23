//! Python's rules for text: spaces, lines, printable characters and lower case.

use std::cell::Cell;
use std::sync::RwLock;

use pyo3::prelude::*;

/// Whether `str.isspace()` accepts the character.
pub fn is_space(c: char) -> bool {
    match c {
        ' ' | '\t'..='\r' | '\x1c'..='\x1f' => true,
        c if c.is_ascii() => false,
        '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' => true,
        '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' => true,
        _ => false,
    }
}

/// `str.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `str.lstrip()`.
pub fn lstrip(text: &str) -> &str {
    text.trim_start_matches(is_space)
}

/// `str.rstrip()`.
pub fn rstrip(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// The words of `str.split()`.
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|word| !word.is_empty())
}

/// `len()` of a Python string.
pub fn len(text: &str) -> usize {
    text.chars().count()
}

/// Whether the text begins with a space.
pub fn starts_with_space(text: &str) -> bool {
    text.chars().next().is_some_and(is_space)
}

/// Whether the text ends with a space.
pub fn ends_with_space(text: &str) -> bool {
    text.chars().next_back().is_some_and(is_space)
}

/// `" ".join(text.split())`.
pub fn trim(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in words(text) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Whether `trim` would return the text as it is.
pub fn is_trimmed(text: &str) -> bool {
    let mut space = true;
    for c in text.chars() {
        if is_space(c) {
            if space || c != ' ' {
                return false;
            }
            space = true;
        } else {
            space = false;
        }
    }
    !space || text.is_empty()
}

/// Measures `len(trim(...))` of text that arrives in pieces.
#[derive(Default)]
pub struct TrimmedLen {
    len: usize,
    space: bool,
}

impl TrimmedLen {
    /// Add a piece.
    pub fn add(&mut self, text: &str) {
        for c in text.chars() {
            if is_space(c) {
                self.space = true;
            } else {
                self.len += 1 + usize::from(self.space && self.len > 0);
                self.space = false;
            }
        }
    }

    /// The length so far.
    pub fn get(&self) -> usize {
        self.len
    }
}

/// The lines of `str.splitlines()`.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.char_indices().find(|(_, c)| is_line_end(*c));
        let Some((start, c)) = end else {
            return Some(std::mem::take(&mut rest));
        };
        let (line, tail) = rest.split_at(start);
        rest = tail
            .strip_prefix("\r\n")
            .unwrap_or_else(|| tail.get(c.len_utf8()..).unwrap_or(""));
        Some(line)
    })
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n'..='\r' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// The character that `re.IGNORECASE` compares with ASCII letters.
pub fn fold(c: char) -> char {
    match c {
        '\u{130}' | '\u{131}' => 'i',
        '\u{17f}' => 's',
        '\u{212a}' => 'k',
        c => c.to_ascii_lowercase(),
    }
}

/// `fold` for a whole text.
pub fn fold_all(text: &str) -> String {
    text.chars().map(fold).collect()
}

/// Whether the text holds a character that shows, spaces and zero-width joiners do not count.
pub fn is_visible(text: Option<&str>) -> bool {
    text.is_some_and(|text| text.chars().any(|c| !is_space(c) && !is_joiner(c)))
}

/// Whether the character is a zero-width joiner or non-joiner.
pub fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}')
}

const PRINTABLE: usize = 0;
const WORD: usize = 1;
const BLOCK: u32 = 512;
const DECIMAL: usize = 2;
type Block = [[u64; 8]; 3];

/// The answers of the running Python version, filled in when they are first needed.
static BLOCKS: RwLock<Vec<Option<Box<Block>>>> = RwLock::new(Vec::new());

thread_local! {
    static MISSED: Cell<bool> = const { Cell::new(false) };
}

/// Whether Python could not answer since the last time this was asked, so that the results are wrong.
pub fn take_missed() -> bool {
    MISSED.replace(false)
}

fn ask(c: char, kind: usize) -> bool {
    let (block, bit) = ((c as u32 / BLOCK) as usize, c as u32 % BLOCK);
    let look = |table: &Block| table[kind][(bit / 64) as usize] >> (bit % 64) & 1 == 1;
    if let Ok(blocks) = BLOCKS.read()
        && let Some(Some(table)) = blocks.get(block)
    {
        return look(table);
    }
    let Ok(table) = Python::attach(|py| load(py, block as u32 * BLOCK)) else {
        MISSED.set(true);
        return false;
    };
    let answer = look(&table);
    if let Ok(mut blocks) = BLOCKS.write() {
        if blocks.len() <= block {
            blocks.resize_with(block + 1, || None);
        }
        blocks[block] = Some(Box::new(table));
    }
    answer
}

fn load(py: Python<'_>, start: u32) -> PyResult<Block> {
    let mut table = [[0; 8]; 3];
    for offset in 0..BLOCK {
        let Some(c) = char::from_u32(start + offset) else {
            continue;
        };
        let text = c.to_string().into_pyobject(py)?;
        for (kind, method) in ["isprintable", "isalnum", "isdecimal"]
            .into_iter()
            .enumerate()
        {
            let answer: bool = text.call_method0(method)?.extract()?;
            table[kind][(offset / 64) as usize] |= u64::from(answer) << (offset % 64);
        }
    }
    Ok(table)
}

/// Whether `\w` matches the character.
pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric() || c == '_'
    } else {
        ask(c, WORD)
    }
}

/// `str.isdecimal()` of a character.
pub fn is_decimal(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_digit()
    } else {
        ask(c, DECIMAL)
    }
}

fn is_kept(c: char) -> bool {
    if c.is_ascii() {
        return !c.is_ascii_control() || is_space(c);
    }
    is_space(c) || is_joiner(c) || ask(c, PRINTABLE)
}

/// `remove_control_characters`.
pub fn clean(text: &str) -> std::borrow::Cow<'_, str> {
    if text.chars().all(is_kept) {
        text.into()
    } else {
        text.chars()
            .filter(|c| is_kept(*c))
            .collect::<String>()
            .into()
    }
}

/// `line_processing`.
pub fn clean_line(line: &str, preserve_space: bool, trailing_space: bool) -> Option<String> {
    let mut text = std::borrow::Cow::Borrowed(line);
    for (entity, c) in [("&#13;", "\r"), ("&#10;", "\n"), ("&nbsp;", "\u{a0}")] {
        if text.contains(entity) {
            text = text.replace(entity, c).into();
        }
    }
    let mut out = clean(&text).into_owned();
    if !preserve_space {
        out = if is_trimmed(&out) { out } else { trim(&out) };
        if out.is_empty() {
            return None;
        }
        if trailing_space {
            if starts_with_space(line) {
                out.insert(0, ' ');
            }
            if ends_with_space(line) {
                out.push(' ');
            }
        }
    }
    if out.contains(is_joiner) && !is_visible(Some(&out)) {
        None
    } else {
        Some(out)
    }
}

/// `sanitize` for text that is a single line or many.
pub fn sanitize(text: &str, preserve_space: bool, trailing_space: bool) -> Option<String> {
    if trailing_space {
        return clean_line(text, preserve_space, true);
    }
    let mut out = String::with_capacity(text.len());
    for line in lines(text).filter_map(|line| clean_line(line, preserve_space, false)) {
        if !line.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&line);
        }
    }
    Some(if out.contains('\u{2424}') {
        out.replace('\u{2424}', "")
    } else {
        out
    })
}
