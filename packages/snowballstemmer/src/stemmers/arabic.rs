//! Translated from `arabic_stemmer.py` by `generate/translate.py`. Do not edit.
#![allow(
    clippy::all,
    non_snake_case,
    unreachable_code,
    unused_assignments,
    unused_labels
)]
#![allow(unused_mut, unused_parens, unused_variables)]

use crate::among::Among;
use crate::machine::{Machine, Step};
use crate::slices::pick;

const A_0: &[Among] = &[
    Among::new("ـ", 1, -1, 1),
    Among::new("\u{64b}", 1, -1, 1),
    Among::new("\u{64c}", 1, -1, 1),
    Among::new("\u{64d}", 1, -1, 1),
    Among::new("\u{64e}", 1, -1, 1),
    Among::new("\u{64f}", 1, -1, 1),
    Among::new("\u{650}", 1, -1, 1),
    Among::new("\u{651}", 1, -1, 1),
    Among::new("\u{652}", 1, -1, 1),
    Among::new("٠", 1, -1, 2),
    Among::new("١", 1, -1, 3),
    Among::new("٢", 1, -1, 4),
    Among::new("٣", 1, -1, 5),
    Among::new("٤", 1, -1, 6),
    Among::new("٥", 1, -1, 7),
    Among::new("٦", 1, -1, 8),
    Among::new("٧", 1, -1, 9),
    Among::new("٨", 1, -1, 10),
    Among::new("٩", 1, -1, 11),
    Among::new("ﺀ", 1, -1, 12),
    Among::new("ﺁ", 1, -1, 16),
    Among::new("ﺂ", 1, -1, 16),
    Among::new("ﺃ", 1, -1, 13),
    Among::new("ﺄ", 1, -1, 13),
    Among::new("ﺅ", 1, -1, 17),
    Among::new("ﺆ", 1, -1, 17),
    Among::new("ﺇ", 1, -1, 14),
    Among::new("ﺈ", 1, -1, 14),
    Among::new("ﺉ", 1, -1, 15),
    Among::new("ﺊ", 1, -1, 15),
    Among::new("ﺋ", 1, -1, 15),
    Among::new("ﺌ", 1, -1, 15),
    Among::new("ﺍ", 1, -1, 18),
    Among::new("ﺎ", 1, -1, 18),
    Among::new("ﺏ", 1, -1, 19),
    Among::new("ﺐ", 1, -1, 19),
    Among::new("ﺑ", 1, -1, 19),
    Among::new("ﺒ", 1, -1, 19),
    Among::new("ﺓ", 1, -1, 20),
    Among::new("ﺔ", 1, -1, 20),
    Among::new("ﺕ", 1, -1, 21),
    Among::new("ﺖ", 1, -1, 21),
    Among::new("ﺗ", 1, -1, 21),
    Among::new("ﺘ", 1, -1, 21),
    Among::new("ﺙ", 1, -1, 22),
    Among::new("ﺚ", 1, -1, 22),
    Among::new("ﺛ", 1, -1, 22),
    Among::new("ﺜ", 1, -1, 22),
    Among::new("ﺝ", 1, -1, 23),
    Among::new("ﺞ", 1, -1, 23),
    Among::new("ﺟ", 1, -1, 23),
    Among::new("ﺠ", 1, -1, 23),
    Among::new("ﺡ", 1, -1, 24),
    Among::new("ﺢ", 1, -1, 24),
    Among::new("ﺣ", 1, -1, 24),
    Among::new("ﺤ", 1, -1, 24),
    Among::new("ﺥ", 1, -1, 25),
    Among::new("ﺦ", 1, -1, 25),
    Among::new("ﺧ", 1, -1, 25),
    Among::new("ﺨ", 1, -1, 25),
    Among::new("ﺩ", 1, -1, 26),
    Among::new("ﺪ", 1, -1, 26),
    Among::new("ﺫ", 1, -1, 27),
    Among::new("ﺬ", 1, -1, 27),
    Among::new("ﺭ", 1, -1, 28),
    Among::new("ﺮ", 1, -1, 28),
    Among::new("ﺯ", 1, -1, 29),
    Among::new("ﺰ", 1, -1, 29),
    Among::new("ﺱ", 1, -1, 30),
    Among::new("ﺲ", 1, -1, 30),
    Among::new("ﺳ", 1, -1, 30),
    Among::new("ﺴ", 1, -1, 30),
    Among::new("ﺵ", 1, -1, 31),
    Among::new("ﺶ", 1, -1, 31),
    Among::new("ﺷ", 1, -1, 31),
    Among::new("ﺸ", 1, -1, 31),
    Among::new("ﺹ", 1, -1, 32),
    Among::new("ﺺ", 1, -1, 32),
    Among::new("ﺻ", 1, -1, 32),
    Among::new("ﺼ", 1, -1, 32),
    Among::new("ﺽ", 1, -1, 33),
    Among::new("ﺾ", 1, -1, 33),
    Among::new("ﺿ", 1, -1, 33),
    Among::new("ﻀ", 1, -1, 33),
    Among::new("ﻁ", 1, -1, 34),
    Among::new("ﻂ", 1, -1, 34),
    Among::new("ﻃ", 1, -1, 34),
    Among::new("ﻄ", 1, -1, 34),
    Among::new("ﻅ", 1, -1, 35),
    Among::new("ﻆ", 1, -1, 35),
    Among::new("ﻇ", 1, -1, 35),
    Among::new("ﻈ", 1, -1, 35),
    Among::new("ﻉ", 1, -1, 36),
    Among::new("ﻊ", 1, -1, 36),
    Among::new("ﻋ", 1, -1, 36),
    Among::new("ﻌ", 1, -1, 36),
    Among::new("ﻍ", 1, -1, 37),
    Among::new("ﻎ", 1, -1, 37),
    Among::new("ﻏ", 1, -1, 37),
    Among::new("ﻐ", 1, -1, 37),
    Among::new("ﻑ", 1, -1, 38),
    Among::new("ﻒ", 1, -1, 38),
    Among::new("ﻓ", 1, -1, 38),
    Among::new("ﻔ", 1, -1, 38),
    Among::new("ﻕ", 1, -1, 39),
    Among::new("ﻖ", 1, -1, 39),
    Among::new("ﻗ", 1, -1, 39),
    Among::new("ﻘ", 1, -1, 39),
    Among::new("ﻙ", 1, -1, 40),
    Among::new("ﻚ", 1, -1, 40),
    Among::new("ﻛ", 1, -1, 40),
    Among::new("ﻜ", 1, -1, 40),
    Among::new("ﻝ", 1, -1, 41),
    Among::new("ﻞ", 1, -1, 41),
    Among::new("ﻟ", 1, -1, 41),
    Among::new("ﻠ", 1, -1, 41),
    Among::new("ﻡ", 1, -1, 42),
    Among::new("ﻢ", 1, -1, 42),
    Among::new("ﻣ", 1, -1, 42),
    Among::new("ﻤ", 1, -1, 42),
    Among::new("ﻥ", 1, -1, 43),
    Among::new("ﻦ", 1, -1, 43),
    Among::new("ﻧ", 1, -1, 43),
    Among::new("ﻨ", 1, -1, 43),
    Among::new("ﻩ", 1, -1, 44),
    Among::new("ﻪ", 1, -1, 44),
    Among::new("ﻫ", 1, -1, 44),
    Among::new("ﻬ", 1, -1, 44),
    Among::new("ﻭ", 1, -1, 45),
    Among::new("ﻮ", 1, -1, 45),
    Among::new("ﻯ", 1, -1, 46),
    Among::new("ﻰ", 1, -1, 46),
    Among::new("ﻱ", 1, -1, 47),
    Among::new("ﻲ", 1, -1, 47),
    Among::new("ﻳ", 1, -1, 47),
    Among::new("ﻴ", 1, -1, 47),
    Among::new("ﻵ", 1, -1, 51),
    Among::new("ﻶ", 1, -1, 51),
    Among::new("ﻷ", 1, -1, 49),
    Among::new("ﻸ", 1, -1, 49),
    Among::new("ﻹ", 1, -1, 50),
    Among::new("ﻺ", 1, -1, 50),
    Among::new("ﻻ", 1, -1, 48),
    Among::new("ﻼ", 1, -1, 48),
];

