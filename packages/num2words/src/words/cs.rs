//! Czech.

use super::{digits, groups, push};

const ONES: [&str; 10] = [
    "", "jedna", "dva", "tři", "čtyři", "pět", "šest", "sedm", "osm", "devět",
];
const TEENS: [&str; 10] = [
    "deset",
    "jedenáct",
    "dvanáct",
    "třináct",
    "čtrnáct",
    "patnáct",
    "šestnáct",
    "sedmnáct",
    "osmnáct",
    "devatenáct",
];
const TENS: [&str; 10] = [
    "",
    "",
    "dvacet",
    "třicet",
    "čtyřicet",
    "padesát",
    "šedesát",
    "sedmdesát",
    "osmdesát",
    "devadesát",
];
const HUNDREDS: [&str; 10] = [
    "",
    "sto",
    "dvěstě",
    "třista",
    "čtyřista",
    "pětset",
    "šestset",
    "sedmset",
    "osmset",
    "devětset",
];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["tisíc", "tisíce", "tisíc"],
    ["milion", "miliony", "milionů"],
    ["miliarda", "miliardy", "miliard"],
    ["bilion", "biliony", "bilionů"],
    ["biliarda", "biliardy", "biliard"],
    ["trilion", "triliony", "trilionů"],
    ["triliarda", "triliardy", "triliard"],
    ["kvadrilion", "kvadriliony", "kvadrilionů"],
    ["kvadriliarda", "kvadriliardy", "kvadriliard"],
    ["quintillion", "quintilliony", "quintillionů"],
];

fn plural_form(number: usize) -> usize {
    if number == 1 {
        0
    } else if (2..5).contains(&(number % 10)) && !(10..=20).contains(&(number % 100)) {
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
        return Some("nula".to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let (hundreds, tens, ones) = digits(group);
        if hundreds > 0 {
            push(&mut text, HUNDREDS[hundreds]);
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
