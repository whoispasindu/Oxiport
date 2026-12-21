//! Backtracking execution engine for compiled regex patterns.

use crate::chars::Chars;
use crate::pattern::{
    Anchor, AtomRepeatSpec, Found, LookDir, LookSpec, Node, Pattern, RepeatMode, RepeatSpec,
    letters_of,
};
use crate::stop::{Step, Stop};

const MAX_STEPS: usize = 200_000;
const MAX_DEPTH: usize = 2_000;

/// The matches of a pattern in a text from left to right, as Python's `finditer` gives them.
pub struct Matches<'a> {
    pattern: &'a Pattern,
    engine: Option<Engine<'a>>,
    from: usize,
}

impl Matches<'_> {
    /// Finds the next match. All matches together share one limit of steps.
    pub fn advance(&mut self) -> Step<Option<Found>> {
        let Some(engine) = &mut self.engine else {
            return Ok(None);
        };
        let found = self.pattern.search(engine, self.from)?;
        if let Some(hit) = &found {
            self.from = hit.end + usize::from(hit.start == hit.end);
        }
        Ok(found)
    }
}

impl Pattern {
    /// Prepares to find every match in `text`.
    pub fn matches<'a>(&'a self, chars: &'a Chars, text: &'a [char]) -> Matches<'a> {
        Matches {
            pattern: self,
            engine: self.engine(chars, text, false),
            from: 0,
        }
    }

    /// Finds the leftmost match in `text` starting at or after `from`.
    pub fn find(&self, chars: &Chars, text: &[char], from: usize) -> Step<Option<Found>> {
        match self.engine(chars, text, false) {
            Some(mut engine) => self.search(&mut engine, from),
            None => Ok(None),
        }
    }

    fn search(&self, engine: &mut Engine<'_>, from: usize) -> Step<Option<Found>> {
        let text = engine.text;
        let limit = match text.len().checked_sub(self.min_len) {
            Some(_) if self.anchored_start => 0,
            Some(last_start) => last_start,
            None => return Ok(None),
        };
        for start in from..=limit {
            let next = text.get(start).copied();
            if !self.first.allows(next, engine.chars, self.ignore_case) {
                continue;
            }
            engine.groups.fill(None);
            if engine.eval(&self.root, start, &Cont::Done)? {
                return Ok(Some(Found {
                    start,
                    end: engine.end_pos,
                    groups: engine.groups.clone(),
                }));
            }
        }
        Ok(None)
    }

    /// Matches the pattern starting at exact character position `at`.
    pub fn match_at(&self, chars: &Chars, text: &[char], at: usize) -> Step<Option<Found>> {
        if text
            .len()
            .checked_sub(at)
            .is_none_or(|rem| rem < self.min_len)
            || (self.anchored_start && at > 0)
        {
            return Ok(None);
        }
        if !self
            .first
            .allows(text.get(at).copied(), chars, self.ignore_case)
        {
            return Ok(None);
        }
        let Some(mut engine) = self.engine(chars, text, false) else {
            return Ok(None);
        };
        if engine.eval(&self.root, at, &Cont::Done)? {
            Ok(Some(Found {
                start: at,
                end: engine.end_pos,
                groups: engine.groups,
            }))
        } else {
            Ok(None)
        }
    }

    /// Matches the pattern against the entire `text`.
    pub fn full_match(&self, chars: &Chars, text: &[char]) -> Step<Option<Found>> {
        if text.len() < self.min_len || self.max_len.is_some_and(|m| text.len() > m) {
            return Ok(None);
        }
        if !self
            .first
            .allows(text.first().copied(), chars, self.ignore_case)
        {
            return Ok(None);
        }
        let Some(mut engine) = self.engine(chars, text, true) else {
            return Ok(None);
        };
        if engine.eval(&self.root, 0, &Cont::Done)? {
            Ok(Some(Found {
                start: 0,
                end: engine.end_pos,
                groups: engine.groups,
            }))
        } else {
            Ok(None)
        }
    }

    /// Prepares a match, or returns `None` if `text` lacks characters that every match needs.
    fn engine<'a>(
        &self,
        chars: &'a Chars,
        text: &'a [char],
        require_full: bool,
    ) -> Option<Engine<'a>> {
        let letters = letters_of(chars, text, self.ignore_case);
        self.needs
            .iter()
            .any(|set| set & letters == *set)
            .then(|| Engine {
                chars,
                text,
                letters,
                ignore_case: self.ignore_case,
                require_full,
                groups: vec![None; self.group_count],
                end_pos: 0,
                steps: 0,
                depth: 0,
            })
    }
}

