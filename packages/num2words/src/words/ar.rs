//! Arabic.

use super::groups;

const MAX: u128 = 10_000_000_000_000_000_000_000_000_000;

const ONES: [&str; 20] = [
    "",
    "واحد",
    "اثنان",
    "ثلاثة",
    "أربعة",
    "خمسة",
    "ستة",
    "سبعة",
    "ثمانية",
    "تسعة",
    "عشرة",
    "أحد عشر",
    "اثنا عشر",
    "ثلاثة عشر",
    "أربعة عشر",
    "خمسة عشر",
    "ستة عشر",
    "سبعة عشر",
    "ثمانية عشر",
    "تسعة عشر",
];
const TENS: [&str; 8] = [
    "عشرون",
    "ثلاثون",
    "أربعون",
    "خمسون",
    "ستون",
    "سبعون",
    "ثمانون",
    "تسعون",
];
const HUNDREDS: [&str; 10] = [
    "",
    "مائة",
    "مئتان",
    "ثلاثمائة",
    "أربعمائة",
    "خمسمائة",
    "ستمائة",
    "سبعمائة",
    "ثمانمائة",
    "تسعمائة",
];
const APPENDED_TWOS: [&str; 10] = [
    "مئتا",
    "ألفا",
    "مليونا",
    "مليارا",
    "تريليونا",
    "كوادريليونا",
    "كوينتليونا",
    "سكستيليونا",
    "سبتيليونا",
    "أوكتيليونا ",
];
const TWOS: [&str; 10] = [
    "مئتان",
    "ألفان",
    "مليونان",
    "ملياران",
    "تريليونان",
    "كوادريليونان",
    "كوينتليونان",
    "سكستيليونان",
    "سبتيليونان",
    "أوكتيليونان ",
];
const GROUPS: [&str; 10] = [
    "مائة",
    "ألف",
    "مليون",
    "مليار",
    "تريليون",
    "كوادريليون",
    "كوينتليون",
    "سكستيليون",
    "سبتيليون",
    "أوكتيليون",
];
const APPENDED_GROUPS: [&str; 10] = [
    "",
    "ألفاً",
    "مليوناً",
    "ملياراً",
    "تريليوناً",
    "كوادريليوناً",
    "كوينتليوناً",
    "سكستيليوناً",
    "سبتيليوناً",
    "أوكتيليوناً",
];
const PLURAL_GROUPS: [&str; 10] = [
    "",
    "آلاف",
    "ملايين",
    "مليارات",
    "تريليونات",
    "كوادريليونات",
    "كوينتليونات",
    "سكستيليونات",
    "سبتيليونات",
    "أوكتيليونات",
];

fn push_group(text: &mut String, number: u128, position: usize, group: usize) -> Option<()> {
    let hundreds = group / 100;
    let tens = group % 100;
    if hundreds > 0 {
        if tens == 0 && hundreds == 2 {
            text.push_str(APPENDED_TWOS[0]);
        } else {
            text.push_str(HUNDREDS[hundreds]);
            if tens != 0 {
                text.push_str(" و ");
            }
        }
    }
    if tens > 0 {
        if tens < 20 {
            if tens == 2 && hundreds == 0 && position > 0 {
                let word = if number == 2 * 1000_u128.pow(position as u32) {
                    APPENDED_TWOS.get(position)?
                } else {
                    TWOS.get(position)?
                };
                text.push_str(word);
            } else if tens == 1 && position > 0 {
                text.push_str(GROUPS.get(position)?);
            } else {
                text.push_str(ONES[tens]);
            }
        } else {
            let ones = tens % 10;
            if ones > 0 {
                text.push_str(ONES[ones]);
                text.push_str(" و ");
            }
            text.push_str(TENS[tens / 10 - 2]);
        }
    }
    Some(())
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant != 0 || number >= MAX {
        return None;
    }
    if number == 0 {
        return Some("صفر".to_owned());
    }
    let mut text = String::with_capacity(128);
    for (position, group) in groups(number) {
        if group == 0 {
            continue;
        }
        if !text.is_empty() {
            text.push_str(" و ");
        }
        push_group(&mut text, number, position, group)?;
        if position > 0 && group != 1 && group != 2 {
            text.push(' ');
            let has_lower = !number.is_multiple_of(1000_u128.pow(position as u32));
            let scale = if (3..=10).contains(&group) {
                PLURAL_GROUPS.get(position)?
            } else if has_lower && group % 100 != 1 {
                APPENDED_GROUPS.get(position)?
            } else {
                GROUPS.get(position)?
            };
            text.push_str(scale);
        }
    }
    text.truncate(text.trim_end().len());
    Some(text)
}
