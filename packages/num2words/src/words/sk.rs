//! Slovak.

use super::{digits, groups};

const ONES: [&str; 10] = [
    "", "jeden", "dva", "tri", "štyri", "päť", "šesť", "sedem", "osem", "deväť",
];
const TEENS: [&str; 10] = [
    "desať",
    "jedenásť",
    "dvanásť",
    "trinásť",
    "štrnásť",
    "pätnásť",
    "šestnásť",
    "sedemnásť",
    "osemnásť",
    "devätnásť",
];
const TENS: [&str; 10] = [
    "",
    "",
    "dvadsať",
    "tridsať",
    "štyridsať",
    "päťdesiat",
    "šesťdesiat",
    "sedemdesiat",
    "osemdesiat",
    "deväťdesiat",
];
const HUNDREDS: [&str; 10] = [
    "",
    "sto",
    "dvesto",
    "tristo",
    "štyristo",
    "päťsto",
    "šesťsto",
    "sedemsto",
    "osemsto",
    "deväťsto",
];
const THOUSANDS: [[&str; 3]; 11] = [
    ["", "", ""],
    ["tisíc", "tisíc", "tisíc"],
    ["milión", "milióny", "miliónov"],
    ["miliarda", "miliardy", "miliárd"],
    ["bilión", "bilióny", "biliónov"],
    ["biliarda", "biliardy", "biliárd"],
    ["trilión", "trilióny", "triliónov"],
    ["triliarda", "triliardy", "triliárd"],
    ["kvadrilión", "kvadrilióny", "kvadriliónov"],
    ["kvadriliarda", "kvadriliardy", "kvadriliárd"],
    ["kvintilión", "kvintillióny", "kvintiliónov"],
];

fn plural_form(number: usize) -> usize {
    if number == 1 {
        0
    } else if (1..5).contains(&number) {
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
    let mut last_position = 0;
    for (position, group) in groups(number) {
        if group != 0 {
            last_position = position;
        }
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
        if !text.is_empty() && position != last_position {
            text.push(' ');
        }
        let (hundreds, tens, ones) = digits(group);
        if hundreds > 0 {
            text.push_str(HUNDREDS[hundreds]);
        }
        if tens > 1 {
            text.push_str(TENS[tens]);
        }
        if tens == 1 {
            text.push_str(TEENS[ones]);
        } else if ones > 0 && !(position > 0 && group == 1) {
            if tens == 0 && hundreds == 0 && ones == 2 && position % 2 == 1 {
                text.push_str("dve");
            } else {
                text.push_str(ONES[ones]);
            }
        }
        if position > 1 && group != 1 {
            text.push(' ');
        }
        if let Some(word) = scale {
            text.push_str(word);
        }
    }
    Some(text)
}
