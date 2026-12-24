//! Block quotes and spoilers.

use super::scan::Scan;
use super::{Parser, Rule, State, Stop};
use crate::plan::Used;
use crate::text::{after, byte_at, expand_leading_tab, expand_tab, is_filled, part, run};
use crate::token::{Kind, Token};

const START_RULES: [Rule; 3] = [Rule::BlankLine, Rule::IndentCode, Rule::FencedCode];
const BREAK_RULES: [Rule; 5] = [
    Rule::BlankLine,
    Rule::ThematicBreak,
    Rule::FencedCode,
    Rule::List,
    Rule::BlockHtml,
];

/// The text of a quote, `BlockParser.extract_block_quote`.
struct Quote {
    text: String,
    /// The end of the block that ended the quote.
    end: Option<usize>,
    /// The lines without `>`, as numbers of characters before them.
    lazy_lines: Vec<usize>,
}

/// The text of a line after `>`.
fn quoted(line: &str) -> Option<String> {
    let indent = run(line, 0, |byte| byte == b' ');
    if indent > 3 || byte_at(line, indent) != Some(b'>') {
        return None;
    }
    let text = expand_leading_tab(after(line, indent + 1), 3);
    Some(text.strip_prefix(' ').unwrap_or(&text).to_owned())
}

impl<'s> State<'s> {
    /// The index of the character with a number, for each number.
    fn set_lazy_lines(&mut self, numbers: &[usize]) {
        let mut wanted = numbers.iter().peekable();
        for (number, (index, _)) in self.src.char_indices().enumerate() {
            match wanted.peek() {
                None => break,
                Some(&&next) if next == number => {
                    self.lazy_lines.push(index);
                    wanted.next();
                }
                _ => {}
            }
        }
    }
}

impl Parser<'_> {
    fn extract(&mut self, state: &mut State<'_>) -> Result<Quote, Stop> {
        let src = state.src;
        let mut quote = Quote {
            text: quoted(state.line()).ok_or(Stop::Decline)?,
            end: None,
            lazy_lines: Vec::new(),
        };
        let needs_marker = Scan::new(&START_RULES).at(&quote.text, 0).is_some();
        self.plan.mark(Used::QuoteStart);
        if !needs_marker {
            self.plan.mark(Used::QuoteBreak);
        }
        state.cursor = state.line_end();
        let mut is_after_blank = false;
        let (mut count, mut counted) = (0, 0);
        while state.cursor < src.len() {
            let line = state.line();
            if let Some(text) = quoted(line) {
                is_after_blank = !is_filled(&text);
                quote.text.push_str(&text);
                state.cursor += line.len();
                continue;
            }
            if needs_marker || is_after_blank {
                break;
            }
            if let Some(found) = Scan::new(&BREAK_RULES).at(src, state.cursor) {
                quote.end = self.apply_after(found, state)?;
                if quote.end.is_some() {
                    break;
                }
            }
            count += part(&quote.text, counted..quote.text.len()).chars().count();
            counted = quote.text.len();
            quote.lazy_lines.push(count);
            quote.text.push_str(&expand_leading_tab(line, 3));
            state.cursor += line.len();
        }
        quote.text = expand_tab(std::mem::take(&mut quote.text));
        Ok(quote)
    }

    /// `BlockParser.parse_block_quote`.
    pub(super) fn quote(&mut self, state: &mut State<'_>) -> Result<usize, Stop> {
        let quote = self.extract(state)?;
        self.add_quote(
            state,
            &quote,
            Kind::BlockQuote,
            &[Rule::BlockQuote, Rule::List],
        )
    }

    fn add_quote(
        &mut self,
        state: &mut State<'_>,
        quote: &Quote,
        kind: Kind,
        unwanted: &[Rule],
    ) -> Result<usize, Stop> {
        let mut child = state.child(&quote.text);
        child.set_lazy_lines(&quote.lazy_lines);
        let plan = self.plan;
        if state.depth >= plan.max_block_level - 1 {
            plan.mark(if unwanted.len() > 1 {
                Used::DeepQuote
            } else {
                Used::DeepSpoiler
            });
            let rules = without(&plan.quote_rules, unwanted);
            self.parse(&mut child, &rules)?;
        } else {
            plan.mark(Used::Quote);
            self.parse(&mut child, &plan.quote_rules)?;
        }
        let token = Token::parent(kind, child.tokens);
        if let Some(end) = quote.end {
            state.prepend(token);
            return Ok(end);
        }
        state.tokens.push(token);
        Ok(state.cursor)
    }

    /// `plugins.spoiler.parse_block_spoiler`.
    pub(super) fn spoiler(&mut self, state: &mut State<'_>) -> Result<usize, Stop> {
        let mut quote = self.extract(state)?;
        if !quote.text.ends_with('\n') {
            quote.text.push('\n');
        }
        let kind = match spoiler_text(&quote.text) {
            Some(text) if state.depth == 0 => {
                quote.text = text;
                Kind::BlockSpoiler
            }
            _ => Kind::BlockQuote,
        };
        let is_deep = state.depth >= self.plan.max_block_level - 1;
        if is_deep && !self.plan.quote_rules.contains(&Rule::BlockQuote) {
            return Err(Stop::Decline);
        }
        self.add_quote(state, &quote, kind, &[Rule::BlockQuote])
    }
}

/// Rules without some of them.
pub fn without(rules: &[Rule], unwanted: &[Rule]) -> Vec<Rule> {
    let mut rules = rules.to_vec();
    rules.retain(|rule| !unwanted.contains(rule));
    rules
}

/// The text without `!` if all lines start with one. An empty line may come after them.
fn spoiler_text(text: &str) -> Option<String> {
    let lines = text.strip_suffix('\n').filter(|text| text.ends_with('\n'));
    let end = if lines.is_some() { "\n" } else { "" };
    let text = lines.unwrap_or(text);
    let mut made = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let indent = run(line, 0, |byte| byte == b' ');
        if indent > 3 || byte_at(line, indent) != Some(b'!') {
            return None;
        }
        let rest = after(line, indent + 1);
        made.push_str(rest.strip_prefix(' ').unwrap_or(rest));
    }
    made.push_str(end);
    Some(made)
}
