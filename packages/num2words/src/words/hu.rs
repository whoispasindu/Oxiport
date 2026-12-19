//! Hungarian.

use super::{digits, groups};

const LOW: [&str; 30] = [
    "nulla",
    "egy",
    "kettő",
    "három",
    "négy",
    "öt",
    "hat",
    "hét",
    "nyolc",
    "kilenc",
    "tíz",
    "tizenegy",
    "tizenkettő",
    "tizenhárom",
    "tizennégy",
    "tizenöt",
    "tizenhat",
    "tizenhét",
    "tizennyolc",
    "tizenkilenc",
    "húsz",
    "huszonegy",
    "huszonkettő",
    "huszonhárom",
    "huszonnégy",
    "huszonöt",
    "huszonhat",
    "huszonhét",
    "huszonnyolc",
    "huszonkilenc",
];

const TENS: [&str; 10] = [
    "",
    "",
    "",
    "harminc",
    "negyven",
    "ötven",
    "hatvan",
    "hetven",
    "nyolcvan",
    "kilencven",
];

const SCALES: [&str; 13] = [
    "",
    "ezer",
    "millió",
    "milliárd",
    "billió",
    "billiárd",
    "trillió",
    "trilliárd",
    "quadrillió",
    "quadrilliárd",
    "quintillió",
    "quintilliárd",
    "sextillió",
];

fn write_group(text: &mut String, group: usize) -> Option<()> {
    if group == 2 {
        text.push_str("két");
        return Some(());
    }
    if group < 30 {
        text.push_str(LOW.get(group)?);
        return Some(());
    }
    let (hundreds, tens, ones) = digits(group);
    if hundreds > 0 {
        if hundreds == 2 {
            text.push_str("két");
        } else if hundreds > 1 {
            text.push_str(LOW.get(hundreds)?);
        }
        text.push_str("száz");
    }
    let rest = group % 100;
    if rest == 2 {
        text.push_str("két");
    } else if rest < 30 {
        if rest > 0 {
            text.push_str(LOW.get(rest)?);
        }
    } else {
        text.push_str(TENS.get(tens)?);
        if ones > 0 {
            text.push_str(LOW.get(ones)?);
        }
    }
    Some(())
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number == 0 {
        return Some("nulla".to_owned());
    }
    if number == 2 {
        return Some("kettő".to_owned());
    }
    let mut text = String::with_capacity(96);
    let mut need_hyphen = false;
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if need_hyphen {
            text.push('-');
        }
        if !(position == 1 && group == 1) {
            write_group(&mut text, group)?;
        }
        text.push_str(SCALES.get(position)?);
        need_hyphen = position >= 2 || group > 1;
    }
    Some(text)
}