#[derive(Clone, Copy)]
enum LoopMode {
    Greedy,
    Lazy,
}

enum Cont<'a> {
    Done,
    EndAt(usize),
    Seq {
        nodes: &'a [Node],
        next: &'a Cont<'a>,
    },
    GroupEnd {
        index: usize,
        start: usize,
        next: &'a Cont<'a>,
    },
    RepeatAfter {
        spec: &'a RepeatSpec,
        mode: LoopMode,
        count: usize,
        prev_pos: usize,
        next: &'a Cont<'a>,
    },
}

struct Engine<'a> {
    chars: &'a Chars,
    text: &'a [char],
    letters: u128,
    ignore_case: bool,
    require_full: bool,
    groups: Vec<Option<(usize, usize)>>,
    end_pos: usize,
    steps: usize,
    depth: usize,
}

impl Engine<'_> {
    fn enter(&mut self) -> Step<()> {
        self.steps += 1;
        if self.steps > MAX_STEPS || self.depth >= MAX_DEPTH {
            return Err(Stop::Decline);
        }
        self.depth += 1;
        Ok(())
    }

    fn tick(&mut self) -> Step<()> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(Stop::Decline);
        }
        Ok(())
    }

    fn eval<'p>(&mut self, node: &'p Node, pos: usize, next: &Cont<'p>) -> Step<bool> {
        self.enter()?;
        let res = self.eval_inner(node, pos, next);
        self.depth = self.depth.saturating_sub(1);
        res
    }

    fn eval_inner<'p>(&mut self, node: &'p Node, pos: usize, next: &Cont<'p>) -> Step<bool> {
        match node {
            Node::Empty => self.run_cont(next, pos),
            Node::Atom(atom) => {
                if let Some(&ch) = self.text.get(pos)
                    && atom.matches(ch, self.chars, self.ignore_case)
                {
                    self.run_cont(next, pos + 1)
                } else {
                    Ok(false)
                }
            }
            Node::Anchor(anchor) => {
                if self.match_anchor(*anchor, pos) {
                    self.run_cont(next, pos)
                } else {
                    Ok(false)
                }
            }
            Node::Seq(items) => self.eval_seq(items, pos, next),
            Node::Alt(branches) => {
                let ch = self.text.get(pos).copied();
                for branch in branches {
                    if branch.needs & self.letters != branch.needs
                        || !branch.first.allows(ch, self.chars, self.ignore_case)
                    {
                        continue;
                    }
                    if self.eval(&branch.node, pos, next)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Node::Group { index, body } => {
                let after = Cont::GroupEnd {
                    index: *index,
                    start: pos,
                    next,
                };
                self.eval(body, pos, &after)
            }
            Node::AtomRepeat(spec) => self.eval_atom_repeat(spec, pos, next),
            Node::Repeat(spec) => match spec.mode {
                RepeatMode::Greedy => self.eval_repeat(spec, LoopMode::Greedy, 0, pos, next),
                RepeatMode::Lazy => self.eval_repeat(spec, LoopMode::Lazy, 0, pos, next),
                RepeatMode::Possessive => self.eval_possessive(spec, pos, next),
            },
            Node::Look(spec) => self.eval_look(spec, pos, next),
        }
    }

    fn eval_seq<'p>(&mut self, items: &'p [Node], pos: usize, next: &Cont<'p>) -> Step<bool> {
        match items.split_first() {
            None => self.run_cont(next, pos),
            Some((first, [])) => self.eval(first, pos, next),
            Some((first, rest)) => {
                let tail = Cont::Seq { nodes: rest, next };
                self.eval(first, pos, &tail)
            }
        }
    }

    fn run_cont<'p>(&mut self, cont: &Cont<'p>, pos: usize) -> Step<bool> {
        self.enter()?;
        let res = self.run_cont_inner(cont, pos);
        self.depth = self.depth.saturating_sub(1);
        res
    }

    fn run_cont_inner<'p>(&mut self, cont: &Cont<'p>, pos: usize) -> Step<bool> {
        match cont {
            Cont::Done => {
                if self.require_full && pos != self.text.len() {
                    return Ok(false);
                }
                self.end_pos = pos;
                Ok(true)
            }
            Cont::EndAt(target) => Ok(pos == *target),
            Cont::Seq { nodes, next } => self.eval_seq(nodes, pos, next),
            Cont::GroupEnd { index, start, next } => {
                let prev = self.groups.get(*index).copied().flatten();
                if let Some(slot) = self.groups.get_mut(*index) {
                    *slot = Some((*start, pos));
                }
                let ok = self.run_cont(next, pos)?;
                if !ok && let Some(slot) = self.groups.get_mut(*index) {
                    *slot = prev;
                }
                Ok(ok)
            }
            Cont::RepeatAfter {
                spec,
                mode,
                count,
                prev_pos,
                next,
            } => {
                if pos == *prev_pos && *count >= spec.min {
                    return Ok(false);
                }
                self.eval_repeat(spec, *mode, count + 1, pos, next)
            }
        }
    }

    fn match_anchor(&self, anchor: Anchor, pos: usize) -> bool {
        match anchor {
            Anchor::Start => pos == 0,
            Anchor::TextEnd => pos == self.text.len(),
            Anchor::End => {
                pos == self.text.len()
                    || (pos + 1 == self.text.len() && self.text.get(pos) == Some(&'\n'))
            }
            Anchor::WordBoundary => {
                let left = pos > 0
                    && self
                        .text
                        .get(pos - 1)
                        .is_some_and(|&c| self.chars.is_word(c));
                let right = self.text.get(pos).is_some_and(|&c| self.chars.is_word(c));
                left != right
            }
        }
    }

    fn eval_atom_repeat<'p>(
        &mut self,
        spec: &AtomRepeatSpec,
        pos: usize,
        next: &Cont<'p>,
    ) -> Step<bool> {
        let limit = spec.max.map_or(self.text.len(), |m| {
            pos.saturating_add(m).min(self.text.len())
        });
        let mut end = pos;
        while end < limit {
            if let Some(&ch) = self.text.get(end)
                && spec.atom.matches(ch, self.chars, self.ignore_case)
            {
                end += 1;
            } else {
                break;
            }
        }
        if end - pos < spec.min {
            return Ok(false);
        }
        let floor = pos + spec.min;
        match spec.mode {
            RepeatMode::Possessive => self.run_cont(next, end),
            RepeatMode::Greedy => {
                let mut cur = end;
                loop {
                    self.tick()?;
                    if self.run_cont(next, cur)? {
                        return Ok(true);
                    }
                    if cur == floor {
                        return Ok(false);
                    }
                    cur -= 1;
                }
            }
            RepeatMode::Lazy => {
                for cur in floor..=end {
                    self.tick()?;
                    if self.run_cont(next, cur)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }

    fn eval_repeat<'p>(
        &mut self,
        spec: &'p RepeatSpec,
        mode: LoopMode,
        count: usize,
        pos: usize,
        next: &Cont<'p>,
    ) -> Step<bool> {
        self.enter()?;
        let res = self.eval_repeat_inner(spec, mode, count, pos, next);
        self.depth = self.depth.saturating_sub(1);
        res
    }

    fn eval_repeat_inner<'p>(
        &mut self,
        spec: &'p RepeatSpec,
        mode: LoopMode,
        count: usize,
        pos: usize,
        next: &Cont<'p>,
    ) -> Step<bool> {
        if count < spec.min {
            let after = Cont::RepeatAfter {
                spec,
                mode,
                count,
                prev_pos: pos,
                next,
            };
            return self.eval(&spec.body, pos, &after);
        }
        let can_more = spec.max.is_none_or(|m| count < m);
        match mode {
            LoopMode::Greedy => {
                if can_more {
                    let after = Cont::RepeatAfter {
                        spec,
                        mode,
                        count,
                        prev_pos: pos,
                        next,
                    };
                    if self.eval(&spec.body, pos, &after)? {
                        return Ok(true);
                    }
                }
                self.run_cont(next, pos)
            }
            LoopMode::Lazy => {
                if self.run_cont(next, pos)? {
                    return Ok(true);
                }
                if can_more {
                    let after = Cont::RepeatAfter {
                        spec,
                        mode,
                        count,
                        prev_pos: pos,
                        next,
                    };
                    return self.eval(&spec.body, pos, &after);
                }
                Ok(false)
            }
        }
    }

    fn eval_possessive<'p>(
        &mut self,
        spec: &'p RepeatSpec,
        pos: usize,
        next: &Cont<'p>,
    ) -> Step<bool> {
        let saved_groups = (!self.groups.is_empty()).then(|| self.groups.clone());
        let saved_end = self.end_pos;
        let saved_full = self.require_full;
        self.require_full = false;
        let matched = self.eval_repeat(spec, LoopMode::Greedy, 0, pos, &Cont::Done)?;
        let after = self.end_pos;
        self.require_full = saved_full;
        self.end_pos = saved_end;
        if !matched {
            if let Some(saved) = saved_groups {
                self.groups = saved;
            }
            return Ok(false);
        }
        let ok = self.run_cont(next, after)?;
        if !ok && let Some(saved) = saved_groups {
            self.groups = saved;
        }
        Ok(ok)
    }

    fn eval_look<'p>(&mut self, spec: &'p LookSpec, pos: usize, next: &Cont<'p>) -> Step<bool> {
        let saved_groups =
            (spec.has_captures && !self.groups.is_empty()).then(|| self.groups.clone());
        let saved_end = self.end_pos;
        let saved_full = self.require_full;
        self.require_full = false;
        let matched = match spec.dir {
            LookDir::Ahead => {
                if spec
                    .first
                    .allows(self.text.get(pos).copied(), self.chars, self.ignore_case)
                {
                    self.eval(&spec.body, pos, &Cont::Done)?
                } else {
                    false
                }
            }
            LookDir::Behind => self.eval_lookbehind(spec, pos)?,
        };
        self.require_full = saved_full;
        self.end_pos = saved_end;
        if matched != spec.positive {
            if let Some(saved) = saved_groups {
                self.groups = saved;
            }
            return Ok(false);
        }
        if !spec.positive
            && let Some(saved) = saved_groups
        {
            self.groups = saved;
            return self.run_cont(next, pos);
        }
        let ok = self.run_cont(next, pos)?;
        if !ok && let Some(saved) = saved_groups {
            self.groups = saved;
        }
        Ok(ok)
    }

    fn eval_lookbehind(&mut self, spec: &LookSpec, pos: usize) -> Step<bool> {
        let Some(hi) = pos.checked_sub(spec.min_len) else {
            return Ok(false);
        };
        let lo = spec.max_len.map_or(0, |m| pos.saturating_sub(m));
        let end_cont = Cont::EndAt(pos);
        if spec.positive && spec.has_captures {
            for start in lo..=hi {
                if self.try_lookbehind_start(spec, start, &end_cont)? {
                    return Ok(true);
                }
            }
        } else {
            for start in (lo..=hi).rev() {
                if self.try_lookbehind_start(spec, start, &end_cont)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn try_lookbehind_start<'p>(
        &mut self,
        spec: &'p LookSpec,
        start: usize,
        end_cont: &Cont<'p>,
    ) -> Step<bool> {
        self.tick()?;
        if !spec
            .first
            .allows(self.text.get(start).copied(), self.chars, self.ignore_case)
        {
            return Ok(false);
        }
        self.eval(&spec.body, start, end_cont)
    }
}

#[cfg(test)]
mod tests {
    use crate::chars::{Chars, text_of};
    use crate::pattern::{Found, Pattern};
    use crate::stop::Stop;

    fn find(pat: &str, icase: bool, input: &str) -> Option<Found> {
        let compiled = Pattern::new(pat, icase)?;
        compiled
            .find(&Chars::ascii(), &text_of(input), 0)
            .ok()
            .flatten()
    }

    #[test]
    fn possessive_and_lazy_quantifiers() {
        assert!(find(r"\d++\d", false, "1234").is_none());
        assert_eq!(
            find(r"\d+\d", false, "1234").map(|f| (f.start, f.end)),
            Some((0, 4))
        );
        assert!(find(r"(a|ab)++c", false, "abc").is_none());
        assert_eq!(
            find(r"(a|ab)+c", false, "abc").map(|f| (f.start, f.end)),
            Some((0, 3))
        );
        assert_eq!(
            find(r"^\s+(\S.*?)\s+$", false, "  hi there  ").and_then(|f| f.group(1)),
            Some((2, 10))
        );
        assert_eq!(
            find(r"(?:ab)+?c", false, "ababc").map(|f| (f.start, f.end)),
            Some((0, 5))
        );
    }

    #[test]
    fn variable_length_lookbehind() {
        let pat = r"(?<!\d\s|hundred\s|hundred and\s)thirteen(?=\s+days\b)";
        assert!(find(pat, true, "thirteen days").is_some());
        assert!(find(pat, true, "1 thirteen days").is_none());
        assert!(find(pat, true, "hundred thirteen days").is_none());
        assert!(find(pat, true, "hundred and thirteen days").is_none());

        let pos_lb = r"(?<=[^\d]\s+|^)word";
        assert_eq!(
            find(pos_lb, false, "word").map(|f| (f.start, f.end)),
            Some((0, 4))
        );
        assert_eq!(
            find(pos_lb, false, "a   word").map(|f| (f.start, f.end)),
            Some((4, 8))
        );
        assert!(find(pos_lb, false, "5 word").is_none());

        let cap_lb = r"(?<=(a+))b";
        assert_eq!(
            find(cap_lb, false, "aaab").and_then(|f| f.group(1)),
            Some((0, 3))
        );
    }

    #[test]
    fn shared_group_names_and_backtracking_into_groups() {
        let shared = r"^(?:in (?P<n>\d++) days|(?P<n>\d++) days ago)$";
        assert_eq!(
            find(shared, true, "in 12 days").and_then(|f| f.group(1)),
            Some((3, 5))
        );
        assert_eq!(
            find(shared, true, "7 days ago").and_then(|f| f.group(1)),
            Some((0, 1))
        );
        let repeat_name = r"(?P<n>a)(?P<n>b)";
        assert_eq!(
            find(repeat_name, false, "ab").and_then(|f| f.group(1)),
            Some((1, 2))
        );

        let bt = r"(a|ab)(bc|c)d";
        let m = find(bt, false, "abcd");
        assert_eq!(m.as_ref().and_then(|f| f.group(1)), Some((0, 1)));
        assert_eq!(m.as_ref().and_then(|f| f.group(2)), Some((1, 3)));

        let bt_restore = r"(?:(a)x|(a)y)";
        assert_eq!(find(bt_restore, false, "ay").and_then(|f| f.group(1)), None);
        assert_eq!(
            find(bt_restore, false, "ay").and_then(|f| f.group(2)),
            Some((0, 1))
        );
    }

    #[test]
    fn dollar_anchor_and_full_match() {
        assert_eq!(
            find(r"abc$", false, "abc").map(|f| (f.start, f.end)),
            Some((0, 3))
        );
        assert_eq!(
            find(r"abc$", false, "abc\n").map(|f| (f.start, f.end)),
            Some((0, 3))
        );
        assert!(find(r"abc$", false, "abc\n\n").is_none());
        assert!(find(r"abc\Z", false, "abc\n").is_none());

        let compiled = Pattern::new(r"abc$", false);
        assert!(compiled.as_ref().is_some_and(|p| {
            matches!(p.full_match(&Chars::ascii(), &text_of("abc")), Ok(Some(_)))
                && matches!(p.full_match(&Chars::ascii(), &text_of("abc\n")), Ok(None))
                && matches!(
                    p.match_at(&Chars::ascii(), &text_of("xabc"), 1),
                    Ok(Some(_))
                )
                && matches!(p.match_at(&Chars::ascii(), &text_of("xabc"), 0), Ok(None))
        }));

        assert_eq!(
            find(r"[A-Z]+", true, "abC").map(|f| (f.start, f.end)),
            Some((0, 3))
        );
        assert_eq!(
            find(r"[a-z]+", true, "ABc").map(|f| (f.start, f.end)),
            Some((0, 3))
        );
        assert!(find(r"[^A-Z]", true, "a").is_none());
    }

    #[test]
    fn empty_iteration_and_step_limit() {
        assert_eq!(
            find(r"(a?)*", false, "a").and_then(|f| f.group(1)),
            Some((0, 1))
        );
        assert_eq!(find(r"(a?)*", false, "").and_then(|f| f.group(1)), None);
        assert_eq!(
            find(r"(a?)+", false, "").and_then(|f| f.group(1)),
            Some((0, 0))
        );
        assert_eq!(
            find(r"(?:|a)*b", false, "ab").map(|f| (f.start, f.end)),
            Some((0, 2))
        );

        let evil = Pattern::new(r"(a+)+b", false);
        let input = text_of("baaaaaaaaaaaaaaaaaaaaaaaaaac");
        assert!(
            evil.is_some_and(|p| matches!(p.find(&Chars::ascii(), &input, 0), Err(Stop::Decline)))
        );
    }
}
