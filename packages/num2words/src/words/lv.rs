//! Latvian.

use super::{digits, groups, push};

const ONES: [&str; 10] = [
    "", "viens", "divi", "trīs", "četri", "pieci", "seši", "septiņi", "astoņi", "deviņi",
];
const TEENS: [&str; 10] = [
    "desmit",
    "vienpadsmit",
    "divpadsmit",
    "trīspadsmit",
    "četrpadsmit",
    "piecpadsmit",
    "sešpadsmit",
    "septiņpadsmit",
    "astoņpadsmit",
    "deviņpadsmit",
];
const TENS: [&str; 10] = [
    "",
    "",
    "divdesmit",
    "trīsdesmit",
    "četrdesmit",
    "piecdesmit",
    "sešdesmit",
    "septiņdesmit",
    "astoņdesmit",
    "deviņdesmit",
];
const HUNDRED: [&str; 3] = ["simts", "simti", "simtu"];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["tūkstotis", "tūkstoši", "tūkstošu"],
    ["miljons", "miljoni", "miljonu"],
    ["miljards", "miljardi", "miljardu"],
    ["triljons", "triljoni", "triljonu"],
    ["kvadriljons", "kvadriljoni", "kvadriljonu"],
    ["kvintiljons", "kvintiljoni", "kvintiljonu"],
    ["sikstiljons", "sikstiljoni", "sikstiljonu"],
    ["septiljons", "septiljoni", "septiljonu"],
    ["oktiljons", "oktiljoni", "oktiljonu"],
    ["nontiljons", "nontiljoni", "nontiljonu"],
];

fn plural_form(number: usize) -> usize {
    if number % 10 == 1 && number % 100 != 11 {
        0
    } else if number != 0 {
        1
    } else {
        2
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number == 0 {
        return Some("nulle".to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let (hundreds, tens, ones) = digits(group);
        if hundreds == 1 && tens == 0 && ones > 0 {
            push(&mut text, HUNDRED[2]);
        } else if hundreds > 1 {
            push(&mut text, ONES[hundreds]);
            push(&mut text, HUNDRED[1]);
        } else if hundreds > 0 {
            push(&mut text, HUNDRED[0]);
        }
        if tens > 1 {
            push(&mut text, TENS[tens]);
        }
        if tens == 1 {
            push(&mut text, TEENS[ones]);
        } else if ones > 0 && !(position > 0 && group == 1) {
            push(&mut text, ONES[ones]);
        }
        if position > 0 {
            push(&mut text, THOUSANDS.get(position)?[plural_form(group)]);
        }
    }
    Some(text)
}
