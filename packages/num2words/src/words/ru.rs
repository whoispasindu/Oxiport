//! Russian.

use super::{digits, groups, push};

const ONES: [[&str; 10]; 3] = [
    [
        "",
        "один",
        "два",
        "три",
        "четыре",
        "пять",
        "шесть",
        "семь",
        "восемь",
        "девять",
    ],
    [
        "",
        "одна",
        "две",
        "три",
        "четыре",
        "пять",
        "шесть",
        "семь",
        "восемь",
        "девять",
    ],
    [
        "",
        "одно",
        "два",
        "три",
        "четыре",
        "пять",
        "шесть",
        "семь",
        "восемь",
        "девять",
    ],
];
const TEENS: [&str; 10] = [
    "десять",
    "одиннадцать",
    "двенадцать",
    "тринадцать",
    "четырнадцать",
    "пятнадцать",
    "шестнадцать",
    "семнадцать",
    "восемнадцать",
    "девятнадцать",
];
const TENS: [&str; 10] = [
    "",
    "",
    "двадцать",
    "тридцать",
    "сорок",
    "пятьдесят",
    "шестьдесят",
    "семьдесят",
    "восемьдесят",
    "девяносто",
];
const HUNDREDS: [&str; 10] = [
    "",
    "сто",
    "двести",
    "триста",
    "четыреста",
    "пятьсот",
    "шестьсот",
    "семьсот",
    "восемьсот",
    "девятьсот",
];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["тысяча", "тысячи", "тысяч"],
    ["миллион", "миллиона", "миллионов"],
    ["миллиард", "миллиарда", "миллиардов"],
    ["триллион", "триллиона", "триллионов"],
    ["квадриллион", "квадриллиона", "квадриллионов"],
    ["квинтиллион", "квинтиллиона", "квинтиллионов"],
    ["секстиллион", "секстиллиона", "секстиллионов"],
    ["септиллион", "септиллиона", "септиллионов"],
    ["октиллион", "октиллиона", "октиллионов"],
    ["нониллион", "нониллиона", "нониллионов"],
];

fn plural_form(number: usize) -> usize {
    if (11..=14).contains(&(number % 100)) {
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
    let base_ones = match variant {
        0 => &ONES[0],
        1 => &ONES[1],
        2 => &ONES[2],
        _ => return None,
    };
    if number == 0 {
        return Some("ноль".to_owned());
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
            let ones_words = if position == 1 { &ONES[1] } else { base_ones };
            push(&mut text, ones_words[ones]);
        }
        if let Some(word) = scale {
            push(&mut text, word);
        }
    }
    Some(text)
}
