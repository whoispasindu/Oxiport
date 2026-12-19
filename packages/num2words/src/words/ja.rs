//! Japanese.

const KANJI_DIGITS: [&str; 10] = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const KANJI_SCALES: [&str; 10] = ["", "万", "億", "兆", "京", "垓", "秭", "穣", "溝", "澗"];
const READING_DIGITS: [&str; 10] = [
    "",
    "いち",
    "に",
    "さん",
    "よん",
    "ご",
    "ろく",
    "なな",
    "はち",
    "きゅう",
];
const READING_SCALES: [&str; 10] = [
    "",
    "まん",
    "おく",
    "ちょう",
    "けい",
    "がい",
    "し",
    "じょう",
    "こう",
    "かん",
];

fn write_kanji_group(text: &mut String, group: usize) {
    match group / 1000 {
        0 => {}
        1 => text.push('千'),
        d => {
            text.push_str(KANJI_DIGITS[d]);
            text.push('千');
        }
    }
    match group / 100 % 10 {
        0 => {}
        1 => text.push('百'),
        d => {
            text.push_str(KANJI_DIGITS[d]);
            text.push('百');
        }
    }
    match group / 10 % 10 {
        0 => {}
        1 => text.push('十'),
        d => {
            text.push_str(KANJI_DIGITS[d]);
            text.push('十');
        }
    }
    let ones = group % 10;
    if ones > 0 {
        text.push_str(KANJI_DIGITS[ones]);
    }
}

fn write_reading_group(text: &mut String, group: usize) {
    match group / 1000 {
        0 => {}
        1 => text.push_str("せん"),
        3 => text.push_str("さんぜん"),
        8 => text.push_str("はっせん"),
        d => {
            text.push_str(READING_DIGITS[d]);
            text.push_str("せん");
        }
    }
    match group / 100 % 10 {
        0 => {}
        1 => text.push_str("ひゃく"),
        3 => text.push_str("さんびゃく"),
        6 => text.push_str("ろっぴゃく"),
        8 => text.push_str("はっぴゃく"),
        d => {
            text.push_str(READING_DIGITS[d]);
            text.push_str("ひゃく");
        }
    }
    match group / 10 % 10 {
        0 => {}
        1 => text.push_str("じゅう"),
        d => {
            text.push_str(READING_DIGITS[d]);
            text.push_str("じゅう");
        }
    }
    let ones = group % 10;
    if ones > 0 {
        text.push_str(READING_DIGITS[ones]);
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    let reading = match variant {
        0 => false,
        1 => true,
        _ => return None,
    };
    if number == 0 {
        return Some(if reading { "ゼロ" } else { "零" }.to_owned());
    }
    let mut parts = [0usize; 10];
    let mut count = 0;
    let mut rest = number;
    while rest > 0 && count < parts.len() {
        parts[count] = (rest % 10_000) as usize;
        rest /= 10_000;
        count += 1;
    }
    let mut text = String::with_capacity(96);
    for position in (0..count).rev() {
        let group = parts[position];
        if group == 0 {
            continue;
        }
        if reading {
            let prefix = match (position, group) {
                (3 | 4, 1) => Some("いっ"),
                (4, 6) => Some("ろっ"),
                (3 | 4, 8) => Some("はっ"),
                (3 | 4, 10) => Some("じゅっ"),
                (4, 100) => Some("ひゃっ"),
                _ => None,
            };
            if let Some(word) = prefix {
                text.push_str(word);
            } else {
                write_reading_group(&mut text, group);
            }
            if position > 0 {
                text.push_str(READING_SCALES.get(position)?);
            }
        } else {
            write_kanji_group(&mut text, group);
            if position > 0 {
                text.push_str(KANJI_SCALES.get(position)?);
            }
        }
    }
    Some(text)
}