const AS_0: &[&str] = &[
    "", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "ء", "أ", "إ", "ئ", "آ", "ؤ", "ا", "ب",
    "ة", "ت", "ث", "ج", "ح", "خ", "د", "ذ", "ر", "ز", "س", "ش", "ص", "ض", "ط", "ظ", "ع", "غ", "ف",
    "ق", "ك", "ل", "م", "ن", "ه", "و", "ى", "ي", "لا", "لأ", "لإ", "لآ",
];

const A_1: &[Among] = &[
    Among::new("آ", 1, -1, 1),
    Among::new("أ", 1, -1, 1),
    Among::new("ؤ", 1, -1, 1),
    Among::new("إ", 1, -1, 1),
    Among::new("ئ", 1, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("آ", 1, -1, 1),
    Among::new("أ", 1, -1, 1),
    Among::new("ؤ", 1, -1, 2),
    Among::new("إ", 1, -1, 1),
    Among::new("ئ", 1, -1, 3),
];

const AS_2: &[&str] = &["ا", "و", "ي"];

const A_3: &[Among] = &[
    Among::new("ال", 2, -1, 2),
    Among::new("بال", 3, -1, 1),
    Among::new("كال", 3, -1, 1),
    Among::new("لل", 2, -1, 2),
];

const A_4: &[Among] = &[
    Among::new("أآ", 2, -1, 2),
    Among::new("أأ", 2, -1, 1),
    Among::new("أؤ", 2, -1, 1),
    Among::new("أإ", 2, -1, 4),
    Among::new("أا", 2, -1, 3),
];

const A_5: &[Among] = &[Among::new("ف", 1, -1, 1), Among::new("و", 1, -1, 1)];

const A_6: &[Among] = &[
    Among::new("ال", 2, -1, 2),
    Among::new("بال", 3, -1, 1),
    Among::new("كال", 3, -1, 1),
    Among::new("لل", 2, -1, 2),
];

const A_7: &[Among] = &[
    Among::new("ب", 1, -1, 1),
    Among::new("با", 2, 0, -1),
    Among::new("بب", 2, 0, 2),
    Among::new("كك", 2, -1, 3),
];

const A_8: &[Among] = &[
    Among::new("سأ", 2, -1, 4),
    Among::new("ست", 2, -1, 2),
    Among::new("سن", 2, -1, 3),
    Among::new("سي", 2, -1, 1),
];

const A_9: &[Among] = &[
    Among::new("تست", 3, -1, 1),
    Among::new("نست", 3, -1, 1),
    Among::new("يست", 3, -1, 1),
];

const A_10: &[Among] = &[
    Among::new("كما", 3, -1, 3),
    Among::new("هما", 3, -1, 3),
    Among::new("نا", 2, -1, 2),
    Among::new("ها", 2, -1, 2),
    Among::new("ك", 1, -1, 1),
    Among::new("كم", 2, -1, 2),
    Among::new("هم", 2, -1, 2),
    Among::new("هن", 2, -1, 2),
    Among::new("ه", 1, -1, 1),
    Among::new("ي", 1, -1, 1),
];

const A_11: &[Among] = &[
    Among::new("ا", 1, -1, 1),
    Among::new("و", 1, -1, 1),
    Among::new("ي", 1, -1, 1),
];

const A_12: &[Among] = &[
    Among::new("كما", 3, -1, 3),
    Among::new("هما", 3, -1, 3),
    Among::new("نا", 2, -1, 2),
    Among::new("ها", 2, -1, 2),
    Among::new("ك", 1, -1, 1),
    Among::new("كم", 2, -1, 2),
    Among::new("هم", 2, -1, 2),
    Among::new("كن", 2, -1, 2),
    Among::new("هن", 2, -1, 2),
    Among::new("ه", 1, -1, 1),
    Among::new("كمو", 3, -1, 3),
    Among::new("ني", 2, -1, 2),
];

const A_13: &[Among] = &[
    Among::new("ا", 1, -1, 1),
    Among::new("تا", 2, 0, 2),
    Among::new("تما", 3, 0, 3),
    Among::new("نا", 2, 0, 2),
    Among::new("ت", 1, -1, 1),
    Among::new("ن", 1, -1, 1),
    Among::new("ان", 2, 5, 3),
    Among::new("تن", 2, 5, 2),
    Among::new("ون", 2, 5, 3),
    Among::new("ين", 2, 5, 3),
    Among::new("ي", 1, -1, 1),
];

const A_14: &[Among] = &[Among::new("وا", 2, -1, 1), Among::new("تم", 2, -1, 1)];

const A_15: &[Among] = &[Among::new("و", 1, -1, 1), Among::new("تمو", 3, 0, 2)];

fn r_Suffix_Noun_Step2a(m: &mut Machine) -> Step<bool> {
    m.ket = m.cursor;
    if m.find_among_b(A_11)? == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    if m.len() < 5 {
        return Ok(false);
    }
    m.slice_from("")?;
    return Ok(true);
}

fn r_Suffix_Noun_Step2b(m: &mut Machine) -> Step<bool> {
    m.ket = m.cursor;
    if !m.eq_s_b("ات")? {
        return Ok(false);
    }
    m.bra = m.cursor;
    if m.len() < 5 {
        return Ok(false);
    }
    m.slice_from("")?;
    return Ok(true);
}

fn r_Suffix_Noun_Step2c1(m: &mut Machine) -> Step<bool> {
    m.ket = m.cursor;
    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ت' {
        return Ok(false);
    }
    m.cursor -= 1;
    m.bra = m.cursor;
    if m.len() < 4 {
        return Ok(false);
    }
    m.slice_from("")?;
    return Ok(true);
}

