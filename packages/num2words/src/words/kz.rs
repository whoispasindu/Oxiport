//! Kazakh.

use super::{digits, groups, push};

const ONES: [&str; 10] = [
    "",
    "бір",
    "екі",
    "үш",
    "төрт",
    "бес",
    "алты",
    "жеті",
    "сегіз",
    "тоғыз",
];
const TEN: &str = "он";
const TENS: [&str; 10] = [
    "",
    "",
    "жиырма",
    "отыз",
    "қырық",
    "елу",
    "алпыс",
    "жетпіс",
    "сексен",
    "тоқсан",
];
const HUNDRED: &str = "жүз";
const THOUSANDS: [&str; 11] = [
    "",
    "мың",
    "миллион",
    "миллиард",
    "триллион",
    "квадриллион",
    "квинтиллион",
    "секстиллион",
    "септиллион",
    "октиллион",
    "нониллион",
];

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant > 1 {
        return None;
    }
    if number == 0 {
        return Some("нөл".to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        let (hundreds, tens, ones) = digits(group);
        if hundreds > 0 {
            if hundreds > 1 {
                push(&mut text, ONES[hundreds]);
            }
            push(&mut text, HUNDRED);
        }
        if tens == 1 {
            push(&mut text, TEN);
        } else if tens > 1 {
            push(&mut text, TENS[tens]);
        }
        if ones > 0 {
            push(&mut text, ONES[ones]);
        }
        if position > 0 {
            push(&mut text, THOUSANDS.get(position)?);
        }
    }
    Some(text)
}
