//! Belarusian.

use super::{digits, groups, push};

const ONES: [[&str; 10]; 3] = [
    [
        "",
        "адзін",
        "два",
        "тры",
        "чатыры",
        "пяць",
        "шэсць",
        "сем",
        "восем",
        "дзевяць",
    ],
    [
        "",
        "адна",
        "дзве",
        "тры",
        "чатыры",
        "пяць",
        "шэсць",
        "сем",
        "восем",
        "дзевяць",
    ],
    [
        "",
        "адно",
        "два",
        "тры",
        "чатыры",
        "пяць",
        "шэсць",
        "сем",
        "восем",
        "дзевяць",
    ],
];
const TEENS: [&str; 10] = [
    "дзесяць",
    "адзінаццаць",
    "дванаццаць",
    "трынаццаць",
    "чатырнаццаць",
    "пятнаццаць",
    "шаснаццаць",
    "сямнаццаць",
    "васямнаццаць",
    "дзевятнаццаць",
];
const TENS: [&str; 10] = [
    "",
    "",
    "дваццаць",
    "трыццаць",
    "сорак",
    "пяцьдзясят",
    "шэсцьдзясят",
    "семдзесят",
    "восемдзесят",
    "дзевяноста",
];
const HUNDREDS: [&str; 10] = [
    "",
    "сто",
    "дзвесце",
    "трыста",
    "чатырыста",
    "пяцьсот",
    "шэсцьсот",
    "семсот",
    "восемсот",
    "дзевяцьсот",
];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["тысяча", "тысячы", "тысяч"],
    ["мільён", "мільёны", "мільёнаў"],
    ["мільярд", "мільярды", "мільярдаў"],
    ["трыльён", "трыльёны", "трыльёнаў"],
    ["квадрыльён", "квадрыльёны", "квадрыльёнаў"],
    ["квінтыльён", "квінтыльёны", "квінтыльёнаў"],
    ["секстыльён", "секстыльёны", "секстыльёнаў"],
    ["сэптыльён", "сэптыльёны", "сэптыльёнаў"],
    ["актыльён", "актыльёны", "актыльёнаў"],
    ["нанільён", "нанільёны", "нанільёнаў"],
];

fn plural_form(number: usize) -> usize {
    if (10..=20).contains(&(number % 100)) {
        2
    } else {
        match number % 10 {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        }
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    let gender = match variant {
        0..=2 => variant as usize,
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
            let form = match position {
                0 => gender,
                1 => 1,
                _ => 0,
            };
            push(&mut text, ONES[form][ones]);
        }
        if position > 0 {
            push(&mut text, THOUSANDS.get(position)?[plural_form(group)]);
        }
    }
    Some(text)
}
