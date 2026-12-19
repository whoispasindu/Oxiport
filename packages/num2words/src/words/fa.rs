//! Persian.

use super::{digits, groups};

const LIMIT: u128 = 10u128.pow(18);
const SEPARATOR: &str = " و ";

const ONES: [&str; 20] = [
    "",
    "یک",
    "دو",
    "سه",
    "چهار",
    "پنج",
    "شش",
    "هفت",
    "هشت",
    "نه",
    "ده",
    "یازده",
    "دوازده",
    "سیزده",
    "چهارده",
    "پانزده",
    "شانزده",
    "هفده",
    "هجده",
    "نوزده",
];
const TENS: [&str; 10] = [
    "",
    "ده",
    "بیست",
    "سی",
    "چهل",
    "پنجاه",
    "شصت",
    "هفتاد",
    "هشتاد",
    "نود",
];
const HUNDREDS: [&str; 10] = [
    "",
    "صد",
    "دویست",
    "سیصد",
    "چهارصد",
    "پانصد",
    "ششصد",
    "هفتصد",
    "هشتصد",
    "نهصد",
];
const BIG: [&str; 6] = ["", " هزار", " میلیون", " میلیارد", " تریلیون", " تریلیارد"];

fn push_cardinal3(text: &mut String, group: usize) {
    let (hundreds, tens, ones) = digits(group);
    let rem = group % 100;
    if hundreds > 0 {
        text.push_str(HUNDREDS[hundreds]);
        if rem > 0 {
            text.push_str(SEPARATOR);
        }
    }
    if rem > 0 {
        if rem <= 19 {
            text.push_str(ONES[rem]);
        } else {
            text.push_str(TENS[tens]);
            if ones > 0 {
                text.push_str(SEPARATOR);
                text.push_str(ONES[ones]);
            }
        }
    }
}

/// Returns `None` for 0, where the original does not change the `precision` of the converter.
pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 || number == 0 {
        return None;
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number % LIMIT) {
        if group == 0 {
            continue;
        }
        if !text.is_empty() {
            text.push_str(SEPARATOR);
        }
        if position == 1 && group == 1 {
            text.push_str("هزار");
        } else {
            push_cardinal3(&mut text, group);
            text.push_str(BIG.get(position)?);
        }
    }
    Some(text)
}
