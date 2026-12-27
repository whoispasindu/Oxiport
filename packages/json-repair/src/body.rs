//! The inside of a string that is not simple.

use crate::chars::{is_alnum, is_space};
use crate::comma::Comma;
use crate::cursor::{Parser, Place};
use crate::draft::Draft;

const KEY_END: &str = "While parsing a string missing the left delimiter in object key context, we found a :, stopping here";
const ITEM_END: &str = "While parsing a string missing the left delimiter in array context, we found a ] or ,, stopping here";
const CONTAINER: &str = "While parsing a string in object value context, we found a balanced inline container that belongs to the string, keeping it";
const MEMBER_COMMA: &str = "While parsing a string missing the right delimiter in object value context, we found a comma that starts the next object member. Stopping here";
const TEXT_COMMA: &str = "While parsing a string in object value context, we found a comma that belongs to the string, keeping it";
const OPEN_KEY: &str = "While parsing a string missing the right delimiter in object key context, we found a :, stopping here";
const CLASS_QUOTE: &str =
    "While parsing a string, we found a bare quote inside a regex character class, keeping it";

/// What to do after a character was looked at.
pub enum Step {
    /// Go on with this character.
    Go(Option<char>),
    /// The string ends at this character.
    End(Option<char>),
    /// Look further.
    Pass,
}

/// The first character after the one at this offset that is not a space.
pub fn next_after(parser: &Parser, offset: isize) -> Option<char> {
    parser.at(parser.scroll(offset + 1))
}

fn is_plain(letter: char) -> bool {
    !matches!(
        letter,
        '"' | '\'' | '\\' | '„' | '“' | '”' | '{' | '}' | '[' | ']' | '(' | ')' | ',' | ':' | '`'
    )
}

impl Parser {
    /// Reads up to the end of a string, and returns the character there.
    pub fn read_body(&mut self, draft: &mut Draft) -> Option<char> {
        let mut next = self.here();
        while let Some(letter) = next {
            if letter == draft.closing && draft.spans == 0 {
                break;
            }
            match self.before(draft, letter) {
                Step::Go(letter) => {
                    next = letter;
                    continue;
                }
                Step::End(letter) => return letter,
                Step::Pass => {}
            }
            next = self.take(draft, letter);
            let Some(letter) = next else {
                if self.options.stable && draft.ends_with('\\') {
                    draft.pop();
                }
                break;
            };
            match self.after(draft, letter) {
                Step::Go(letter) => next = letter,
                Step::End(letter) => return letter,
                Step::Pass => {}
            }
        }
        next
    }

    /// Adds one character to the string and goes to the next.
    pub fn keep(&mut self, draft: &mut Draft, letter: char) -> Step {
        draft.push(u32::from(letter));
        self.index += 1;
        Step::Go(self.here())
    }

    fn take(&mut self, draft: &mut Draft, letter: char) -> Option<char> {
        draft.push(u32::from(letter));
        self.index += 1;
        if letter != '\\' && !(draft.is_bare && self.is_in(Place::Key)) {
            let rest = self.slice(self.index, self.end());
            let length = rest.iter().take_while(|letter| is_plain(**letter)).count();
            draft.extend_plain(rest.get(..length).unwrap_or_default());
            self.index += length.cast_signed();
        }
        self.here()
    }

    fn before(&mut self, draft: &mut Draft, letter: char) -> Step {
        if draft.is_bare {
            if self.is_in(Place::Key) && (letter == ':' || is_space(letter)) {
                self.log(KEY_END);
                return Step::End(Some(letter));
            }
            if self.is_in(Place::Array) && matches!(letter, ']' | ',') {
                self.log(ITEM_END);
                return Step::End(Some(letter));
            }
        }
        if letter == '„' && !draft.ends_with('\\') {
            draft.spans += 1;
            return self.keep(draft, letter);
        }
        if draft.spans > 0 && letter == '”' {
            draft.spans -= 1;
            return self.keep(draft, letter);
        }
        if let Some(step) = self.keep_container(draft, letter) {
            return step;
        }
        if letter == ','
            && !self.options.stable
            && self.is_in(Place::Member)
            && !draft.expects_container
            && draft.containers.is_empty()
        {
            return self.at_comma(draft);
        }
        if belongs_to_container(draft, letter) {
            return self.keep(draft, letter);
        }
        match letter {
            '}' if self.is_in(Place::Member) => self.at_brace(draft),
            ']' if self.ends_at_bracket(draft) => Step::End(Some(letter)),
            _ => Step::Pass,
        }
    }

