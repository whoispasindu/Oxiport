//! Ukrainian.

use super::{digits, groups, push};

const ONES: [[&str; 10]; 2] = [
    [
        "",
        "один",
        "два",
        "три",
        "чотири",
        "п'ять",
        "шість",
        "сім",
        "вісім",
        "дев'ять",
    ],
    [
        "",
        "одна",
        "дві",
        "три",
        "чотири",
        "п'ять",
        "шість",
        "сім",
        "вісім",
        "дев'ять",
    ],
];
const TEENS: [&str; 10] = [
    "десять",
    "одинадцять",
    "дванадцять",
    "тринадцять",
    "чотирнадцять",
    "п'ятнадцять",
    "шістнадцять",
    "сімнадцять",
    "вісімнадцять",
    "дев'ятнадцять",
];
const TENS: [&str; 10] = [
    "",
    "",
    "двадцять",
    "тридцять",
    "сорок",
    "п'ятдесят",
    "шістдесят",
    "сімдесят",
    "вісімдесят",
    "дев'яносто",
];
const HUNDREDS: [&str; 10] = [
    "",
    "сто",
    "двісті",
    "триста",
    "чотириста",
    "п'ятсот",
    "шістсот",
    "сімсот",
    "вісімсот",
    "дев'ятсот",
];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["тисяча", "тисячі", "тисяч"],
    ["мільйон", "мільйони", "мільйонів"],
    ["мільярд", "мільярди", "мільярдів"],
    ["трильйон", "трильйони", "трильйонів"],
    ["квадрильйон", "квадрильйони", "квадрильйонів"],
    ["квінтильйон", "квінтильйони", "квінтильйонів"],
    ["секстильйон", "секстильйони", "секстильйонів"],
    ["септильйон", "септильйони", "септильйонів"],
    ["октильйон", "октильйони", "октильйонів"],
    ["нонільйон", "нонільйони", "нонільйонів"],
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
        return Some("нуль".to_owned());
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
            let ones_words = if position == 1 || (feminine && position == 0) {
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
