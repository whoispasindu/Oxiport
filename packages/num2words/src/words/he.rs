//! Hebrew.

use super::{digits, groups};

const ONES_F: [&str; 10] = [
    "",
    "אחת",
    "שתיים",
    "שלוש",
    "ארבע",
    "חמש",
    "שש",
    "שבע",
    "שמונה",
    "תשע",
];
const ONES_M: [&str; 10] = [
    "",
    "אחד",
    "שניים",
    "שלושה",
    "ארבעה",
    "חמישה",
    "שישה",
    "שבעה",
    "שמונה",
    "תשעה",
];
const ONES_CONSTRUCT: [&str; 10] = [
    "",
    "אחד",
    "שני",
    "שלושת",
    "ארבעת",
    "חמשת",
    "ששת",
    "שבעת",
    "שמונת",
    "תשעת",
];
const TWENTIES: [&str; 10] = [
    "",
    "",
    "עשרים",
    "שלושים",
    "ארבעים",
    "חמישים",
    "שישים",
    "שבעים",
    "שמונים",
    "תשעים",
];
const LARGE: [&str; 20] = [
    "מיליון",
    "מיליארד",
    "טריליון",
    "קוודריליון",
    "קווינטיליון",
    "סקסטיליון",
    "ספטיליון",
    "אוקטיליון",
    "נוניליון",
    "דסיליון",
    "אונדסיליון",
    "דואודסיליון",
    "טרדסיליון",
    "קווטואורדסיליון",
    "קווינדסיליון",
    "סקסדסיליון",
    "ספטנדסיליון",
    "אוקטודסיליון",
    "נובמדסיליון",
    "ויגינטיליון",
];

fn push_prefix(text: &mut String, and: bool) {
    if !text.is_empty() {
        text.push(' ');
    }
    if and {
        text.push('ו');
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant > 1 {
        return None;
    }
    if number == 0 {
        return Some("אפס".to_owned());
    }
    let mut text = String::with_capacity(128);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if position > 0 && group <= 10 {
            let and = !text.is_empty();
            push_prefix(&mut text, and);
            if position == 1 {
                match group {
                    1 => text.push_str("אלף"),
                    2 => text.push_str("אלפיים"),
                    10 => text.push_str("עשרת אלפים"),
                    _ => {
                        text.push_str(ONES_CONSTRUCT[group]);
                        text.push_str(" אלפים");
                    }
                }
            } else {
                let large = LARGE.get(position - 2)?;
                match group {
                    1 => text.push_str(large),
                    2 => {
                        text.push_str("שני ");
                        text.push_str(large);
                    }
                    10 => {
                        text.push_str("עשרה ");
                        text.push_str(large);
                    }
                    _ => {
                        text.push_str(ONES_M[group]);
                        text.push(' ');
                        text.push_str(large);
                    }
                }
            }
            continue;
        }

        let (hundreds, tens, ones) = digits(group);
        let has_h = hundreds > 0;
        let has_t = tens > 1;
        let has_u = tens == 1 || ones > 0;
        let count = usize::from(has_h) + usize::from(has_t) + usize::from(has_u);
        let and = !text.is_empty() || count > 1;

        if has_h {
            push_prefix(&mut text, !has_t && !has_u && and);
            match hundreds {
                1 => text.push_str("מאה"),
                2 => text.push_str("מאתיים"),
                _ => {
                    text.push_str(ONES_F[hundreds]);
                    text.push_str(" מאות");
                }
            }
        }
        if has_t {
            push_prefix(&mut text, !has_u && and);
            text.push_str(TWENTIES[tens]);
        }
        if has_u {
            let male = variant == 1 || position > 0;
            push_prefix(&mut text, and);
            if tens == 1 {
                match ones {
                    0 => text.push_str(if male { "עשרה" } else { "עשר" }),
                    2 => text.push_str(if male {
                        "שנים עשר"
                    } else {
                        "שתים עשרה"
                    }),
                    _ => {
                        if male {
                            text.push_str(ONES_M[ones]);
                            text.push_str(" עשר");
                        } else {
                            text.push_str(ONES_F[ones]);
                            text.push_str(" עשרה");
                        }
                    }
                }
            } else {
                text.push_str(if male { ONES_M[ones] } else { ONES_F[ones] });
            }
        }
        if position == 1 {
            text.push_str(" אלף");
        } else if position >= 2 {
            text.push(' ');
            text.push_str(LARGE.get(position - 2)?);
        }
    }
    Some(text)
}
