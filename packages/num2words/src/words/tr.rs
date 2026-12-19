//! Turkish.

use super::{digits, groups};

const MAX: u128 = 1 << 53;

const ONES: [&str; 10] = [
    "", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz",
];
const TENS: [&str; 10] = [
    "", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan",
];
const TRIPLETS: [&str; 6] = ["", "bin", "milyon", "milyar", "trilyon", "katrilyon"];

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 || number >= MAX {
        return None;
    }
    if number == 0 {
        return Some("sıfır".to_owned());
    }
    let mut text = String::with_capacity(96);
    let mut first = true;
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let is_top = first;
        first = false;
        let (hundreds, tens, ones) = digits(group);
        let has_lower = position > 0 && !number.is_multiple_of(1000_u128.pow(position as u32));
        if hundreds > 0 {
            if hundreds > 1 {
                text.push_str(ONES[hundreds]);
            }
            text.push_str("yüz");
        }
        if tens > 0 {
            text.push_str(TENS[tens]);
        }
        if ones > 0 {
            let omit = match position {
                0 => false,
                1 if hundreds == 0 && tens == 0 => ones == 1,
                1 => is_top && hundreds > 0 && ones == 1 && has_lower,
                _ => !is_top && has_lower && hundreds == 0 && tens == 0,
            };
            if !omit {
                text.push_str(ONES[ones]);
            }
        }
        if position > 0 {
            text.push_str(TRIPLETS.get(position)?);
        }
    }
    Some(text)
}
