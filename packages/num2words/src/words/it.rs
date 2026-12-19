//! Italian.

use super::{digits, groups};

const UNDER_20: [&str; 20] = [
    "zero",
    "uno",
    "due",
    "tre",
    "quattro",
    "cinque",
    "sei",
    "sette",
    "otto",
    "nove",
    "dieci",
    "undici",
    "dodici",
    "tredici",
    "quattordici",
    "quindici",
    "sedici",
    "diciassette",
    "diciotto",
    "diciannove",
];

const TENS: [&str; 10] = [
    "",
    "",
    "venti",
    "trenta",
    "quaranta",
    "cinquanta",
    "sessanta",
    "settanta",
    "ottanta",
    "novanta",
];

const EXPONENT_PREFIXES: [&str; 7] = ["zero", "m", "b", "tr", "quadr", "quint", "sest"];

/// Tells if a word that ends in "tre" gets an accent.
///
/// The original goes over a finished word again for every larger part of the number. Each time it
/// adds the accent or takes it away.
fn has_accent(group: usize, passes: usize) -> bool {
    let own_passes = usize::from(group > 99) + usize::from(group % 100 > 3);
    (own_passes + passes) % 2 == 1
}

fn write_under_1000(text: &mut String, group: usize, accent_end_tre: bool) -> Option<()> {
    let (hundreds, tens, ones) = digits(group);
    let rest = group % 100;
    if hundreds > 0 {
        if hundreds > 1 {
            text.push_str(UNDER_20.get(hundreds)?);
        }
        if rest == 8 || (80..90).contains(&rest) {
            text.push_str("cent");
        } else {
            text.push_str("cento");
        }
    }
    if rest == 18 && hundreds > 0 {
        text.push_str("dicotto");
    } else if rest == 3 && accent_end_tre {
        text.push_str("tré");
    } else if rest > 0 && rest < 20 {
        text.push_str(UNDER_20.get(rest)?);
    } else if rest >= 20 {
        text.push_str(TENS.get(tens)?);
        if ones == 1 || ones == 8 {
            text.pop();
        }
        if ones == 3 && accent_end_tre {
            text.push_str("tré");
        } else if ones > 0 {
            text.push_str(UNDER_20.get(ones)?);
        }
    }
    Some(())
}

fn push_scale(text: &mut String, position: usize, plural: bool) -> Option<()> {
    text.push_str(EXPONENT_PREFIXES.get(position / 2)?);
    let suffix = match (position.is_multiple_of(2), plural) {
        (true, false) => "ilione",
        (true, true) => "ilioni",
        (false, false) => "iliardo",
        (false, true) => "iliardi",
    };
    text.push_str(suffix);
    Some(())
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number == 0 {
        return Some("zero".to_owned());
    }
    let has_small = !number.is_multiple_of(1_000_000);
    let large_count = groups(number)
        .filter(|&(position, group)| position >= 2 && group > 0)
        .count();
    let mut large_left = large_count;
    let has_thousands = !(number / 1000).is_multiple_of(1000);
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if position >= 2 {
            if group == 1 {
                text.push_str("un ");
                push_scale(&mut text, position, false)?;
            } else {
                let passes = large_count - large_left + 1;
                write_under_1000(&mut text, group, group > 3 && has_accent(group, passes))?;
                text.push(' ');
                push_scale(&mut text, position, true)?;
            }
            large_left -= 1;
            let remaining = large_left + usize::from(has_small);
            if remaining >= 2 {
                text.push_str(", ");
            } else if remaining == 1 {
                text.push_str(" e ");
            }
        } else if position == 1 {
            if group == 1 {
                text.push_str("mille");
            } else {
                write_under_1000(&mut text, group, false)?;
                text.push_str("mila");
            }
        } else {
            let passes = large_count + usize::from(has_thousands);
            let is_compound = group > 3 || has_thousands;
            write_under_1000(&mut text, group, is_compound && has_accent(group, passes))?;
        }
    }
    Some(text)
}
