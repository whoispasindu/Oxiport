//! Reads a document in the same steps as the original's `Parser`.

mod keys;
mod number;
mod strings;
mod tables;
mod values;

use crate::stop::Stop;
use crate::tree::{Done, Item, NotMine, Tree, Trivia};

pub use number::has_plain_sign;

/// How deep things may be inside each other. The original code reads deeper documents.
const MOST_DEEP: usize = 40;

/// The position in the text, and what was read before it.
#[derive(Debug)]
struct Parser<'a> {
    src: &'a str,
    /// The next byte.
    at: usize,
    /// Where the current part began.
    mark: usize,
    depth: usize,
    /// The names of the arrays of tables that are being read.
    aots: Vec<Vec<usize>>,
    tree: Tree<'a>,
}

/// Reads a document. Gives its parts and its outer container.
pub fn parse(src: &str) -> Result<(Tree<'_>, usize), Stop> {
    let mut parser = Parser {
        src,
        at: 0,
        mark: 0,
        depth: 0,
        aots: Vec::new(),
        tree: Tree::default(),
    };
    let root = parser.document();
    if let Some(error) = parser.tree.raised.take() {
        return Err(Stop::Raised(error));
    }
    Ok((parser.tree, root?))
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// A control character that may not be in a comment or a short string.
fn is_control(byte: u8) -> bool {
    (byte < 0x20 && byte != b'\t') || byte == 0x7f
}

impl<'a> Parser<'a> {
    fn is_end(&self) -> bool {
        self.at >= self.src.len()
    }

    /// The next byte, or nothing at the end.
    fn peek(&self) -> Option<u8> {
        self.peek_after(0)
    }

    fn peek_after(&self, count: usize) -> Option<u8> {
        self.src.as_bytes().get(self.at + count).copied()
    }

    /// The text that is left.
    fn rest(&self) -> &'a str {
        self.src.get(self.at..).unwrap_or_default()
    }

    /// The text from a position to here.
    fn since(&self, start: usize) -> &'a str {
        self.src.get(start..self.at).unwrap_or_default()
    }

    /// Goes on as long as the bytes fit.
    fn skip(&mut self, fits: impl Fn(u8) -> bool) -> &'a str {
        let start = self.at;
        let rest = self.rest().bytes();
        self.at += rest.take_while(|&byte| fits(byte)).count();
        self.since(start)
    }

    fn expect(&mut self, byte: u8) -> Done<()> {
        if self.peek() != Some(byte) {
            return Err(NotMine);
        }
        self.at += 1;
        Ok(())
    }

    /// A carriage return has to stand before a line feed.
    fn check_return(&self) -> Done<()> {
        match (self.peek(), self.peek_after(1)) {
            (Some(b'\r'), Some(b'\n')) => Ok(()),
            (Some(b'\r'), _) => Err(NotMine),
            _ => Ok(()),
        }
    }

    /// `Parser.parse`.
    fn document(&mut self) -> Done<usize> {
        let root = self.tree.add_container();
        while !self.is_end() && self.peek() != Some(b'[') {
            let Some((key, item)) = self.item()? else {
                break;
            };
            if !self.merge_space(item, root)? {
                self.tree.append_any(root, &key, item, true)?;
            }
            self.mark = self.at;
        }
        while !self.is_end() {
            let (key, item) = self.table(&[])?;
            self.tree.append(root, Some(key), item, true)?;
        }
        Ok(root)
    }

    /// Joins white space with that before it.
    fn merge_space(&mut self, item: Item<'a>, container: usize) -> Done<bool> {
        let Item::Space(space) = item else {
            return Ok(false);
        };
        let Some(Item::Space(before)) = self.tree.last_item(container)? else {
            return Ok(false);
        };
        let start = self.at - (before.len() + space.len());
        *before = self.src.get(start..self.at).ok_or(NotMine)?;
        Ok(true)
    }

    /// `Parser._parse_item`: white space, a comment, or a key with its value. Gives nothing before a table.
    fn item(&mut self) -> Done<Option<(Vec<usize>, Item<'a>)>> {
        self.mark = self.at;
        loop {
            match self.peek() {
                Some(b'\n') => {
                    self.at += 1;
                    return Ok(Some((Vec::new(), Item::Space(self.since(self.mark)))));
                }
                Some(b' ' | b'\t' | b'\r') => {
                    self.check_return()?;
                    self.at += 1;
                    if self.is_end() {
                        return Ok(Some((Vec::new(), Item::Space(self.since(self.mark)))));
                    }
                }
                Some(b'#') => {
                    let mut trivia = Trivia {
                        indent: self.since(self.mark).into(),
                        ..Trivia::default()
                    };
                    self.comment(&mut trivia, true)?;
                    return Ok(Some((Vec::new(), self.tree.add_comment(trivia))));
                }
                Some(b'[') => return Ok(None),
                _ => break,
            }
        }
        self.at = self.mark;
        let (key, value) = self.key_value(true)?;
        Ok(Some((key, self.tree.add_value(value))))
    }

    /// `Parser._parse_comment_trail`: what stands behind a value or a table.
    fn comment(&mut self, trivia: &mut Trivia<'a>, has_trail: bool) -> Done<()> {
        (trivia.comment_ws, trivia.comment, trivia.trail) = ("", "", "");
        if self.is_end() {
            return Ok(());
        }
        self.mark = self.at;
        loop {
            match self.peek() {
                Some(b'#') => {
                    trivia.comment_ws = self.since(self.mark);
                    trivia.comment = self.skip(|byte| !is_control(byte));
                    if !matches!(self.peek(), None | Some(b'\n' | b'\r')) {
                        return Err(NotMine);
                    }
                    self.mark = self.at;
                    break;
                }
                None | Some(b'\n') => break,
                Some(b' ' | b'\t' | b'\r') => {
                    self.check_return()?;
                    self.at += 1;
                }
                _ => return Err(NotMine),
            }
        }
        if has_trail {
            self.trail(trivia)?;
        }
        Ok(())
    }

    fn trail(&mut self, trivia: &mut Trivia<'a>) -> Done<()> {
        self.skip(is_space);
        self.check_return()?;
        if self.peek() == Some(b'\r') {
            self.at += 1;
        }
        if self.peek() == Some(b'\n') {
            self.at += 1;
        }
        trivia.trail = self.since(self.mark);
        Ok(())
    }
}
