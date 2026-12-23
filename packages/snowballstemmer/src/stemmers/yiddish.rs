//! Translated from `yiddish_stemmer.py` by `generate/translate.py`. Do not edit.
#![allow(
    clippy::all,
    non_snake_case,
    unreachable_code,
    unused_assignments,
    unused_labels
)]
#![allow(unused_mut, unused_parens, unused_variables)]

use crate::among::Among;
use crate::grouping::Grouping;
use crate::machine::{Machine, Step};
use crate::slices::pick;

const G_NIKED: Grouping = Grouping::new(
    0x0,
    &[
        '\u{5b0}', '\u{5b1}', '\u{5b2}', '\u{5b3}', '\u{5b4}', '\u{5b5}', '\u{5b6}', '\u{5b7}',
        '\u{5b8}', '\u{5b9}', '\u{5bb}', '\u{5bc}', '\u{5bf}', '\u{5c1}', '\u{5c2}',
    ],
);

const G_VOWEL: Grouping = Grouping::new(0x0, &['א', 'ו', 'י', 'ע', 'ױ', 'ײ']);

const G_CONSONANT: Grouping = Grouping::new(
    0x0,
    &[
        'ב', 'ג', 'ד', 'ה', 'ז', 'ח', 'ט', 'ך', 'כ', 'ל', 'ם', 'מ', 'ן', 'נ', 'ס', 'ף', 'פ', 'ץ',
        'צ', 'ק', 'ר', 'ש', 'ת', 'װ',
    ],
);

const A_0: &[Among] = &[
    Among::new("וו", 2, -1, 1),
    Among::new("וי", 2, -1, 2),
    Among::new("יי", 2, -1, 3),
    Among::new("ך", 1, -1, 4),
    Among::new("ם", 1, -1, 5),
    Among::new("ן", 1, -1, 6),
    Among::new("ף", 1, -1, 7),
    Among::new("ץ", 1, -1, 8),
];

