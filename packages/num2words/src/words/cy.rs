//! Welsh.

use super::groups;

const LIMIT: u128 = 999 * 10u128.pow(33);

#[derive(Clone, Copy)]
enum Mutation {
    None,
    Soft,
    Aspirated,
}

const CARDINAL_MASC: [(&str, Mutation, &str); 20] = [
    ("", Mutation::None, ""),
    ("un", Mutation::None, ""),
    ("dau", Mutation::Soft, ""),
    ("tri", Mutation::Aspirated, ""),
    ("pedwar", Mutation::None, ""),
    ("pump", Mutation::None, ""),
    ("chwech", Mutation::Aspirated, ""),
    ("saith", Mutation::None, ""),
    ("wyth", Mutation::None, ""),
    ("naw", Mutation::None, ""),
    ("deg", Mutation::None, ""),
    ("un", Mutation::None, "ar ddeg"),
    ("deuddeg", Mutation::None, ""),
    ("tri", Mutation::Aspirated, "ar ddeg"),
    ("pedwar", Mutation::None, "ar ddeg"),
    ("pymtheg", Mutation::None, ""),
    ("un", Mutation::None, "ar bymtheg"),
    ("dau", Mutation::Soft, "ar bymtheg"),
    ("deunaw", Mutation::None, ""),
    ("pedwar", Mutation::None, "ar bymtheg"),
];
const CARDINAL_FEM: [(&str, Mutation, &str); 20] = [
    ("", Mutation::None, ""),
    ("un", Mutation::None, ""),
    ("dwy", Mutation::Soft, ""),
    ("tair", Mutation::None, ""),
    ("pedair", Mutation::None, ""),
    ("pump", Mutation::None, ""),
    ("chwech", Mutation::Aspirated, ""),
    ("saith", Mutation::None, ""),
    ("wyth", Mutation::None, ""),
    ("naw", Mutation::None, ""),
    ("deg", Mutation::None, ""),
    ("un", Mutation::None, "ar ddeg"),
    ("deuddeg", Mutation::None, ""),
    ("tair", Mutation::None, "ar ddeg"),
    ("pedair", Mutation::None, "ar ddeg"),
    ("pymtheg", Mutation::None, ""),
    ("un", Mutation::None, "ar bymtheg"),
    ("dwy", Mutation::Soft, "ar bymtheg"),
    ("deunaw", Mutation::None, ""),
    ("pedair", Mutation::None, "ar bymtheg"),
];
const TENS: [&str; 5] = ["", "ugain", "deugain", "trigain", "pedwar ugain"];
const MILLIONS: [&str; 11] = [
    "mil",
    "miliwn",
    "biliwn",
    "triliwn",
    "cwadriliwn",
    "cwintiliwn",
    "secsttiliwn",
    "septiliwn",
    "octiliwn",
    "noniliwn",
    "dengiliwn",
];

fn push_mut(text: &mut String, last: &mut Mutation, word: &str, next: Mutation) {
    if !text.is_empty() {
        text.push(' ');
    }
    match *last {
        Mutation::None => text.push_str(word),
        Mutation::Soft => {
            if let Some(rest) = word.strip_prefix('p').filter(|r| !r.starts_with('h')) {
                text.push('b');
                text.push_str(rest);
            } else if let Some(rest) = word.strip_prefix('t').filter(|r| !r.starts_with('h')) {
                text.push('d');
                text.push_str(rest);
            } else if let Some(rest) = word.strip_prefix('c').filter(|r| !r.starts_with('h')) {
                text.push('g');
                text.push_str(rest);
            } else if let Some(rest) = word.strip_prefix(['b', 'm']) {
                text.push('f');
                text.push_str(rest);
            } else if word.starts_with('d') && !word.starts_with("dd") {
                text.push('d');
                text.push_str(word);
            } else if let Some(rest) = word.strip_prefix("ll") {
                text.push('l');
                text.push_str(rest);
            } else if let Some(rest) = word.strip_prefix("rh") {
                text.push('r');
                text.push_str(rest);
            } else if word == "ugain" {
                text.push_str("hugain");
            } else {
                text.push_str(word);
            }
        }
        Mutation::Aspirated => {
            if let Some(rest) = word.strip_prefix('p').filter(|r| !r.starts_with('h')) {
                text.push_str("ph");
                text.push_str(rest);
            } else if let Some(rest) = word.strip_prefix('t').filter(|r| !r.starts_with('h')) {
                text.push_str("th");
                text.push_str(rest);
            } else if let Some(rest) = word.strip_prefix('c').filter(|r| !r.starts_with('h')) {
                text.push_str("ch");
                text.push_str(rest);
            } else {
                text.push_str(word);
            }
        }
    }
    *last = next;
}

