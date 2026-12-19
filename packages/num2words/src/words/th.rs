//! Thai.

const DIGITS: [&str; 10] = [
    "ศูนย์",
    "หนึ่ง",
    "สอง",
    "สาม",
    "สี่",
    "ห้า",
    "หก",
    "เจ็ด",
    "แปด",
    "เก้า",
];
const PLACES: [(usize, &str); 4] = [
    (100_000, "แสน"),
    (10_000, "หมื่น"),
    (1_000, "พัน"),
    (100, "ร้อย"),
];

fn write_group(text: &mut String, group: usize, has_higher: bool) {
    let has_higher_digit = has_higher || group >= 10;
    for (divisor, unit) in PLACES {
        let digit = group / divisor % 10;
        if digit > 0 {
            text.push_str(DIGITS[digit]);
            text.push_str(unit);
        }
    }
    match group / 10 % 10 {
        0 => {}
        1 => text.push_str("สิบ"),
        2 => text.push_str("ยี่สิบ"),
        digit => {
            text.push_str(DIGITS[digit]);
            text.push_str("สิบ");
        }
    }
    match group % 10 {
        0 => {}
        1 if has_higher_digit => text.push_str("เอ็ด"),
        digit => text.push_str(DIGITS[digit]),
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 {
        return None;
    }
    if number == 0 {
        return Some(DIGITS[0].to_owned());
    }
    let mut parts = [0usize; 7];
    let mut count = 0;
    let mut rest = number;
    while rest > 0 && count < parts.len() {
        parts[count] = (rest % 1_000_000) as usize;
        rest /= 1_000_000;
        count += 1;
    }
    let mut text = String::with_capacity(96);
    for index in (0..count).rev() {
        let has_higher = index + 1 < count;
        if has_higher {
            text.push_str("ล้าน");
        }
        write_group(&mut text, parts[index], has_higher);
    }
    Some(text)
}