const A_1: &[Among] = &[
    Among::new("אדורכ", 5, -1, 1),
    Among::new("אהינ", 4, -1, 1),
    Among::new("אהער", 4, -1, 1),
    Among::new("אהײמ", 4, -1, 1),
    Among::new("אומ", 3, -1, 1),
    Among::new("אונטער", 6, -1, 1),
    Among::new("איבער", 5, -1, 1),
    Among::new("אנ", 2, -1, 1),
    Among::new("אנט", 3, 7, 1),
    Among::new("אנטקעגנ", 7, 8, 1),
    Among::new("אנידער", 6, 7, 1),
    Among::new("אפ", 2, -1, 1),
    Among::new("אפיר", 4, 11, 1),
    Among::new("אקעגנ", 5, -1, 1),
    Among::new("אראפ", 4, -1, 1),
    Among::new("ארומ", 4, -1, 1),
    Among::new("ארונטער", 7, -1, 1),
    Among::new("אריבער", 6, -1, 1),
    Among::new("ארױס", 4, -1, 1),
    Among::new("ארױפ", 4, -1, 1),
    Among::new("ארײנ", 4, -1, 1),
    Among::new("אװעק", 4, -1, 1),
    Among::new("אױס", 3, -1, 1),
    Among::new("אױפ", 3, -1, 1),
    Among::new("אײנ", 3, -1, 1),
    Among::new("בא", 2, -1, 1),
    Among::new("בײ", 2, -1, 1),
    Among::new("דורכ", 4, -1, 1),
    Among::new("דער", 3, -1, 1),
    Among::new("מיט", 3, -1, 1),
    Among::new("נאכ", 3, -1, 1),
    Among::new("פאר", 3, -1, 1),
    Among::new("פארבײ", 5, 31, 1),
    Among::new("פארױס", 5, 31, 1),
    Among::new("פונאנדער", 8, -1, 1),
    Among::new("צו", 2, -1, 1),
    Among::new("צוזאמענ", 7, 35, 1),
    Among::new("צונױפ", 5, 35, 1),
    Among::new("צוריק", 5, 35, 1),
    Among::new("צע", 2, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("דזש", 3, -1, -1),
    Among::new("שטר", 3, -1, -1),
    Among::new("שטש", 3, -1, -1),
    Among::new("שפר", 3, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("קליב", 4, -1, 9),
    Among::new("ריב", 3, -1, 10),
    Among::new("טריב", 4, 1, 7),
    Among::new("שריב", 4, 1, 15),
    Among::new("הױב", 3, -1, 23),
    Among::new("שװיג", 4, -1, 12),
    Among::new("גאנג", 4, -1, 1),
    Among::new("זונג", 4, -1, 18),
    Among::new("שלונג", 5, -1, 21),
    Among::new("צװונג", 5, -1, 20),
    Among::new("בױג", 3, -1, 22),
    Among::new("בונד", 4, -1, 16),
    Among::new("װיז", 3, -1, 6),
    Among::new("ביט", 3, -1, 4),
    Among::new("ליט", 3, -1, 8),
    Among::new("מיט", 3, -1, 3),
    Among::new("שניט", 4, -1, 14),
    Among::new("נומ", 3, -1, 2),
    Among::new("שטאנ", 4, -1, 25),
    Among::new("ביס", 3, -1, 5),
    Among::new("שמיס", 4, -1, 13),
    Among::new("ריס", 3, -1, 11),
    Among::new("טרונק", 5, -1, 19),
    Among::new("פארלױר", 6, -1, 24),
    Among::new("שװױר", 4, -1, 26),
    Among::new("װוטש", 4, -1, 17),
];

const AS_3: &[&str] = &[
    "גײ",
    "נעמ",
    "מײד",
    "בײט",
    "בײס",
    "װײז",
    "טרײב",
    "לײט",
    "קלײב",
    "רײב",
    "רײס",
    "שװײג",
    "שמײס",
    "שנײד",
    "שרײב",
    "בינד",
    "װיטש",
    "זינג",
    "טרינק",
    "צװינג",
    "שלינג",
    "בײג",
    "הײב",
    "פארליר",
    "שטײ",
    "שװער",
];

const A_4: &[Among] = &[
    Among::new("ונג", 3, -1, 1),
    Among::new("סטו", 3, -1, 1),
    Among::new("ט", 1, -1, 1),
    Among::new("בראכט", 5, 2, 31),
    Among::new("סט", 2, 2, 1),
    Among::new("יסט", 3, 4, 33),
    Among::new("עט", 2, 2, 1),
    Among::new("שאפט", 4, 2, 1),
    Among::new("הײט", 3, 2, 1),
    Among::new("קײט", 3, 2, 1),
    Among::new("יקײט", 4, 9, 1),
    Among::new("לעכ", 3, -1, 1),
    Among::new("עלעכ", 4, 11, 1),
    Among::new("יזמ", 3, -1, 1),
    Among::new("ימ", 2, -1, 1),
    Among::new("עמ", 2, -1, 1),
    Among::new("ענעמ", 4, 15, 3),
    Among::new("טענעמ", 5, 16, 4),
    Among::new("נ", 1, -1, 1),
    Among::new("קליבנ", 5, 18, 14),
    Among::new("ריבנ", 4, 18, 15),
    Among::new("טריבנ", 5, 20, 12),
    Among::new("שריבנ", 5, 20, 7),
    Among::new("הױבנ", 4, 18, 27),
    Among::new("שװיגנ", 5, 18, 17),
    Among::new("זונגנ", 5, 18, 22),
    Among::new("שלונגנ", 6, 18, 25),
    Among::new("צװונגנ", 6, 18, 24),
    Among::new("בױגנ", 4, 18, 26),
    Among::new("בונדנ", 5, 18, 20),
    Among::new("װיזנ", 4, 18, 11),
    Among::new("טנ", 2, 18, 4),
    Among::new("GEביטנ", 6, 31, 9),
    Among::new("GEליטנ", 6, 31, 13),
    Among::new("GEמיטנ", 6, 31, 8),
    Among::new("שניטנ", 5, 31, 19),
    Among::new("סטנ", 3, 31, 1),
    Among::new("יסטנ", 4, 36, 1),
    Among::new("עטנ", 3, 31, 1),
    Among::new("GEביסנ", 6, 18, 10),
    Among::new("שמיסנ", 5, 18, 18),
    Among::new("GEריסנ", 6, 18, 16),
    Among::new("ענ", 2, 18, 1),
    Among::new("גאנגענ", 6, 42, 5),
    Among::new("עלענ", 4, 42, 1),
    Among::new("נומענ", 5, 42, 6),
    Among::new("יזמענ", 5, 42, 1),
    Among::new("שטאנענ", 6, 42, 29),
    Among::new("טרונקנ", 6, 18, 23),
    Among::new("פארלױרנ", 7, 18, 28),
    Among::new("שװױרנ", 5, 18, 30),
    Among::new("װוטשנ", 5, 18, 21),
    Among::new("גײנ", 3, 18, 5),
    Among::new("ס", 1, -1, 1),
    Among::new("טס", 2, 53, 4),
    Among::new("עטס", 3, 54, 1),
    Among::new("נס", 2, 53, 1),
    Among::new("טנס", 3, 56, 4),
    Among::new("ענס", 3, 56, 3),
    Among::new("עס", 2, 53, 1),
    Among::new("יעס", 3, 59, 2),
    Among::new("עלעס", 4, 59, 1),
    Among::new("ערס", 3, 53, 1),
    Among::new("ענערס", 5, 62, 1),
    Among::new("ע", 1, -1, 1),
    Among::new("טע", 2, 64, 4),
    Among::new("סטע", 3, 65, 1),
    Among::new("עטע", 3, 65, 1),
    Among::new("יע", 2, 64, -1),
    Among::new("עלע", 3, 64, 1),
    Among::new("ענע", 3, 64, 3),
    Among::new("טענע", 4, 70, 4),
    Among::new("ער", 2, -1, 1),
    Among::new("טער", 3, 72, 4),
    Among::new("סטער", 4, 73, 1),
    Among::new("עטער", 4, 73, 1),
    Among::new("ענער", 4, 72, 3),
    Among::new("טענער", 5, 76, 4),
    Among::new("ות", 2, -1, 32),
];

const A_5: &[Among] = &[
    Among::new("ונג", 3, -1, 1),
    Among::new("שאפט", 4, -1, 1),
    Among::new("הײט", 3, -1, 1),
    Among::new("קײט", 3, -1, 1),
    Among::new("יקײט", 4, 3, 1),
    Among::new("ל", 1, -1, 2),
];

const A_6: &[Among] = &[
    Among::new("יג", 2, -1, 1),
    Among::new("יק", 2, -1, 1),
    Among::new("דיק", 3, 1, 1),
    Among::new("נדיק", 4, 2, 1),
    Among::new("ענדיק", 5, 3, 1),
    Among::new("בליק", 4, 1, -1),
    Among::new("גליק", 4, 1, -1),
    Among::new("ניק", 3, 1, 1),
    Among::new("יש", 2, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut among_var: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut I_p1: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut I_x: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    let mut v_25: isize;
    let mut v_26: isize;
    'lab0_1: {
        v_1 = m.cursor;
        'lab1_2: {
            'repeat3: loop {
                v_2 = m.cursor;
                'lab2_4: {
                    'repeat5: loop {
                        v_3 = m.cursor;
                        'lab3_6: {
                            m.bra = m.cursor;
                            among_var = m.find_among(A_0)?;
                            if among_var == 0 {
                                break 'lab3_6;
                            }
                            m.ket = m.cursor;
                            if among_var == 1 {
                                'lab4_7: {
                                    if m.cursor == m.limit || m.char_at(m.cursor)? != '\u{5bc}' {
                                        break 'lab4_7;
                                    }
                                    m.cursor += 1;
                                    break 'lab3_6;
                                }
                                m.slice_from("װ")?;
                            } else {
                                if among_var == 2 {
                                    'lab4_8: {
                                        if m.cursor == m.limit || m.char_at(m.cursor)? != '\u{5b4}'
                                        {
                                            break 'lab4_8;
                                        }
                                        m.cursor += 1;
                                        break 'lab3_6;
                                    }
                                    m.slice_from("ױ")?;
                                } else {
                                    if among_var == 3 {
                                        'lab4_9: {
                                            if m.cursor == m.limit
                                                || m.char_at(m.cursor)? != '\u{5b4}'
                                            {
                                                break 'lab4_9;
                                            }
                                            m.cursor += 1;
                                            break 'lab3_6;
                                        }
                                        m.slice_from("ײ")?;
                                    } else {
                                        if among_var == 4 {
                                            m.slice_from("כ")?;
                                        } else {
                                            if among_var == 5 {
                                                m.slice_from("מ")?;
                                            } else {
                                                if among_var == 6 {
                                                    m.slice_from("נ")?;
                                                } else {
                                                    if among_var == 7 {
                                                        m.slice_from("פ")?;
                                                    } else {
                                                        m.slice_from("צ")?;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            m.cursor = v_3;
                            break 'repeat5;
                        }
                        m.cursor = v_3;
                        if m.cursor >= m.limit {
                            break 'lab2_4;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat3;
                }
                m.cursor = v_2;
                break 'repeat3;
            }
        }
        m.cursor = v_1;
        v_4 = m.cursor;
        'lab1_10: {
            'repeat11: loop {
                v_5 = m.cursor;
                'lab2_12: {
                    'repeat13: loop {
                        v_6 = m.cursor;
                        'lab3_14: {
                            m.bra = m.cursor;
                            if !m.in_grouping(&G_NIKED)? {
                                break 'lab3_14;
                            }
                            m.ket = m.cursor;
                            m.slice_from("")?;
                            m.cursor = v_6;
                            break 'repeat13;
                        }
                        m.cursor = v_6;
                        if m.cursor >= m.limit {
                            break 'lab2_12;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat11;
                }
                m.cursor = v_5;
                break 'repeat11;
            }
        }
        m.cursor = v_4;
    }
    v_7 = m.cursor;
    'lab0_15: {
        I_p1 = m.limit;
        v_8 = m.cursor;
        'lab1_16: {
            m.bra = m.cursor;
            if !m.eq_s("גע")? {
                m.cursor = v_8;
                break 'lab1_16;
            }
            m.ket = m.cursor;
            v_9 = m.cursor;
            'lab2_17: {
                'repeat18: {
                    'lab3_19: {
                        if !m.eq_s("לט")? {
                            break 'lab3_19;
                        }
                        break 'repeat18;
                    }
                    'lab3_20: {
                        if !m.eq_s("בנ")? {
                            break 'lab3_20;
                        }
                        break 'repeat18;
                    }
                    if m.cursor < m.limit {
                        break 'lab2_17;
                    }
                }
                m.cursor = v_8;
                break 'lab1_16;
            }
            m.cursor = v_9;
            m.slice_from("GE")?;
        }
        v_10 = m.cursor;
        'lab1_21: {
            if m.find_among(A_1)? == 0 {
                m.cursor = v_10;
                break 'lab1_21;
            }
            'repeat22: {
                v_11 = m.cursor;
                'lab2_23: {
                    v_12 = m.cursor;
                    'repeat24: {
                        'lab3_25: {
                            if !m.eq_s("צוגנ")? {
                                break 'lab3_25;
                            }
                            break 'repeat24;
                        }
                        'lab3_26: {
                            if !m.eq_s("צוקט")? {
                                break 'lab3_26;
                            }
                            break 'repeat24;
                        }
                        if !m.eq_s("צוקנ")? {
                            break 'lab2_23;
                        }
                    }
                    if m.cursor < m.limit {
                        break 'lab2_23;
                    }
                    m.cursor = v_12;
                    break 'repeat22;
                }
                m.cursor = v_11;
                'lab2_27: {
                    v_13 = m.cursor;
                    if !m.eq_s("געבנ")? {
                        break 'lab2_27;
                    }
                    m.cursor = v_13;
                    break 'repeat22;
                }
                m.cursor = v_11;
                'lab2_28: {
                    m.bra = m.cursor;
                    if !m.eq_s("גע")? {
                        break 'lab2_28;
                    }
                    m.ket = m.cursor;
                    m.slice_from("GE")?;
                    break 'repeat22;
                }
                m.cursor = v_11;
                m.bra = m.cursor;
                if !m.eq_s("צו")? {
                    m.cursor = v_10;
                    break 'lab1_21;
                }
                m.ket = m.cursor;
                m.slice_from("TSU")?;
            }
        }
        v_14 = m.cursor;
        if m.cursor + 3 > m.limit {
            break 'lab0_15;
        }
        m.cursor += 3;
        I_x = m.cursor;
        m.cursor = v_14;
        v_15 = m.cursor;
        'lab1_29: {
            if m.find_among(A_2)? == 0 {
                m.cursor = v_15;
                break 'lab1_29;
            }
        }
        v_16 = m.cursor;
        'lab1_30: {
            if !m.in_grouping(&G_CONSONANT)? {
                break 'lab1_30;
            }
            if !m.in_grouping(&G_CONSONANT)? {
                break 'lab1_30;
            }
            if !m.in_grouping(&G_CONSONANT)? {
                break 'lab1_30;
            }
            I_p1 = m.cursor;
            break 'lab0_15;
        }
        m.cursor = v_16;
        if !m.go_out_grouping(&G_VOWEL)? {
            break 'lab0_15;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_VOWEL)? {
            break 'lab0_15;
        }
        I_p1 = m.cursor;
        'lab1_31: {
            if I_p1 >= I_x {
                break 'lab1_31;
            }
            I_p1 = I_x;
        }
    }
    m.cursor = v_7;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    'lab0_32: {
        v_17 = m.limit - m.cursor;
        'lab1_33: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_4)?;
            if among_var == 0 {
                break 'lab1_33;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_p1 > m.cursor {
                    break 'lab1_33;
                }
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    if I_p1 > m.cursor {
                        break 'lab1_33;
                    }
                    m.slice_from("יע")?;
                } else {
                    if among_var == 3 {
                        if I_p1 > m.cursor {
                            break 'lab1_33;
                        }
                        m.slice_from("")?;
                        m.ket = m.cursor;
                        among_var = m.find_among_b(A_3)?;
                        if among_var == 0 {
                            break 'lab1_33;
                        }
                        m.bra = m.cursor;
                        m.slice_from(pick(AS_3, among_var - 1)?)?;
                    } else {
                        if among_var == 4 {
                            'repeat34: {
                                v_18 = m.limit - m.cursor;
                                'lab2_35: {
                                    if I_p1 > m.cursor {
                                        break 'lab2_35;
                                    }
                                    m.slice_from("")?;
                                    break 'repeat34;
                                }
                                m.cursor = m.limit - v_18;
                                m.slice_from("ט")?;
                            }
                            m.ket = m.cursor;
                            if !m.eq_s_b("בראכ")? {
                                break 'lab1_33;
                            }
                            v_19 = m.limit - m.cursor;
                            'lab2_36: {
                                if !m.eq_s_b("גע")? {
                                    m.cursor = m.limit - v_19;
                                    break 'lab2_36;
                                }
                            }
                            m.bra = m.cursor;
                            m.slice_from("ברענג")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("גײ")?;
                            } else {
                                if among_var == 6 {
                                    m.slice_from("נעמ")?;
                                } else {
                                    if among_var == 7 {
                                        m.slice_from("שרײב")?;
                                    } else {
                                        if among_var == 8 {
                                            m.slice_from("מײד")?;
                                        } else {
                                            if among_var == 9 {
                                                m.slice_from("בײט")?;
                                            } else {
                                                if among_var == 10 {
                                                    m.slice_from("בײס")?;
                                                } else {
                                                    if among_var == 11 {
                                                        m.slice_from("װײז")?;
                                                    } else {
                                                        if among_var == 12 {
                                                            m.slice_from("טרײב")?;
                                                        } else {
                                                            if among_var == 13 {
                                                                m.slice_from("לײט")?;
                                                            } else {
                                                                if among_var == 14 {
                                                                    m.slice_from("קלײב")?;
                                                                } else {
                                                                    if among_var == 15 {
                                                                        m.slice_from("רײב")?;
                                                                    } else {
                                                                        if among_var == 16 {
                                                                            m.slice_from("רײס")?;
                                                                        } else {
                                                                            if among_var == 17 {
                                                                                m.slice_from(
                                                                                    "שװײג",
                                                                                )?;
                                                                            } else {
                                                                                if among_var == 18 {
                                                                                    m.slice_from(
                                                                                        "שמײס",
                                                                                    )?;
                                                                                } else {
                                                                                    if among_var
                                                                                        == 19
                                                                                    {
                                                                                        m.slice_from("שנײד")?;
                                                                                    } else {
                                                                                        if among_var
                                                                                            == 20
                                                                                        {
                                                                                            m.slice_from("בינד")?;
                                                                                        } else {
                                                                                            if among_var == 21 {
m.slice_from("װיטש")?;
} else {
if among_var == 22 {
m.slice_from("זינג")?;
} else {
if among_var == 23 {
m.slice_from("טרינק")?;
} else {
if among_var == 24 {
m.slice_from("צװינג")?;
} else {
if among_var == 25 {
m.slice_from("שלינג")?;
} else {
if among_var == 26 {
m.slice_from("בײג")?;
} else {
if among_var == 27 {
m.slice_from("הײב")?;
} else {
if among_var == 28 {
m.slice_from("פארליר")?;
} else {
if among_var == 29 {
m.slice_from("שטײ")?;
} else {
if among_var == 30 {
m.slice_from("שװער")?;
} else {
if among_var == 31 {
m.slice_from("ברענג")?;
} else {
if among_var == 32 {
if I_p1 > m.cursor {
break 'lab1_33;
}
m.slice_from("ה")?;
} else {
if among_var == 33 {
'repeat37: {
v_20 = m.limit - m.cursor;
'lab2_38: {
'repeat39: {
'lab3_40: {
if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ג' {
break 'lab3_40;
}
m.cursor -= 1;
break 'repeat39;
}
if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ש' {
break 'lab2_38;
}
m.cursor -= 1;
}
v_21 = m.limit - m.cursor;
'lab3_41: {
if I_p1 > m.cursor + 3 {
m.cursor = m.limit - v_21;
break 'lab3_41;
}
m.slice_from("יס")?;
}
break 'repeat37;
}
m.cursor = m.limit - v_20;
if I_p1 > m.cursor {
break 'lab1_33;
}
m.slice_from("")?;
}
}
}
}
}
}
}
}
}
}
}
}
}
}
                                                                                        }
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_17;
        v_22 = m.limit - m.cursor;
        'lab1_42: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_5)?;
            if among_var == 0 {
                break 'lab1_42;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_p1 > m.cursor {
                    break 'lab1_42;
                }
                m.slice_from("")?;
            } else {
                if I_p1 > m.cursor {
                    break 'lab1_42;
                }
                if !m.in_grouping_b(&G_CONSONANT)? {
                    break 'lab1_42;
                }
                m.slice_from("")?;
            }
        }
        m.cursor = m.limit - v_22;
        v_23 = m.limit - m.cursor;
        'lab1_43: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_6)?;
            if among_var == 0 {
                break 'lab1_43;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_p1 > m.cursor {
                    break 'lab1_43;
                }
                m.slice_from("")?;
            }
        }
        m.cursor = m.limit - v_23;
        v_24 = m.limit - m.cursor;
        'lab1_44: {
            'repeat45: loop {
                v_25 = m.limit - m.cursor;
                'lab2_46: {
                    'repeat47: loop {
                        v_26 = m.limit - m.cursor;
                        'lab3_48: {
                            m.ket = m.cursor;
                            'repeat49: {
                                'lab4_50: {
                                    if !m.eq_s_b("GE")? {
                                        break 'lab4_50;
                                    }
                                    break 'repeat49;
                                }
                                if !m.eq_s_b("TSU")? {
                                    break 'lab3_48;
                                }
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            m.cursor = m.limit - v_26;
                            break 'repeat47;
                        }
                        m.cursor = m.limit - v_26;
                        if m.cursor <= m.limit_backward {
                            break 'lab2_46;
                        }
                        m.cursor -= 1;
                    }
                    continue 'repeat45;
                }
                m.cursor = m.limit - v_25;
                break 'repeat45;
            }
        }
        m.cursor = m.limit - v_24;
    }
    m.cursor = m.limit_backward;
    return Ok(true);
}
