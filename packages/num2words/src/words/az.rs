//! Azerbaijani.

use super::{digits, groups, push};

const DIGITS: [&str; 10] = [
    "sıfır", "bir", "iki", "üç", "dörd", "beş", "altı", "yeddi", "səkkiz", "doqquz",
];
const DECIMALS: [&str; 10] = [
    "", "on", "iyirmi", "otuz", "qırx", "əlli", "altmış", "yetmiş", "səksən", "doxsan",
];
const SCALES: [&str; 13] = [
    "",
    "min",
    "milyon",
    "milyard",
    "trilyon",
    "katrilyon",
    "kentilyon",
    "sekstilyon",
    "septilyon",
    "oktilyon",
    "nonilyon",
    "desilyon",
    "undesilyon",
];

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number == 0 {
        return Some(DIGITS[0].to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let (hundreds, tens, ones) = digits(group);
        if hundreds > 1 {
            push(&mut text, DIGITS[hundreds]);
        }
        if hundreds > 0 {
            push(&mut text, "yüz");
        }
        if tens > 0 {
            push(&mut text, DECIMALS[tens]);
        }
        if ones > 0 && !(position == 1 && ones == 1) {
            push(&mut text, DIGITS[ones]);
        }
        if position > 0 {
            push(&mut text, SCALES.get(position)?);
        }
    }
    Some(text)
}