    fn keep_container(&mut self, draft: &mut Draft, letter: char) -> Option<Step> {
        if !matches!(letter, '{' | '[' | '(') || draft.ends_with('\\') {
            return None;
        }
        let is_object = || {
            self.is_in(Place::Member)
                && letter == '{'
                && self.at(-1) != Some('\\')
                && self.is_bare_key(self.scroll(1))
        };
        if !draft.expects_container && !is_object() {
            return None;
        }
        let length = self.skip_container(0)?;
        self.log(CONTAINER);
        draft.expects_container = false;
        draft.containers.clear();
        for letter in self.slice(self.index, self.index + length) {
            draft.push(u32::from(*letter));
        }
        self.index += length;
        Some(Step::Go(self.here()))
    }

    fn at_comma(&mut self, draft: &mut Draft) -> Step {
        let comma = if draft.is_endless {
            Comma::Text
        } else {
            self.classify_comma(draft)
        };
        if comma == Comma::Member {
            self.log(MEMBER_COMMA);
            return Step::End(Some(','));
        }
        draft.is_endless |= comma == Comma::Endless;
        draft.expects_container = comma == Comma::Container;
        self.log(TEXT_COMMA);
        self.keep(draft, ',')
    }

    fn ends_at_bracket(&self, draft: &mut Draft) -> bool {
        if self.options.stable || !self.is_inside(Place::Array) || draft.ends_with(draft.closing) {
            return false;
        }
        let quote = draft.look(self, &[draft.closing], 0);
        self.at(quote).is_none()
    }

    fn after(&mut self, draft: &mut Draft, letter: char) -> Step {
        if draft.ends_with('\\')
            && let Some(next) = self.unescape(draft, letter)
        {
            return Step::Go(next);
        }
        if letter == ':' && !draft.is_bare && self.is_in(Place::Key) && self.key_ends(draft) {
            return Step::End(Some(letter));
        }
        if draft.spans > 0 && letter == '"' {
            draft.spans -= 1;
            return self.keep(draft, letter);
        }
        if letter != draft.closing {
            return Step::Pass;
        }
        if self.is_in(Place::Member)
            && draft.is_in_class()
            && self.at(draft.look(self, &[']'], 1)) == Some(']')
        {
            self.log(CLASS_QUOTE);
            return self.keep(draft, letter);
        }
        if draft.is_empty() || draft.ends_with('\\') {
            return Step::Pass;
        }
        self.at_quote(draft, letter)
    }

    fn key_ends(&mut self, draft: &Draft) -> bool {
        let opening = self.find(&[draft.opening], 1);
        if self.at(opening).is_none() {
            self.log(OPEN_KEY);
            return true;
        }
        let closing = self.find(&[draft.closing], opening + 1);
        if self.at(closing).is_none() {
            return false;
        }
        let Some(next @ (',' | '}')) = next_after(self, closing) else {
            return false;
        };
        self.log_with(|| {
            format!(
                "While parsing a string missing the right delimiter in object key context, we found a {next} stopping here"
            )
        });
        true
    }

    /// Whether a key without quotes and a colon stand at this offset.
    pub fn is_bare_key(&self, mut offset: isize) -> bool {
        if !self
            .at(offset)
            .is_some_and(|letter| is_alnum(letter) || letter == '_')
        {
            return false;
        }
        while self
            .at(offset)
            .is_some_and(|letter| is_alnum(letter) || matches!(letter, '_' | '-'))
        {
            offset += 1;
        }
        self.at(self.scroll(offset)) == Some(':')
    }

    /// Whether there are only spaces between here and this offset.
    pub fn has_only_spaces_until(&self, offset: isize) -> bool {
        self.slice(self.index + 1, self.index + offset)
            .iter()
            .all(|letter| is_space(*letter))
    }
}

fn belongs_to_container(draft: &mut Draft, letter: char) -> bool {
    if matches!(letter, '{' | '[') {
        if draft.expects_container {
            draft.expects_container = false;
            draft.containers.push(letter);
            return false;
        }
        if !draft.containers.is_empty() {
            draft.containers.push(letter);
        }
    }
    let is_partner = matches!(
        (draft.containers.last(), letter),
        (Some('{'), '}') | (Some('['), ']')
    );
    if is_partner {
        draft.containers.pop();
    }
    is_partner
}
