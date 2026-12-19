//! Chechen.

use super::{groups, push};

const LIMIT: u128 = 10u128.pow(34);

const ABS: [&str; 20] = [
    "ноль",
    "цхьаъ",
    "шиъ",
    "кхоъ",
    "диъ",
    "пхиъ",
    "ялх",
    "ворхӀ",
    "бархӀ",
    "исс",
    "итт",
    "цхьайтта",
    "шийтта",
    "кхойтта",
    "дейтта",
    "пхийтта",
    "ялхитта",
    "вуьрхӀитта",
    "берхӀитта",
    "ткъайесна",
];
const ATTR: [&str; 20] = [
    "ноль",
    "цхьа",
    "ши",
    "кхо",
    "ди",
    "пхи",
    "ялх",
    "ворхӀ",
    "бархӀ",
    "исс",
    "итт",
    "цхьайтта",
    "шийтта",
    "кхойтта",
    "дейтта",
    "пхийтта",
    "ялхитта",
    "вуьрхӀитта",
    "берхӀитта",
    "ткъайесна",
];
const TWENTIES_ABS: [&str; 5] = ["", "ткъа", "шовзткъа", "кхузткъа", "дезткъа"];
const TWENTIES_ATTR: [&str; 5] = ["", "ткъе", "шовзткъе", "кхузткъе", "дезткъе"];
const ILLIONS: [&str; 10] = [
    "миллион",
    "миллиард",
    "биллион",
    "биллиард",
    "триллион",
    "триллиард",
    "квадриллион",
    "квадриллиард",
    "квинтиллион",
    "квинтиллиард",
];

fn push_under_1000(text: &mut String, number: usize, attr: bool) {
    let hundreds = number / 100;
    let rem = number % 100;
    if hundreds > 0 {
        if hundreds > 1 {
            push(text, ATTR[hundreds]);
        }
        push(text, "бӀе");
    }
    if rem > 0 {
        if rem < 20 {
            push(text, if attr { ATTR[rem] } else { ABS[rem] });
        } else {
            let twens = rem / 20;
            let units = rem % 20;
            if units == 0 {
                push(
                    text,
                    if attr {
                        TWENTIES_ATTR[twens]
                    } else {
                        TWENTIES_ABS[twens]
                    },
                );
            } else {
                push(text, TWENTIES_ATTR[twens]);
                push(text, if attr { ATTR[units] } else { ABS[units] });
            }
        }
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number >= LIMIT {
        return Some("NOT IMPLEMENTED".to_owned());
    }
    if number == 0 {
        return Some("ноль".to_owned());
    }
    let mut text = String::with_capacity(128);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if position == 0 {
            push_under_1000(&mut text, group, false);
        } else if position == 1 {
            if group > 1 {
                push_under_1000(&mut text, group, true);
            }
            push(&mut text, "эзар");
        } else {
            push_under_1000(&mut text, group, true);
            push(&mut text, ILLIONS.get(position - 2)?);
        }
    }
    Some(text)
}
