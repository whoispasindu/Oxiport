//! Lithuanian.

use super::{digits, groups, push};

const ONES: [&str; 10] = [
    "", "vienas", "du", "trys", "keturi", "penki", "šeši", "septyni", "aštuoni", "devyni",
];
const ONES_FEMININE: [&str; 10] = [
    "",
    "viena",
    "dvi",
    "trys",
    "keturios",
    "penkios",
    "šešios",
    "septynios",
    "aštuonios",
    "devynios",
];
const TEENS: [&str; 10] = [
    "dešimt",
    "vienuolika",
    "dvylika",
    "trylika",
    "keturiolika",
    "penkiolika",
    "šešiolika",
    "septyniolika",
    "aštuoniolika",
    "devyniolika",
];
const TENS: [&str; 10] = [
    "",
    "",
    "dvidešimt",
    "trisdešimt",
    "keturiasdešimt",
    "penkiasdešimt",
    "šešiasdešimt",
    "septyniasdešimt",
    "aštuoniasdešimt",
    "devyniasdešimt",
];
const HUNDRED: [&str; 2] = ["šimtas", "šimtai"];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["tūkstantis", "tūkstančiai", "tūkstančių"],
    ["milijonas", "milijonai", "milijonų"],
    ["milijardas", "milijardai", "milijardų"],
    ["trilijonas", "trilijonai", "trilijonų"],
    ["kvadrilijonas", "kvadrilijonai", "kvadrilijonų"],
    ["kvintilijonas", "kvintilijonai", "kvintilijonų"],
    ["sikstilijonas", "sikstilijonai", "sikstilijonų"],
    ["septilijonas", "septilijonai", "septilijonų"],
    ["oktilijonas", "oktilijonai", "oktilijonų"],
    ["naintilijonas", "naintilijonai", "naintilijonų"],
];

fn plural_form(group: usize) -> usize {
    let (_, tens, ones) = digits(group);
    if tens == 1 || ones == 0 || group == 0 {
        2
    } else if ones == 1 {
        0
    } else {
        1
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    let feminine = match variant {
        0 => false,
        1 => true,
        _ => return None,
    };
    if number == 0 {
        return Some("nulis".to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let (hundreds, tens, ones) = digits(group);
        if hundreds > 0 {
            push(&mut text, ONES[hundreds]);
            if hundreds > 1 {
                push(&mut text, HUNDRED[1]);
            } else {
                push(&mut text, HUNDRED[0]);
            }
        }
        if tens > 1 {
            push(&mut text, TENS[tens]);
        }
        if tens == 1 {
            push(&mut text, TEENS[ones]);
        } else if ones > 0 {
            if feminine && position == 0 && number < 1000 {
                push(&mut text, ONES_FEMININE[ones]);
            } else {
                push(&mut text, ONES[ones]);
            }
        }
        if position > 0 {
            push(&mut text, THOUSANDS.get(position)?[plural_form(group)]);
        }
    }
    Some(text)
}
