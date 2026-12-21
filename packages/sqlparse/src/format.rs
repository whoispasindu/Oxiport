//! `format` and `split` from text to text.

use std::ops::Range;

use crate::chars::is_space;
use crate::filters::{
    Aligned, Output, Reindent, serialize, space_operators, strip_comments, strip_spaces,
};
use crate::group::{Limits, group};
use crate::kind::Kind;
use crate::lex::{Token, lex};
use crate::lexicon::Lexicon;
use crate::options::Options;
use crate::split::split;
use crate::stop::Stop;
use crate::tree::{MOST_ADDED, ROOT, Tree};

/// Deeper statements go to the original code, which has a recursion limit.
const DEEPEST: usize = 60;

/// Format all statements of a text.
pub fn format(
    text: &str,
    lexicon: &Lexicon,
    options: &Options,
    limits: Limits,
) -> Result<String, Stop> {
    let mut tokens = lex(text, lexicon)?;
    let changed;
    let text = if options.preprocess.is_empty() {
        text
    } else {
        changed = options.preprocess.apply(text, &mut tokens)?;
        &changed
    };
    let mut formatter = Formatter {
        options,
        limits,
        reindent: options.reindent.as_ref().map(Reindent::new),
        aligned: options.aligned.map(Aligned::new),
        output: options.output.map(Output::new),
        separator: None,
    };
    let mut out = String::with_capacity(text.len());
    for range in split(text, &tokens) {
        let tokens = tokens.get(range).unwrap_or_default();
        if options.needs_groups() {
            formatter.grouped(text, tokens, &mut out)?;
        } else {
            formatter.flat(text, tokens, &mut out);
        }
        if out.len() > text.len() + MOST_ADDED {
            return Err(Stop::Decline);
        }
    }
    Ok(out)
}

struct Formatter<'a> {
    options: &'a Options,
    limits: Limits,
    reindent: Option<Reindent<'a>>,
    aligned: Option<Aligned>,
    output: Option<Output>,
    separator: Option<&'static str>,
}

impl Formatter<'_> {
    fn flat(&mut self, text: &str, tokens: &[Token], out: &mut String) {
        let statement = slice(text, tokens);
        let Some(output) = &mut self.output else {
            return serialize(statement, out);
        };
        let tokens = tokens.iter().map(|token| {
            let value = text.get(token.start..token.end).unwrap_or_default();
            (value, token.kind.is_space())
        });
        serialize(&output.write(statement, tokens), out);
    }

    fn grouped(&mut self, text: &str, tokens: &[Token], out: &mut String) -> Result<(), Stop> {
        let mut tree = Tree::new(text, tokens);
        group(&mut tree, self.limits)?;
        if tree.depth(ROOT) > DEEPEST {
            return Err(Stop::Decline);
        }
        if self.options.space_operators {
            space_operators(&mut tree, ROOT)?;
        }
        if self.options.strip_comments {
            strip_comments(&mut tree, ROOT)?;
        }
        if self.options.strip_spaces {
            strip_spaces(&mut tree, ROOT)?;
        }
        if let Some(reindent) = &mut self.reindent {
            reindent.process(&mut tree, ROOT)?;
            if let Some(separator) = self.separator {
                let lines = tree.make(Kind::Whitespace, separator)?;
                tree.insert_loose(ROOT, 0, lines);
            }
        }
        if let Some(aligned) = &mut self.aligned {
            aligned.process(&mut tree)?;
        }
        let mut statement = String::new();
        tree.write(ROOT, &mut statement);
        let ends_line = statement.ends_with('\n') && self.output.is_none();
        self.separator = Some(if ends_line { "\n" } else { "\n\n" });
        if let Some(output) = &mut self.output {
            let tokens = tree.children(ROOT).iter();
            let tokens = tokens.map(|&id| (tree.value(id), tree.is_space(id)));
            statement = output.write(&statement, tokens);
        }
        serialize(&statement, out);
        Ok(())
    }
}

/// Find the statements of a text, without whitespace around them.
pub fn split_text(
    text: &str,
    lexicon: &Lexicon,
    strip_semicolon: bool,
) -> Result<Vec<Range<usize>>, Stop> {
    let tokens = lex(text, lexicon)?;
    let statements = split(text, &tokens).into_iter().map(|range| {
        let tokens = tokens.get(range).unwrap_or_default();
        let tokens = if strip_semicolon {
            without_semicolon(text, tokens)
        } else {
            tokens
        };
        let start = tokens.first().map_or(0, |token| token.start);
        let statement = slice(text, tokens);
        let trimmed = statement.trim_start_matches(is_space);
        let start = start + statement.len() - trimmed.len();
        start..start + trimmed.trim_end_matches(is_space).len()
    });
    Ok(statements.collect())
}

/// What `StripTrailingSemicolonFilter` keeps.
fn without_semicolon<'a>(text: &str, tokens: &'a [Token]) -> &'a [Token] {
    let is_kept =
        |token: &Token| !token.kind.is_space() && text.get(token.start..token.end) != Some(";");
    let end = tokens
        .iter()
        .rposition(is_kept)
        .map_or(0, |index| index + 1);
    tokens.get(..end).unwrap_or_default()
}

fn slice<'a>(text: &'a str, tokens: &[Token]) -> &'a str {
    let start = tokens.first().map_or(0, |token| token.start);
    let end = tokens.last().map_or(0, |token| token.end);
    text.get(start..end).unwrap_or_default()
}