fn r_Suffix_Verb_Step2a(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_13)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    match among_var {
        1 => {
            if m.len() < 4 {
                return Ok(false);
            }
            m.slice_from("")?;
        }
        2 => {
            if m.len() < 5 {
                return Ok(false);
            }
            m.slice_from("")?;
        }
        _ => {
            if m.len() < 6 {
                return Ok(false);
            }
            m.slice_from("")?;
        }
    }
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut B_is_noun: bool;
    let mut B_is_verb: bool;
    let mut B_is_defined: bool;
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    B_is_noun = true;
    B_is_verb = true;
    B_is_defined = false;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        among_var = m.find_among(A_3)?;
        if among_var == 0 {
            break 'lab0_1;
        }
        m.ket = m.cursor;
        if among_var == 1 {
            if m.len() < 5 {
                break 'lab0_1;
            }
            B_is_noun = true;
            B_is_verb = false;
            B_is_defined = true;
        } else {
            if m.len() < 4 {
                break 'lab0_1;
            }
            B_is_noun = true;
            B_is_verb = false;
            B_is_defined = true;
        }
    }
    m.cursor = v_1;
    'lab0_2: {
        v_2 = m.cursor;
        'lab1_3: {
            'repeat4: loop {
                v_3 = m.cursor;
                'lab2_5: {
                    'repeat6: {
                        v_4 = m.cursor;
                        'lab3_7: {
                            m.bra = m.cursor;
                            among_var = m.find_among(A_0)?;
                            if among_var == 0 {
                                break 'lab3_7;
                            }
                            m.ket = m.cursor;
                            m.slice_from(pick(AS_0, among_var - 1)?)?;
                            break 'repeat6;
                        }
                        m.cursor = v_4;
                        if m.cursor >= m.limit {
                            break 'lab2_5;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat4;
                }
                m.cursor = v_3;
                break 'repeat4;
            }
        }
        m.cursor = v_2;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_5 = m.limit - m.cursor;
    'lab0_8: {
        'repeat9: {
            v_6 = m.limit - m.cursor;
            'lab1_10: {
                if !B_is_verb {
                    break 'lab1_10;
                }
                'repeat11: {
                    v_7 = m.limit - m.cursor;
                    'lab2_12: {
                        v_8 = 1;
                        'repeat13: loop {
                            v_9 = m.limit - m.cursor;
                            'lab3_14: {
                                m.ket = m.cursor;
                                among_var = m.find_among_b(A_12)?;
                                if among_var == 0 {
                                    break 'lab3_14;
                                }
                                m.bra = m.cursor;
                                match among_var {
                                    1 => {
                                        if m.len() < 4 {
                                            break 'lab3_14;
                                        }
                                        m.slice_from("")?;
                                    }
                                    2 => {
                                        if m.len() < 5 {
                                            break 'lab3_14;
                                        }
                                        m.slice_from("")?;
                                    }
                                    _ => {
                                        if m.len() < 6 {
                                            break 'lab3_14;
                                        }
                                        m.slice_from("")?;
                                    }
                                }
                                v_8 -= 1;
                                continue 'repeat13;
                            }
                            m.cursor = m.limit - v_9;
                            break 'repeat13;
                        }
                        if v_8 > 0 {
                            break 'lab2_12;
                        }
                        'repeat15: {
                            v_10 = m.limit - m.cursor;
                            'lab3_16: {
                                if !r_Suffix_Verb_Step2a(m)? {
                                    break 'lab3_16;
                                }
                                break 'repeat15;
                            }
                            m.cursor = m.limit - v_10;
                            'lab3_17: {
                                m.ket = m.cursor;
                                among_var = m.find_among_b(A_15)?;
                                if among_var == 0 {
                                    break 'lab3_17;
                                }
                                m.bra = m.cursor;
                                if among_var == 1 {
                                    if m.len() < 4 {
                                        break 'lab3_17;
                                    }
                                    m.slice_from("")?;
                                } else {
                                    if m.len() < 6 {
                                        break 'lab3_17;
                                    }
                                    m.slice_from("")?;
                                }
                                break 'repeat15;
                            }
                            m.cursor = m.limit - v_10;
                            if m.cursor <= m.limit_backward {
                                break 'lab2_12;
                            }
                            m.cursor -= 1;
                        }
                        break 'repeat11;
                    }
                    m.cursor = m.limit - v_7;
                    'lab2_18: {
                        m.ket = m.cursor;
                        if m.find_among_b(A_14)? == 0 {
                            break 'lab2_18;
                        }
                        m.bra = m.cursor;
                        if m.len() < 5 {
                            break 'lab2_18;
                        }
                        m.slice_from("")?;
                        break 'repeat11;
                    }
                    m.cursor = m.limit - v_7;
                    if !r_Suffix_Verb_Step2a(m)? {
                        break 'lab1_10;
                    }
                }
                break 'repeat9;
            }
            m.cursor = m.limit - v_6;
            'lab1_19: {
                if !B_is_noun {
                    break 'lab1_19;
                }
                v_11 = m.limit - m.cursor;
                'lab2_20: {
                    'repeat21: {
                        v_12 = m.limit - m.cursor;
                        'lab3_22: {
                            m.ket = m.cursor;
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ة' {
                                break 'lab3_22;
                            }
                            m.cursor -= 1;
                            m.bra = m.cursor;
                            if m.len() < 4 {
                                break 'lab3_22;
                            }
                            m.slice_from("")?;
                            break 'repeat21;
                        }
                        m.cursor = m.limit - v_12;
                        'lab3_23: {
                            if B_is_defined {
                                break 'lab3_23;
                            }
                            m.ket = m.cursor;
                            among_var = m.find_among_b(A_10)?;
                            if among_var == 0 {
                                break 'lab3_23;
                            }
                            m.bra = m.cursor;
                            match among_var {
                                1 => {
                                    if m.len() < 4 {
                                        break 'lab3_23;
                                    }
                                    m.slice_from("")?;
                                }
                                2 => {
                                    if m.len() < 5 {
                                        break 'lab3_23;
                                    }
                                    m.slice_from("")?;
                                }
                                _ => {
                                    if m.len() < 6 {
                                        break 'lab3_23;
                                    }
                                    m.slice_from("")?;
                                }
                            }
                            'repeat24: {
                                v_13 = m.limit - m.cursor;
                                'lab4_25: {
                                    if !r_Suffix_Noun_Step2a(m)? {
                                        break 'lab4_25;
                                    }
                                    break 'repeat24;
                                }
                                m.cursor = m.limit - v_13;
                                'lab4_26: {
                                    if !r_Suffix_Noun_Step2b(m)? {
                                        break 'lab4_26;
                                    }
                                    break 'repeat24;
                                }
                                m.cursor = m.limit - v_13;
                                'lab4_27: {
                                    if !r_Suffix_Noun_Step2c1(m)? {
                                        break 'lab4_27;
                                    }
                                    break 'repeat24;
                                }
                                m.cursor = m.limit - v_13;
                                if m.cursor <= m.limit_backward {
                                    break 'lab3_23;
                                }
                                m.cursor -= 1;
                            }
                            break 'repeat21;
                        }
                        m.cursor = m.limit - v_12;
                        'lab3_28: {
                            m.ket = m.cursor;
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ن' {
                                break 'lab3_28;
                            }
                            m.cursor -= 1;
                            m.bra = m.cursor;
                            if m.len() < 6 {
                                break 'lab3_28;
                            }
                            m.slice_from("")?;
                            'repeat29: {
                                v_14 = m.limit - m.cursor;
                                'lab4_30: {
                                    if !r_Suffix_Noun_Step2a(m)? {
                                        break 'lab4_30;
                                    }
                                    break 'repeat29;
                                }
                                m.cursor = m.limit - v_14;
                                'lab4_31: {
                                    if !r_Suffix_Noun_Step2b(m)? {
                                        break 'lab4_31;
                                    }
                                    break 'repeat29;
                                }
                                m.cursor = m.limit - v_14;
                                if !r_Suffix_Noun_Step2c1(m)? {
                                    break 'lab3_28;
                                }
                            }
                            break 'repeat21;
                        }
                        m.cursor = m.limit - v_12;
                        'lab3_32: {
                            if B_is_defined {
                                break 'lab3_32;
                            }
                            if !r_Suffix_Noun_Step2a(m)? {
                                break 'lab3_32;
                            }
                            break 'repeat21;
                        }
                        m.cursor = m.limit - v_12;
                        if !r_Suffix_Noun_Step2b(m)? {
                            m.cursor = m.limit - v_11;
                            break 'lab2_20;
                        }
                    }
                }
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ي' {
                    break 'lab1_19;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                if m.len() < 3 {
                    break 'lab1_19;
                }
                m.slice_from("")?;
                break 'repeat9;
            }
            m.cursor = m.limit - v_6;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ى' {
                break 'lab0_8;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            m.slice_from("ي")?;
        }
    }
    m.cursor = m.limit - v_5;
    m.cursor = m.limit_backward;
    v_15 = m.cursor;
    'lab0_33: {
        v_16 = m.cursor;
        'lab1_34: {
            m.bra = m.cursor;
            among_var = m.find_among(A_4)?;
            if among_var == 0 {
                m.cursor = v_16;
                break 'lab1_34;
            }
            m.ket = m.cursor;
            match among_var {
                1 => {
                    if m.len() < 4 {
                        m.cursor = v_16;
                        break 'lab1_34;
                    }
                    m.slice_from("أ")?;
                }
                2 => {
                    if m.len() < 4 {
                        m.cursor = v_16;
                        break 'lab1_34;
                    }
                    m.slice_from("آ")?;
                }
                3 => {
                    if m.len() < 4 {
                        m.cursor = v_16;
                        break 'lab1_34;
                    }
                    m.slice_from("ا")?;
                }
                _ => {
                    if m.len() < 4 {
                        m.cursor = v_16;
                        break 'lab1_34;
                    }
                    m.slice_from("إ")?;
                }
            }
        }
        v_17 = m.cursor;
        'lab1_35: {
            m.bra = m.cursor;
            if m.find_among(A_5)? == 0 {
                m.cursor = v_17;
                break 'lab1_35;
            }
            m.ket = m.cursor;
            if m.len() < 4 {
                m.cursor = v_17;
                break 'lab1_35;
            }
            'lab2_36: {
                if m.cursor == m.limit || m.char_at(m.cursor)? != 'ا' {
                    break 'lab2_36;
                }
                m.cursor += 1;
                m.cursor = v_17;
                break 'lab1_35;
            }
            m.slice_from("")?;
        }
        'repeat37: {
            v_18 = m.cursor;
            'lab1_38: {
                m.bra = m.cursor;
                among_var = m.find_among(A_6)?;
                if among_var == 0 {
                    break 'lab1_38;
                }
                m.ket = m.cursor;
                if among_var == 1 {
                    if m.len() < 6 {
                        break 'lab1_38;
                    }
                    m.slice_from("")?;
                } else {
                    if m.len() < 5 {
                        break 'lab1_38;
                    }
                    m.slice_from("")?;
                }
                break 'repeat37;
            }
            m.cursor = v_18;
            'lab1_39: {
                if !B_is_noun {
                    break 'lab1_39;
                }
                m.bra = m.cursor;
                among_var = m.find_among(A_7)?;
                if among_var == 0 {
                    break 'lab1_39;
                }
                m.ket = m.cursor;
                match among_var {
                    1 => {
                        if m.len() < 4 {
                            break 'lab1_39;
                        }
                        m.slice_from("")?;
                    }
                    2 => {
                        if m.len() < 4 {
                            break 'lab1_39;
                        }
                        m.slice_from("ب")?;
                    }
                    3 => {
                        if m.len() < 4 {
                            break 'lab1_39;
                        }
                        m.slice_from("ك")?;
                    }
                    _ => {}
                }
                break 'repeat37;
            }
            m.cursor = v_18;
            if !B_is_verb {
                break 'lab0_33;
            }
            v_19 = m.cursor;
            'lab1_40: {
                m.bra = m.cursor;
                among_var = m.find_among(A_8)?;
                if among_var == 0 {
                    m.cursor = v_19;
                    break 'lab1_40;
                }
                m.ket = m.cursor;
                match among_var {
                    1 => {
                        if m.len() < 5 {
                            m.cursor = v_19;
                            break 'lab1_40;
                        }
                        m.slice_from("ي")?;
                    }
                    2 => {
                        if m.len() < 5 {
                            m.cursor = v_19;
                            break 'lab1_40;
                        }
                        m.slice_from("ت")?;
                    }
                    3 => {
                        if m.len() < 5 {
                            m.cursor = v_19;
                            break 'lab1_40;
                        }
                        m.slice_from("ن")?;
                    }
                    _ => {
                        if m.len() < 5 {
                            m.cursor = v_19;
                            break 'lab1_40;
                        }
                        m.slice_from("أ")?;
                    }
                }
            }
            m.bra = m.cursor;
            if m.find_among(A_9)? == 0 {
                break 'lab0_33;
            }
            m.ket = m.cursor;
            if m.len() < 5 {
                break 'lab0_33;
            }
            B_is_verb = true;
            B_is_noun = false;
            m.slice_from("است")?;
        }
    }
    m.cursor = v_15;
    'lab0_41: {
        v_20 = m.cursor;
        'lab1_42: {
            m.limit_backward = m.cursor;
            m.cursor = m.limit;
            m.ket = m.cursor;
            if m.find_among_b(A_1)? == 0 {
                break 'lab1_42;
            }
            m.bra = m.cursor;
            m.slice_from("ء")?;
            m.cursor = m.limit_backward;
        }
        m.cursor = v_20;
        v_21 = m.cursor;
        'lab1_43: {
            'repeat44: loop {
                v_22 = m.cursor;
                'lab2_45: {
                    'repeat46: {
                        v_23 = m.cursor;
                        'lab3_47: {
                            m.bra = m.cursor;
                            among_var = m.find_among(A_2)?;
                            if among_var == 0 {
                                break 'lab3_47;
                            }
                            m.ket = m.cursor;
                            m.slice_from(pick(AS_2, among_var - 1)?)?;
                            break 'repeat46;
                        }
                        m.cursor = v_23;
                        if m.cursor >= m.limit {
                            break 'lab2_45;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat44;
                }
                m.cursor = v_22;
                break 'repeat44;
            }
        }
        m.cursor = v_21;
    }
    return Ok(true);
}
