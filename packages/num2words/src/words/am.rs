//! Amharic.

use super::{digits, groups, push};

const LOW: [&str; 21] = [
    "ዜሮ",
    "አንድ",
    "ሁለት",
    "ሦስት",
    "አራት",
    "አምስት",
    "ስድስት",
    "ሰባት",
    "ስምንት",
    "ዘጠኝ",
    "አሥር",
    "አሥራ አንድ",
    "አሥራ ሁለት",
    "አሥራ ሦስት",
    "አሥራ አራት",
    "አሥራ አምስት",
    "አስራ ስድስት",
    "አሥራ ሰባት",
    "አሥራ ስምንት",
    "አሥራ ዘጠኝ",
    "ሃያ",
];
const TENS: [&str; 10] = [
    "",
    "",
    "ሃያ",
    "ሠላሳ",
    "አርባ",
    "አምሳ",
    "ስድሳ",
    "ሰባ",
    "ሰማኒያ",
    "ዘጠና",
];
const SCALES: [&str; 13] = [
    "",
    "ሺህ",
    "mሚሊዮን",
    "bቢሊዮን",
    "trሚሊዮን",
    "quadrሚሊዮን",
    "quintሚሊዮን",
    "sextሚሊዮን",
    "septሚሊዮን",
    "octሚሊዮን",
    "nonሚሊዮን",
    "decሚሊዮን",
    "undecሚሊዮን",
];

fn push_group(text: &mut String, group: usize) {
    let (hundreds, tens, ones) = digits(group);
    if hundreds > 0 {
        push(text, LOW[hundreds]);
        push(text, "መቶ");
    }
    let below = group % 100;
    if below > 0 {
        if below <= 20 {
            push(text, LOW[below]);
        } else {
            push(text, TENS[tens]);
            if ones > 0 {
                push(text, LOW[ones]);
            }
        }
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number == 0 {
        return Some(LOW[0].to_owned());
    }
    if number == 100 {
        return Some("መቶ".to_owned());
    }
    let mut text = String::with_capacity(64);
    let mut first = true;
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if first {
            first = false;
            push_group(&mut text, group);
            if position > 0 {
                push(&mut text, SCALES.get(position)?);
            }
        } else if position == 0 && group < 100 {
            push_group(&mut text, group);
        } else {
            return None;
        }
    }
    Some(text)
}
