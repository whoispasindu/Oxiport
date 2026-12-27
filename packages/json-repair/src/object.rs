//! Objects.

use crate::chars::{is_quote, is_space};
use crate::cursor::{Parser, Place};
use crate::rows::Rows;
use crate::stop::{Outcome, Stop};
use crate::text::Text;
use crate::value::{Dict, Value};

const DUPLICATE: &str = "While parsing an object we found a duplicate key, closing the object here and rolling back the index";
const OVERWRITE: &str = "While parsing an object we found a duplicate key with a normal comma separator, keeping duplicate-key overwrite behavior";
const BRACKET: &str = "While parsing an object we found a closing array bracket, closing the object here and rolling back the index";
const EXTRA_BRACE: &str = "Found an extra closing brace that shouldn't be there, skipping it";
const MORE_PAIRS: &str = "Found a comma and string delimiter after object closing brace, checking for additional key-value pairs";

impl Parser {
    fn refuse<T>(&mut self, message: &'static str) -> Outcome<T> {
        Err(Stop::Refused(message))
    }

    /// Reads an object after its opening brace.
    pub fn read_object(&mut self) -> Outcome<Value> {
        let start = self.index;
        let is_member = self.is_in(Place::Member);
        let mut object = Dict::default();
        let mut rows = Rows::default();
        loop {
            self.skip_blanks();
            match self.here() {
                None | Some('}') => break,
                Some(',') => {
                    self.index += 1;
                    continue;
                }
                Some(':') => {
                    self.log("While parsing an object we found a : before a key, ignoring");
                    self.index += 1;
                }
                Some(_) => {}
            }
            let (key, place) = self.read_key(&mut object, &mut rows)?;
            if self.is_inside(Place::Array)
                && object.get(&key).is_some()
                && self.splits_at_duplicate(place, is_member)?
            {
                break;
            }
            if !self.read_colon()? {
                continue;
            }
            let value = self.within(Place::Member, Self::read_member)?;
            if self.options.strict && value.is_nothing() && !is_quote(self.at(-1)) {
                return self.refuse("Parsed value is empty in strict mode while parsing object.");
            }
            object.set(key, value);
            rows = Rows::default();
            if matches!(self.here(), Some(',' | '\'' | '"')) {
                self.index += 1;
            }
            if self.here() == Some(']') && self.is_inside(Place::Array) {
                self.log(BRACKET);
                self.index -= 1;
                break;
            }
        }
        self.index += 1;
        if object.is_empty()
            && let Some(value) = self.repair_empty(start)?
        {
            return Ok(value);
        }
        let object = self.finish_object(object)?;
        Ok(Value::Dict(Box::new(object)))
    }

    fn read_key(&mut self, object: &mut Dict, rows: &mut Rows) -> Outcome<(Text, isize)> {
        self.within(Place::Key, |parser| {
            let mut place = parser.index;
            while let Some(letter) = parser.here() {
                place = parser.index;
                if letter == '[' && parser.merge_array(object, rows)? {
                    continue;
                }
                let Value::Text(key) = parser.read_string()? else {
                    return Err(Stop::LeaveToPython);
                };
                if !key.is_empty() {
                    return Ok((key, place));
                }
                parser.skip_blanks();
                if matches!(parser.here(), Some(':' | '}')) {
                    if parser.options.strict {
                        return parser
                            .refuse("Empty key found in strict mode while parsing object.");
                    }
                    break;
                }
            }
            Ok((Text::default(), place))
        })
    }

    fn splits_at_duplicate(&mut self, key: isize, is_member: bool) -> Outcome<bool> {
        if self.options.strict {
            return self.refuse("Duplicate key found in strict mode while parsing object.");
        }
        if is_member {
            return Ok(false);
        }
        let mut before = key - 1;
        while self.get(before).is_some_and(is_space) {
            before -= 1;
        }
        let is_normal = is_quote(self.get(key))
            && self.get(before) == Some(',')
            && self.at(self.scroll(0)) == Some(':');
        if is_normal {
            self.log(OVERWRITE);
            return Ok(false);
        }
        self.log(DUPLICATE);
        self.index = key - 1;
        self.replace(key, key, vec!['{']);
        Ok(true)
    }

    fn read_colon(&mut self) -> Outcome<bool> {
        self.skip_blanks();
        match self.here() {
            None | Some('}') => return Ok(false),
            Some(':') => {}
            Some(_) if self.options.strict => {
                return self.refuse("Missing ':' after key in strict mode while parsing object.");
            }
            Some(letter) => {
                self.log("While parsing an object we missed a : after a key");
                if letter == ',' && !self.options.stable && self.has_member_after(0) {
                    return Ok(true);
                }
            }
        }
        self.index += 1;
        Ok(true)
    }

    fn read_member(&mut self) -> Outcome<Value> {
        self.skip_blanks();
        if let Some(letter @ (',' | '}')) = self.here() {
            self.log_with(|| {
                format!("While parsing an object value we found a stray {letter}, ignoring it")
            });
            return Ok(Value::nothing());
        }
        self.nest(2, Self::read_value)
    }

    fn finish_object(&mut self, mut object: Dict) -> Outcome<Dict> {
        if !self.context.is_empty() {
            if self.here() == Some('}') && self.is_in(Place::Array) {
                self.log(EXTRA_BRACE);
                self.index += 1;
            }
            return Ok(object);
        }
        self.skip_spaces();
        if self.here() == Some(',') {
            self.index += 1;
            self.skip_spaces();
            if is_quote(self.here()) && !self.options.strict {
                self.log(MORE_PAIRS);
                if let Value::Dict(more) = self.nest(3, Self::read_object)? {
                    object.update(*more);
                }
            }
        }
        Ok(object)
    }
}
