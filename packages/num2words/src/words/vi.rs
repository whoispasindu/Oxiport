//! Vietnamese.

use super::{digits, groups, push};

const MAX_FLOAT_U128: u128 = u128::MAX - (1 << 74);
const TO_19: [&str; 20] = [
    "không",
    "một",
    "hai",
    "ba",
    "bốn",
    "năm",
    "sáu",
    "bảy",
    "tám",
    "chín",
    "mười",
    "mười một",
    "mười hai",
    "mười ba",
    "mười bốn",
    "mười lăm",
    "mười sáu",
    "mười bảy",
    "mười tám",
    "mười chín",
];
const TENS: [&str; 10] = [
    "",
    "",
    "hai mươi",
    "ba mươi",
    "bốn mươi",
    "năm mươi",
    "sáu mươi",
    "bảy mươi",
    "tám mươi",
    "chín mươi",
];
const SCALES: [&str; 13] = [
    "",
    "nghìn",
    "triệu",
    "tỷ",
    "nghìn tỷ",
    "trăm nghìn tỷ",
    "Quintillion",
    "Sextillion",
    "Septillion",
    "Octillion",
    "Nonillion",
    "Decillion",
    "Undecillion",
];

fn push_group(text: &mut String, group: usize) {
    let (hundreds, tens, ones) = digits(group);
    if hundreds > 0 {
        push(text, TO_19[hundreds]);
        push(text, "trăm");
    }
    let rem = group % 100;
    if rem == 0 {
        return;
    }
    if rem < 10 && hundreds > 0 {
        push(text, "lẻ");
    }
    if rem < 20 {
        push(text, TO_19[rem]);
    } else {
        push(text, TENS[tens]);
        match ones {
            0 => {}
            1 => push(text, "mốt"),
            5 => push(text, "lăm"),
            _ => push(text, TO_19[ones]),
        }
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 || number > MAX_FLOAT_U128 {
        return None;
    }
    let number = (number as f64) as u128;
    if number == 0 {
        return Some(TO_19[0].to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if position == 0 && group < 100 && !text.is_empty() {
            push(&mut text, "lẻ");
        }
        push_group(&mut text, group);
        if position > 0 {
            push(&mut text, SCALES.get(position)?);
        }
    }
    Some(text)
}