fn push_unit(text: &mut String, last: &mut Mutation, number: usize, fem: bool) {
    let (word, mutation, suffix) = if fem {
        CARDINAL_FEM[number]
    } else {
        CARDINAL_MASC[number]
    };
    push_mut(text, last, word, mutation);
    if !suffix.is_empty() {
        push_mut(text, last, suffix, Mutation::None);
    }
}

fn push_hundred_group(text: &mut String, last: &mut Mutation, group: usize, fem: bool) {
    let hundreds = group / 100;
    let until100 = group % 100;
    if hundreds > 0 {
        if hundreds > 1 {
            push_unit(text, last, hundreds, false);
        }
        push_mut(text, last, "cant", Mutation::None);
        if until100 > 0 {
            if matches!(
                until100,
                1 | 8 | 11 | 16 | 20 | 21 | 31 | 36 | 41 | 48 | 61 | 68 | 71 | 81 | 88 | 91
            ) {
                push_mut(text, last, "ac", Mutation::None);
            } else {
                push_mut(text, last, "a", Mutation::Aspirated);
            }
        }
    }
    if until100 > 0 {
        if (50..=59).contains(&until100) {
            let units = group % 10;
            if hundreds > 0 {
                match units {
                    0 => push_mut(text, last, "hanner", Mutation::None),
                    1 => push_mut(text, last, "hanner ac un", Mutation::None),
                    _ => {
                        push_mut(text, last, "hanner a", Mutation::Aspirated);
                        push_unit(text, last, units, fem);
                    }
                }
            } else {
                match units {
                    0 => push_mut(text, last, "hanner cant", Mutation::None),
                    1 => push_mut(text, last, "hanner cant ac un", Mutation::None),
                    _ => {
                        push_mut(text, last, "hanner cant a", Mutation::Aspirated);
                        push_unit(text, last, units, fem);
                    }
                }
            }
        } else if group < 20 {
            push_unit(text, last, group, fem);
        } else {
            let tens = until100 / 20;
            let units = group % 20;
            if units != 0 {
                push_unit(text, last, units, fem);
                if tens > 1 {
                    push_mut(text, last, "a", Mutation::Aspirated);
                    push_mut(text, last, TENS[tens], Mutation::None);
                } else if tens == 1 {
                    push_mut(text, last, "ar", Mutation::Soft);
                    push_mut(text, last, TENS[tens], Mutation::None);
                }
            } else if tens > 0 {
                push_mut(text, last, TENS[tens], Mutation::None);
            }
        }
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 || number >= LIMIT {
        return None;
    }
    if number == 0 {
        return Some("dim".to_owned());
    }
    let mut text = String::with_capacity(128);
    let mut last = Mutation::None;
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if group > 1 || position == 0 {
            push_hundred_group(&mut text, &mut last, group, position == 1);
        }
        if position > 0 {
            push_mut(
                &mut text,
                &mut last,
                MILLIONS.get(position - 1)?,
                Mutation::None,
            );
        }
    }
    Some(text)
}
