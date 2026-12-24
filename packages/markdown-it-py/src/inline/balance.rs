//! `balance_pairs` and `fragments_join`.

use std::collections::HashMap;

use super::state::{Delimiter, State};
use crate::config::{Context, Outcome};
use crate::token::Token;

struct Balance {
    /// The lower limits of the search, for each marker and kind of closer.
    bottoms: HashMap<u8, [i64; 6]>,
    jumps: Vec<i64>,
    header: usize,
    last_token: i64,
}

fn slot(closer: &Delimiter) -> usize {
    (if closer.open { 3 } else { 0 }) + (closer.length % 3) as usize
}

fn is_odd_match(opener: &Delimiter, closer: &Delimiter) -> bool {
    (opener.close || closer.open)
        && (opener.length + closer.length) % 3 == 0
        && (opener.length % 3 != 0 || closer.length % 3 != 0)
}

impl Balance {
    fn jump(&self, at: i64) -> i64 {
        usize::try_from(at)
            .ok()
            .and_then(|at| self.jumps.get(at))
            .copied()
            .unwrap_or(0)
    }

    fn set_jump(&mut self, at: usize, value: i64) {
        if let Some(jump) = self.jumps.get_mut(at) {
            *jump = value;
        }
    }

    /// Takes `opener` for the closer at `closer_at`.
    fn pair(&mut self, list: &mut [Delimiter], opener_at: usize, closer_at: usize) {
        let jump = match opener_at.checked_sub(1) {
            Some(before) if list.get(before).is_some_and(|d| !d.open) => {
                self.jump(before as i64) + 1
            }
            _ => 0,
        };
        self.set_jump(closer_at, (closer_at - opener_at) as i64 + jump);
        self.set_jump(opener_at, jump);
        if let Some(closer) = list.get_mut(closer_at) {
            closer.open = false;
        }
        if let Some(opener) = list.get_mut(opener_at) {
            opener.end = Some(closer_at);
            opener.close = false;
        }
        self.last_token = -2;
    }

    fn close(
        &mut self,
        list: &mut [Delimiter],
        at: usize,
        context: &mut Context<'_>,
    ) -> Outcome<()> {
        let Some(closer) = list.get(at).copied() else {
            return Ok(());
        };
        let bottoms = self.bottoms.entry(closer.marker).or_insert([-1; 6]);
        let lowest = bottoms.get(slot(&closer)).copied().unwrap_or(-1);
        let header = self.header as i64;
        let mut opener_at = header - self.jump(header) - 1;
        let mut new_lowest = opener_at;
        while opener_at > lowest {
            context.watch.step()?;
            let place = opener_at as usize;
            let Some(opener) = list.get(place).copied() else {
                break;
            };
            if opener.marker == closer.marker
                && opener.open
                && opener.end.is_none()
                && !is_odd_match(&opener, &closer)
            {
                self.pair(list, place, at);
                new_lowest = -1;
                break;
            }
            opener_at -= self.jump(opener_at) + 1;
        }
        if new_lowest != -1
            && let Some(closer) = list.get(at)
            && let Some(bottoms) = self.bottoms.get_mut(&closer.marker)
            && let Some(bottom) = bottoms.get_mut(slot(closer))
        {
            *bottom = new_lowest;
        }
        Ok(())
    }
}

/// `processDelimiters`
fn process(list: &mut [Delimiter], context: &mut Context<'_>) -> Outcome<()> {
    let mut balance = Balance {
        bottoms: HashMap::new(),
        jumps: Vec::with_capacity(list.len()),
        header: 0,
        last_token: -2,
    };
    for at in 0..list.len() {
        context.watch.step()?;
        let Some(closer) = list.get(at).copied() else {
            break;
        };
        balance.jumps.push(0);
        let header = list.get(balance.header).map(|d| d.marker);
        if header != Some(closer.marker) || balance.last_token != closer.token as i64 - 1 {
            balance.header = at;
        }
        balance.last_token = closer.token as i64;
        if closer.close {
            balance.close(list, at, context)?;
        }
    }
    Ok(())
}

pub fn pairs(state: &mut State<'_, '_>) -> Outcome<()> {
    for at in std::iter::once(0).chain(state.tag_lists.iter().copied()) {
        if let Some(list) = state.lists.get_mut(at) {
            process(list, state.context)?;
        }
    }
    Ok(())
}

/// Puts text tokens that are next to each other into the last of them, and sets the levels.
pub fn join_fragments(tokens: &mut Vec<Token>) {
    let mut level = 0;
    let mut joined: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut rest = std::mem::take(tokens).into_iter().peekable();
    let mut run = String::new();
    while let Some(mut token) = rest.next() {
        level -= i64::from(token.nesting < 0);
        token.level = level;
        level += i64::from(token.nesting > 0);
        if token.kind == "text" && rest.peek().is_some_and(|next| next.kind == "text") {
            run.push_str(&token.content);
            continue;
        }
        if !run.is_empty() {
            run.push_str(&token.content);
            token.content = std::mem::take(&mut run);
        }
        joined.push(token);
    }
    *tokens = joined;
}
