//! Indonesian.

use super::{digits, groups, push};

const MAXVAL: u128 = 10u128.pow(36);
const BASE: [&str; 10] = [
    "", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan",
];
const SCALES: [&str; 12] = [
    "",
    "ribu",
    "juta",
    "miliar",
    "triliun",
    "kuadriliun",
    "kuantiliun",
    "sekstiliun",
    "septiliun",
    "oktiliun",
    "noniliun",
    "desiliun",
];

fn push_group(text: &mut String, group: usize) {
    let (hundreds, tens, ones) = digits(group);
    if hundreds == 1 {
        push(text, "seratus");
    } else if hundreds > 1 {
        push(text, BASE[hundreds]);
        push(text, "ratus");
    }
    match tens {
        0 => {
            if ones > 0 {
                push(text, BASE[ones]);
            }
        }
        1 => match ones {
            0 => push(text, "sepuluh"),
            1 => push(text, "sebelas"),
            _ => {
                push(text, BASE[ones]);
                push(text, "belas");
            }
        },
        _ => {
            push(text, BASE[tens]);
            push(text, "puluh");
            if ones > 0 {
                push(text, BASE[ones]);
            }
        }
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 || number >= MAXVAL {
        return None;
    }
    if number == 0 {
        return Some("nol".to_owned());
    }
    let mut text = String::with_capacity(96);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if position == 1 && group == 1 && number < 1_000_000 {
            push(&mut text, "seribu");
            continue;
        }
        push_group(&mut text, group);
        if position > 0 {
            push(&mut text, SCALES.get(position)?);
        }
    }
    Some(text)
}
