//! Part-of-day token replacement (`_parts_of_day._replace_part_of_day`).

use std::sync::OnceLock;

use crate::chars::{Chars, Text};
use crate::pattern::Pattern;
use crate::stop::{Step, Stop};

static PATTERNS: OnceLock<Option<Patterns>> = OnceLock::new();

struct Patterns {
    part: Pattern,
    time: Pattern,
    trailing: Pattern,
}

/// Part of the day referenced by a date string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    EarlyMorning,
    Morning,
    Afternoon,
    Evening,
    Night,
}

impl Part {
    /// Returns the Python enum value name for this part of day.
    pub fn name(self) -> &'static str {
        match self {
            Part::EarlyMorning => "early_morning",
            Part::Morning => "morning",
            Part::Afternoon => "afternoon",
            Part::Evening => "evening",
            Part::Night => "night",
        }
    }
}

/// Output of [`replace_part`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Replaced {
    pub text: Text,
    pub part: Option<Part>,
    pub sets_time: bool,
}

/// Replaces a part-of-day token in `text` with a time; `time_of` supplies `"%H:%M:%S"`.
pub fn replace_part(
    chars: &Chars,
    text: Text,
    time_of: impl FnOnce(Part) -> Step<String>,
) -> Step<Replaced> {
    if !text.contains(&'n') {
        return Ok(unchanged(text));
    }
    let pats = patterns()?;
    let Some(found) = pats.part.find(chars, &text, 0)? else {
        return Ok(unchanged(text));
    };
    let Some(part) = text.get(found.start..found.end).and_then(part_of) else {
        return Ok(unchanged(text));
    };
    let before = text.get(..found.start).unwrap_or(&[]).to_vec();
    let after = text.get(found.end..).unwrap_or(&[]).to_vec();
    if let Some(number) = pats.trailing.find(chars, &before, 0)?
        && number.group(1).is_none()
    {
        return replace_trailing_hour(chars, text, &before, &after, part, &number);
    }
    let mut rest = Vec::with_capacity(before.len() + 1 + after.len());
    rest.extend_from_slice(&before);
    rest.push(' ');
    rest.extend_from_slice(&after);
    if rest.iter().all(|&c| chars.is_space(c)) {
        return Ok(unchanged(text));
    }
    if pats.time.find(chars, &rest, 0)?.is_some() {
        return Ok(Replaced {
            text: rest,
            part: Some(part),
            sets_time: false,
        });
    }
    let setting_time = time_of(part)?;
    rest.push(' ');
    rest.extend(setting_time.chars());
    Ok(Replaced {
        text: rest,
        part: Some(part),
        sets_time: true,
    })
}

fn patterns() -> Step<&'static Patterns> {
    PATTERNS
        .get_or_init(|| {
            Some(Patterns {
                part: Pattern::new(
                    r"(?<!\S)(early_morning|morning|afternoon|evening|night)(?!\S)",
                    false,
                )?,
                time: Pattern::new(r"\d\s*(?::|(?:am|pm)(?!\S))", false)?,
                trailing: Pattern::new(
                    r"(?<![\d:/.-])(?P<month>(?<!\d\s*)(?:january|february|march|april|may|june|july|august|september|october|november|december)\s+)?(?P<hour>\d{1,2})(?P<minutes>:\d{2})?\s*$",
                    false,
                )?,
            })
        })
        .as_ref()
        .ok_or(Stop::Decline)
}

fn unchanged(text: Text) -> Replaced {
    Replaced {
        text,
        part: None,
        sets_time: false,
    }
}

fn part_of(slice: &[char]) -> Option<Part> {
    match slice.len() {
        5 if slice == ['n', 'i', 'g', 'h', 't'] => Some(Part::Night),
        7 if slice == ['m', 'o', 'r', 'n', 'i', 'n', 'g'] => Some(Part::Morning),
        7 if slice == ['e', 'v', 'e', 'n', 'i', 'n', 'g'] => Some(Part::Evening),
        9 if slice == ['a', 'f', 't', 'e', 'r', 'n', 'o', 'o', 'n'] => Some(Part::Afternoon),
        13 if slice
            == [
                'e', 'a', 'r', 'l', 'y', '_', 'm', 'o', 'r', 'n', 'i', 'n', 'g',
            ] =>
        {
            Some(Part::EarlyMorning)
        }
        _ => None,
    }
}

fn meridiem(part: Part, hour: u32) -> &'static str {
    if matches!(part, Part::EarlyMorning | Part::Morning) {
        return "am";
    }
    if part == Part::Night && !(6..=11).contains(&hour) {
        return "am";
    }
    "pm"
}

