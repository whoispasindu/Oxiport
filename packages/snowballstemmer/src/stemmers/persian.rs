//! Translated from `persian_stemmer.py` by `generate/translate.py`. Do not edit.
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
    Among::new("", 0, -1, 7),
    Among::new(" ", 1, 0, 6),
    Among::new("أ", 1, 0, 4),
    Among::new("ؤ", 1, 0, 5),
    Among::new("إ", 1, 0, 4),
    Among::new("ئ", 1, 0, 2),
    Among::new("ة", 1, 0, 3),
    Among::new("ك", 1, 0, 1),
    Among::new("ي", 1, 0, 2),
    Among::new("ہ", 1, 0, 3),
    Among::new("\u{200d}", 1, 0, 6),
];

const A_1: &[Among] = &[
    Among::new("می\u{200c}", 3, -1, 2),
    Among::new("نمی\u{200c}", 4, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("ستان", 4, -1, -1),
    Among::new("ران", 3, -1, -1),
    Among::new("سان", 3, -1, -1),
    Among::new("وان", 3, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("آذربایجان", 9, -1, 1),
    Among::new("همدان", 5, -1, 1),
    Among::new("خاندان", 6, -1, 1),
    Among::new("زندان", 5, -1, 1),
    Among::new("میزان", 5, -1, 1),
    Among::new("درخشان", 6, -1, 1),
    Among::new("آتشفشان", 7, -1, 1),
    Among::new("نشان", 4, -1, 1),
    Among::new("کهکشان", 6, -1, 1),
    Among::new("ایشان", 5, -1, 1),
    Among::new("پریشان", 6, -1, 1),
    Among::new("سلطان", 5, -1, 1),
    Among::new("گیلان", 5, -1, 1),
    Among::new("ساختمان", 7, -1, 1),
    Among::new("رمان", 4, -1, 1),
    Among::new("درمان", 5, 14, 1),
    Among::new("قهرمان", 6, 14, 1),
    Among::new("کرمان", 5, 14, 1),
    Among::new("سازمان", 6, -1, 1),
    Among::new("همزمان", 6, -1, 1),
    Among::new("آسمان", 5, -1, 1),
    Among::new("آلمان", 5, -1, 1),
    Among::new("مسلمان", 6, -1, 1),
    Among::new("ایمان", 5, -1, 1),
    Among::new("سلیمان", 6, -1, 1),
    Among::new("پیمان", 5, -1, 1),
    Among::new("لبنان", 5, -1, 1),
    Among::new("یونان", 5, -1, 1),
    Among::new("اصفهان", 6, -1, 1),
    Among::new("امکان", 5, -1, 1),
    Among::new("پایان", 5, -1, 1),
    Among::new("بیان", 4, -1, 1),
    Among::new("جریان", 5, -1, 1),
];

const A_4: &[Among] = &[
    Among::new("اساتید", 6, -1, 2),
    Among::new("اخبار", 5, -1, 1),
];

const AS_4: &[&str] = &["خبر", "استاد"];

const A_5: &[Among] = &[
    Among::new("ها", 2, -1, 1),
    Among::new("ات", 2, -1, 1),
    Among::new("یت", 2, -1, 1),
    Among::new("مند", 3, -1, 1),
    Among::new("وار", 3, -1, 1),
    Among::new("گار", 3, -1, 1),
    Among::new("تر", 2, -1, 2),
    Among::new("اش", 2, -1, 1),
    Among::new("ام", 2, -1, 1),
    Among::new("ان", 2, -1, 1),
    Among::new("بان", 3, 9, 1),
    Among::new("گان", 3, 9, 1),
    Among::new("یان", 3, 9, 1),
    Among::new("ین", 2, -1, 1),
    Among::new("ترین", 4, 13, 1),
    Among::new("گاه", 3, -1, 1),
    Among::new("انه", 3, -1, 1),
    Among::new("ناک", 3, -1, 1),
    Among::new("های", 3, -1, 1),
    Among::new("انی", 3, -1, 1),
    Among::new("گی", 2, -1, 1),
    Among::new("یی", 2, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("است", 3, -1, 1),
    Among::new("اند", 3, -1, 1),
    Among::new("ید", 2, -1, 1),
    Among::new("اید", 3, 2, 1),
    Among::new("اس", 2, -1, 1),
    Among::new("یم", 2, -1, 1),
    Among::new("ایم", 3, 5, 1),
    Among::new("ای", 2, -1, 1),
];

const A_7: &[Among] = &[
    Among::new("د", 1, -1, 1),
    Among::new("اند", 3, 0, 1),
    Among::new("رفتاند", 6, 1, 2),
    Among::new("ید", 2, 0, 1),
    Among::new("رفتید", 5, 3, 2),
    Among::new("م", 1, -1, 1),
    Among::new("ام", 2, 5, 1),
    Among::new("رفتم", 4, 5, 2),
    Among::new("یم", 2, 5, 1),
    Among::new("رفتیم", 5, 8, 2),
    Among::new("ان", 2, -1, 3),
    Among::new("ته", 2, -1, 5),
    Among::new("ده", 2, -1, 4),
    Among::new("نده", 3, 12, 3),
    Among::new("رفتی", 4, -1, 2),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut B_saw_present_prefix: bool;
    let mut v_1: isize;
    let mut v_2: isize;
    let mut among_var: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut I_p1: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut B_remove_verb_person_endings: bool;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    B_saw_present_prefix = false;
    v_1 = m.cursor;
    'lab0_1: {
        'repeat2: loop {
            v_2 = m.cursor;
            'lab1_3: {
                m.bra = m.cursor;
                among_var = m.find_among(A_0)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("ک")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("ی")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("ه")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("ا")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("و")?;
                                } else {
                                    if among_var == 6 {
                                        m.slice_from("")?;
                                    } else {
                                        if m.cursor >= m.limit {
                                            break 'lab1_3;
                                        }
                                        m.cursor += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'repeat2;
            }
            m.cursor = v_2;
            break 'repeat2;
        }
    }
    m.cursor = v_1;
    v_3 = m.cursor;
    'lab0_4: {
        m.bra = m.cursor;
        among_var = m.find_among(A_1)?;
        if among_var == 0 {
            break 'lab0_4;
        }
        m.ket = m.cursor;
        if among_var == 1 {
            if m.cursor + 2 > m.limit {
                break 'lab0_4;
            }
            m.cursor += 2;
            B_saw_present_prefix = true;
        } else {
            if m.cursor + 2 > m.limit {
                break 'lab0_4;
            }
            m.cursor += 2;
            m.slice_from("")?;
            B_saw_present_prefix = true;
        }
    }
    m.cursor = v_3;
    v_4 = m.cursor;
    'lab0_5: {
        'repeat6: loop {
            v_5 = m.cursor;
            'lab1_7: {
                'repeat8: loop {
                    v_6 = m.cursor;
                    'lab2_9: {
                        m.bra = m.cursor;
                        if m.cursor == m.limit || m.char_at(m.cursor)? != '\u{200c}' {
                            break 'lab2_9;
                        }
                        m.cursor += 1;
                        m.ket = m.cursor;
                        m.slice_from("")?;
                        m.cursor = v_6;
                        break 'repeat8;
                    }
                    m.cursor = v_6;
                    if m.cursor >= m.limit {
                        break 'lab1_7;
                    }
                    m.cursor += 1;
                }
                continue 'repeat6;
            }
            m.cursor = v_5;
            break 'repeat6;
        }
    }
    m.cursor = v_4;
    I_p1 = m.limit;
    v_7 = m.cursor;
    'lab0_10: {
        if m.cursor + 3 > m.limit {
            break 'lab0_10;
        }
        m.cursor += 3;
        I_p1 = m.cursor;
    }
    m.cursor = v_7;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    'repeat11: loop {
        v_8 = m.limit - m.cursor;
        'lab0_12: {
            v_9 = m.limit - m.cursor;
            B_remove_verb_person_endings = false;
            'lab1_13: {
                if !B_saw_present_prefix {
                    break 'lab1_13;
                }
                B_remove_verb_person_endings = true;
            }
            v_10 = m.limit - m.cursor;
            'lab1_14: {
                if m.find_among_b(A_3)? == 0 {
                    break 'lab1_14;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_14;
                }
                break 'lab0_12;
            }
            m.cursor = m.limit - v_10;
            v_11 = m.limit - m.cursor;
            'lab1_15: {
                if m.find_among_b(A_2)? == 0 {
                    break 'lab1_15;
                }
                break 'lab0_12;
            }
            m.cursor = m.limit - v_11;
            'repeat16: {
                v_12 = m.limit - m.cursor;
                'lab1_17: {
                    'repeat18: {
                        v_13 = m.limit - m.cursor;
                        'lab2_19: {
                            m.ket = m.cursor;
                            among_var = m.find_among_b(A_4)?;
                            if among_var == 0 {
                                break 'lab2_19;
                            }
                            m.bra = m.cursor;
                            m.slice_from(pick(AS_4, among_var - 1)?)?;
                            break 'repeat18;
                        }
                        m.cursor = m.limit - v_13;
                        if m.cursor < I_p1 {
                            break 'lab1_17;
                        }
                        v_15 = m.limit_backward;
                        m.limit_backward = I_p1;
                        m.ket = m.cursor;
                        among_var = m.find_among_b(A_5)?;
                        if among_var == 0 {
                            m.limit_backward = v_15;
                            break 'lab1_17;
                        }
                        m.bra = m.cursor;
                        if among_var == 1 {
                            m.slice_from("")?;
                        } else {
                            if m.cursor <= m.limit_backward {
                                m.limit_backward = v_15;
                                break 'lab1_17;
                            }
                            m.slice_from("")?;
                        }
                        m.limit_backward = v_15;
                    }
                    break 'repeat16;
                }
                m.cursor = m.limit - v_12;
                'repeat20: {
                    v_16 = m.limit - m.cursor;
                    'lab1_21: {
                        m.ket = m.cursor;
                        if m.find_among_b(A_6)? == 0 {
                            break 'lab1_21;
                        }
                        m.bra = m.cursor;
                        if I_p1 > m.cursor {
                            break 'lab1_21;
                        }
                        m.slice_from("")?;
                        break 'repeat20;
                    }
                    m.cursor = m.limit - v_16;
                    m.ket = m.cursor;
                    among_var = m.find_among_b(A_7)?;
                    if among_var == 0 {
                        break 'lab0_12;
                    }
                    m.bra = m.cursor;
                    if among_var == 1 {
                        if !B_remove_verb_person_endings {
                            break 'lab0_12;
                        }
                        if I_p1 > m.cursor {
                            break 'lab0_12;
                        }
                        m.slice_from("")?;
                    } else {
                        if among_var == 2 {
                            m.slice_from("رفت")?;
                        } else {
                            if among_var == 3 {
                                if I_p1 > m.cursor {
                                    break 'lab0_12;
                                }
                                m.slice_from("")?;
                                B_remove_verb_person_endings = true;
                            } else {
                                if among_var == 4 {
                                    if m.cursor <= m.limit_backward {
                                        break 'lab0_12;
                                    }
                                    m.slice_from("د")?;
                                    B_remove_verb_person_endings = true;
                                } else {
                                    if m.cursor <= m.limit_backward {
                                        break 'lab0_12;
                                    }
                                    m.slice_from("ت")?;
                                    B_remove_verb_person_endings = true;
                                }
                            }
                        }
                    }
                }
            }
            m.cursor = m.limit - v_9;
            continue 'repeat11;
        }
        m.cursor = m.limit - v_8;
        break 'repeat11;
    }
    m.cursor = m.limit_backward;
    return Ok(true);
}
