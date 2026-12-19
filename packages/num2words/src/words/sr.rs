//! Serbian.

use super::{digits, groups, push};

const ONES: [[&str; 10]; 2] = [
    [
        "", "jedan", "dva", "tri", "četiri", "pet", "šest", "sedam", "osam", "devet",
    ],
    [
        "", "jedna", "dve", "tri", "četiri", "pet", "šest", "sedam", "osam", "devet",
    ],
];
const TEENS: [&str; 10] = [
    "deset",
    "jedanaest",
    "dvanaest",
    "trinaest",
    "četrnaest",
    "petnaest",
    "šesnaest",
    "sedamnaest",
    "osamnaest",
    "devetnaest",
];
const TENS: [&str; 10] = [
    "",
    "",
    "dvadeset",
    "trideset",
    "četrdeset",
    "pedeset",
    "šezdeset",
    "sedamdeset",
    "osamdeset",
    "devedeset",
];
const HUNDREDS: [&str; 10] = [
    "",
    "sto",
    "dvesta",
    "trista",
    "četristo",
    "petsto",
    "šesto",
    "sedamsto",
    "osamsto",
    "devetsto",
];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["hiljada", "hiljade", "hiljada"],
    ["milion", "miliona", "miliona"],
    ["bilion", "biliona", "biliona"],
    ["trilion", "triliona", "triliona"],
    ["kvadrilion", "kvadriliona", "kvadriliona"],
    ["kvintilion", "kvintiliona", "kvintiliona"],
    ["sekstilion", "sekstiliona", "sekstiliona"],
    ["septilion", "septiliona", "septiliona"],
    ["oktilion", "oktiliona", "oktiliona"],
    ["nonilion", "noniliona", "noniliona"],
];

fn plural_form(number: usize) -> usize {
    if (10..=20).contains(&(number % 100)) {
        2
    } else if number % 10 == 1 {
        0
    } else if (2..=4).contains(&(number % 10)) {
        1
    } else {
        2
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    let feminine = match variant {
        0 => false,
        1 => true,
        _ => return None,
    };
    if number == 0 {
        return Some("nula".to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let scale = if position > 0 {
            Some(THOUSANDS.get(position)?[plural_form(group)])
        } else {
            None
        };
        let (hundreds, tens, ones) = digits(group);
        if hundreds > 0 {
            push(&mut text, HUNDREDS[hundreds]);
        }
        if tens > 1 {
            push(&mut text, TENS[tens]);
        }
        if tens == 1 {
            push(&mut text, TEENS[ones]);
        } else if ones > 0 {
            let ones_words = if feminine || position == 1 {
                &ONES[1]
            } else {
                &ONES[0]
            };
            push(&mut text, ones_words[ones]);
        }
        if let Some(word) = scale {
            push(&mut text, word);
        }
    }
    Some(text)
}
