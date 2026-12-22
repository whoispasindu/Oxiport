//! Splits a number along a language's number words and joins the parts again.

use crate::rules::{Live, Part, Rule};

const MAX_TALLY: u128 = 1_000;

/// The number words of one language and the rule that joins them.
#[derive(Debug)]
pub struct Engine {
    words: Vec<Part>,
    one: String,
    descending: bool,
    limit: Option<u128>,
    rule: Rule,
}

impl Engine {
    /// Builds an engine from number words in the order the original searches them.
    ///
    /// Numbers of `limit` and above are refused. Returns `None` if there is no word for 1.
    pub fn new(words: Vec<Part>, limit: Option<u128>, rule: Rule) -> Option<Self> {
        let one = words.iter().find(|word| word.value == 1)?.text.clone();
        Some(Self {
            one,
            descending: words.is_sorted_by(|a, b| a.value > b.value),
            words,
            limit,
            rule,
        })
    }

    /// Whether the rule copies Python helper methods besides `merge`.
    pub fn uses_helpers(&self) -> bool {
        matches!(self.rule, Rule::Icelandic { .. } | Rule::Romanian(_))
    }

    /// The converter attribute whose words the rule copied.
    pub fn copied_table(&self) -> Option<&'static str> {
        match self.rule {
            Rule::Indic { .. } => Some("modifiers"),
            Rule::Portuguese { .. } => Some("hundreds"),
            Rule::Tajik { .. } => Some("low_numwords"),
            _ => None,
        }
    }

    /// Writes `number` in words, or returns `None` if the original code has to do it.
    pub fn cardinal(&self, number: u128, live: &Live) -> Option<String> {
        if self.limit.is_some_and(|limit| number >= limit) {
            return None;
        }
        Some(self.part(number, live)?.text)
    }

    /// Writes the digits after the decimal point of `number`, and the whole part before it.
    ///
    /// Also returns the number of decimal places.
    pub fn decimal(
        &self,
        number: f64,
        minus: &str,
        point: &str,
        live: &Live,
    ) -> Option<(String, usize)> {
        let (digits, places) = decimals(number)?;
        let whole = number.trunc();
        let mut text = if whole < 0.0 {
            minus.to_owned()
        } else {
            String::new()
        };
        text.push_str(&self.cardinal(whole.abs() as u128, live)?);
        text.push(' ');
        text.push_str(point);
        for digit in digits.bytes().take(places) {
            text.push(' ');
            text.push_str(&self.cardinal(u128::from(digit - b'0'), live)?);
        }
        Some((text, places))
    }

    fn largest_word(&self, number: u128) -> Option<&Part> {
        if self.descending {
            let index = self.words.partition_point(|word| word.value > number);
            self.words.get(index)
        } else {
            self.words.iter().find(|word| word.value <= number)
        }
    }

    fn part(&self, number: u128, live: &Live) -> Option<Part> {
        let word = self.largest_word(number)?;
        let (count, rest) = if number == 0 {
            (1, 0)
        } else {
            (
                number.checked_div(word.value)?,
                number.checked_rem(word.value)?,
            )
        };
        let count = if count == 1 {
            Part::new(self.one.as_str(), 1)
        } else if count == number {
            let times = usize::try_from(count.min(MAX_TALLY + 1)).ok()?;
            return (count <= MAX_TALLY).then(|| Part::new(word.text.repeat(times), count));
        } else {
            self.part(count, live)?
        };
        let whole = self.rule.merge(count, word.clone(), live)?;
        if rest == 0 {
            return Some(whole);
        }
        self.rule.merge(whole, self.part(rest, live)?, live)
    }
}

/// The digits after the decimal point, the way the original finds them.
fn decimals(number: f64) -> Option<(String, usize)> {
    if !number.is_finite() || number.fract() == 0.0 {
        return None;
    }
    let shortest = format!("{number:e}");
    let (mantissa, exponent) = shortest.split_once('e')?;
    let fraction = mantissa
        .split_once('.')
        .map_or(0, |(_, digits)| digits.len());
    let places = usize::try_from(i64::try_from(fraction).ok()? - exponent.parse::<i64>().ok()?);
    let places = places.ok()?;
    let scale: f64 = format!("1e{places}").parse().ok()?;
    if !scale.is_finite() {
        return None;
    }
    let scaled = (number - number.trunc()).abs() * scale;
    let rounded = scaled.round_ties_even();
    let digits = if (rounded - scaled).abs() < 0.01 {
        rounded
    } else {
        scaled.floor()
    };
    Some((format!("{digits:0>places$.0}"), places))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Inflection;

    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];

    fn english() -> Engine {
        let mut words = vec![
            Part::new("million", 1_000_000),
            Part::new("thousand", 1000),
            Part::new("hundred", 100),
            Part::new("forty", 40),
            Part::new("thirty", 30),
            Part::new("twenty", 20),
        ];
        let mut ones: Vec<_> = ONES.iter().zip(0..).collect();
        ones.reverse();
        words.extend(
            ones.into_iter()
                .map(|(word, value)| Part::new(*word, value)),
        );
        Engine::new(words, Some(1_000_000_000), Rule::English).unwrap()
    }

    fn live() -> Live<'static> {
        Live {
            ordinal: false,
            gender_stem: "",
            inflection: &|_, _| Some(Inflection::NotInflected),
        }
    }

    fn say(number: u128) -> Option<String> {
        english().cardinal(number, &live())
    }

    #[test]
    fn writes_whole_numbers() {
        assert_eq!(say(0).unwrap(), "zero");
        assert_eq!(say(21).unwrap(), "twenty-one");
        assert_eq!(say(100).unwrap(), "one hundred");
        assert_eq!(
            say(42_001_234).unwrap(),
            "forty-two million, one thousand, two hundred and thirty-four"
        );
    }

    #[test]
    fn refuses_numbers_at_the_limit() {
        assert!(say(999_999_999).is_some());
        assert!(say(1_000_000_000).is_none());
    }

    #[test]
    fn finds_decimals_like_python() {
        assert_eq!(decimals(3.25), Some(("25".into(), 2)));
        assert_eq!(decimals(-0.05), Some(("05".into(), 2)));
        assert_eq!(decimals(1.5e-7), Some(("00000015".into(), 8)));
        assert_eq!(decimals(2.0), None);
        assert_eq!(decimals(f64::NAN), None);
        assert_eq!(decimals(f64::INFINITY), None);
    }

    #[test]
    fn writes_decimals() {
        let (text, places) = english()
            .decimal(-12.05, "minus ", "point", &live())
            .unwrap();
        assert_eq!(text, "minus twelve point zero five");
        assert_eq!(places, 2);
        let (text, _) = english().decimal(-0.5, "minus ", "point", &live()).unwrap();
        assert_eq!(text, "zero point five");
    }

    #[test]
    fn repeats_words_without_a_larger_one() {
        let roman = Engine::new(vec![Part::new("I", 1)], None, Rule::English).unwrap();
        assert_eq!(roman.cardinal(3, &live()).unwrap(), "III");
        assert!(roman.cardinal(1_000_000, &live()).is_none());
    }

    #[test]
    fn needs_a_word_for_one() {
        assert!(Engine::new(vec![Part::new("two", 2)], None, Rule::English).is_none());
    }
}