fn parse_hour(chars: &Chars, slice: &[char]) -> Option<u32> {
    let digits = chars.ascii_digits(slice);
    let mut value = 0u32;
    for c in digits {
        value = value.checked_mul(10)?.checked_add(c.to_digit(10)?)?;
    }
    Some(value)
}

fn replace_trailing_hour(
    chars: &Chars,
    text: Text,
    before: &[char],
    after: &[char],
    part: Part,
    number: &crate::pattern::Found,
) -> Step<Replaced> {
    let Some((hs, he)) = number.group(2) else {
        return Ok(unchanged(text));
    };
    let Some(hour_slice) = before.get(hs..he) else {
        return Ok(unchanged(text));
    };
    let Some(hour) = parse_hour(chars, hour_slice) else {
        return Ok(unchanged(text));
    };
    if hour > 12 {
        return Ok(unchanged(text));
    }
    let minutes = number
        .group(3)
        .and_then(|(ms, me)| before.get(ms..me))
        .unwrap_or(&[':', '0', '0']);
    let prefix = before.get(..number.start).unwrap_or(&[]);
    let hour_text = hour.to_string();
    let mer = meridiem(part, hour);
    let mut out = Vec::with_capacity(
        prefix.len() + hour_text.len() + minutes.len() + 2 + mer.len() + after.len(),
    );
    out.extend_from_slice(prefix);
    out.extend(hour_text.chars());
    out.extend_from_slice(minutes);
    out.push(' ');
    out.extend(mer.chars());
    out.push(' ');
    out.extend_from_slice(after);
    Ok(Replaced {
        text: out,
        part: Some(part),
        sets_time: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chars::{string_of, text_of};

    fn run(s: &str) -> Option<(String, Option<&'static str>, bool)> {
        let chars = Chars::ascii();
        let res = replace_part(&chars, text_of(s), |p| {
            Ok(match p {
                Part::EarlyMorning => "03:00:00",
                Part::Morning => "09:00:00",
                Part::Afternoon => "15:00:00",
                Part::Evening => "18:00:00",
                Part::Night => "20:00:00",
            }
            .to_owned())
        })
        .ok()?;
        Some((
            string_of(&res.text),
            res.part.map(Part::name),
            res.sets_time,
        ))
    }

    #[test]
    fn part_names_and_defaults() {
        assert_eq!(
            run("tomorrow morning"),
            Some(("tomorrow   09:00:00".to_owned(), Some("morning"), true))
        );
        assert_eq!(
            run("early_morning today"),
            Some(("  today 03:00:00".to_owned(), Some("early_morning"), true))
        );
        assert_eq!(run("morning"), Some(("morning".to_owned(), None, false)));
        assert_eq!(
            run("   afternoon   "),
            Some(("   afternoon   ".to_owned(), None, false))
        );
        assert_eq!(
            run("tomorrow 9:30am morning"),
            Some(("tomorrow 9:30am  ".to_owned(), Some("morning"), false))
        );
        assert_eq!(
            run("tomorrow 9:30 morning"),
            Some(("tomorrow 9:30 am ".to_owned(), Some("morning"), false))
        );
        assert_eq!(
            run("tomorrow 9amx morning"),
            Some(("tomorrow 9amx   09:00:00".to_owned(), Some("morning"), true))
        );
    }

    #[test]
    fn trailing_hours_and_months() {
        assert_eq!(
            run("08 evening"),
            Some(("8:00 pm ".to_owned(), Some("evening"), false))
        );
        assert_eq!(
            run("08:05 morning"),
            Some(("8:05 am ".to_owned(), Some("morning"), false))
        );
        assert_eq!(
            run("6 night"),
            Some(("6:00 pm ".to_owned(), Some("night"), false))
        );
        assert_eq!(
            run("11 night"),
            Some(("11:00 pm ".to_owned(), Some("night"), false))
        );
        assert_eq!(
            run("12 night"),
            Some(("12:00 am ".to_owned(), Some("night"), false))
        );
        assert_eq!(
            run("13 evening"),
            Some(("13 evening".to_owned(), None, false))
        );
        assert_eq!(
            run("january 8 evening"),
            Some(("january 8   18:00:00".to_owned(), Some("evening"), true))
        );
        assert_eq!(
            run("2020 january 8 evening"),
            Some(("2020 january 8:00 pm ".to_owned(), Some("evening"), false))
        );
        assert_eq!(
            run("123 evening"),
            Some(("123   18:00:00".to_owned(), Some("evening"), true))
        );
    }
}
