//! Translated from `earlymodernenglish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_AEO: Grouping = Grouping::new(0x8022000000000000000000000000, &[]);

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &[]);

const G_V_WXY: Grouping = Grouping::new(0x3a08222020000000000000000000000, &[]);

const G_VALID_LI: Grouping = Grouping::new(0x1469b8000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 4),
    Among::new("æ", 1, 0, 1),
    Among::new("œ", 1, 0, 2),
    Among::new("ſ", 1, 0, 3),
];

const A_1: &[Among] = &[
    Among::new("o'er", 4, -1, 1),
    Among::new("t'", 2, -1, 2),
    Among::new("th'", 3, -1, 2),
];

const A_2: &[Among] = &[
    Among::new("arsen", 5, -1, -1),
    Among::new("commun", 6, -1, -1),
    Among::new("emerg", 5, -1, -1),
    Among::new("gener", 5, -1, -1),
    Among::new("inter", 5, -1, -1),
    Among::new("later", 5, -1, -1),
    Among::new("organ", 5, -1, -1),
    Among::new("past", 4, -1, -1),
    Among::new("univers", 7, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("'", 1, -1, 1),
    Among::new("'s'", 3, 0, 1),
    Among::new("'s", 2, -1, 1),
];

const A_4: &[Among] = &[
    Among::new("ied", 3, -1, 2),
    Among::new("lie", 3, -1, 5),
    Among::new("e'er", 4, -1, 4),
    Among::new("s", 1, -1, 3),
    Among::new("ies", 3, 3, 2),
    Among::new("sses", 4, 3, 1),
    Among::new("ss", 2, 3, -1),
    Among::new("us", 2, 3, -1),
];

const A_5: &[Among] = &[
    Among::new("succ", 4, -1, 1),
    Among::new("proc", 4, -1, 1),
    Among::new("exc", 3, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("even", 4, -1, 2),
    Among::new("cann", 4, -1, 2),
    Among::new("inn", 3, -1, 2),
    Among::new("earr", 4, -1, 2),
    Among::new("herr", 4, -1, 2),
    Among::new("out", 3, -1, 2),
    Among::new("y", 1, -1, 1),
];

const A_7: &[Among] = &[
    Among::new("", 0, -1, -1),
    Among::new("'d", 2, 0, 2),
    Among::new("ed", 2, 0, 2),
    Among::new("eed", 3, 2, 1),
    Among::new("ing", 3, 0, 3),
    Among::new("eth", 3, 0, 2),
    Among::new("'t", 2, 0, 2),
    Among::new("'st", 3, 0, 2),
    Among::new("'dst", 4, 0, 2),
    Among::new("edst", 4, 0, 2),
    Among::new("est", 3, 0, 2),
    Among::new("'dly", 4, 0, 2),
    Among::new("edly", 4, 0, 2),
    Among::new("eedly", 5, 12, 1),
    Among::new("ingly", 5, 0, 2),
];

const A_8: &[Among] = &[
    Among::new("", 0, -1, 3),
    Among::new("bb", 2, 0, 2),
    Among::new("dd", 2, 0, 2),
    Among::new("ff", 2, 0, 2),
    Among::new("gg", 2, 0, 2),
    Among::new("bl", 2, 0, 1),
    Among::new("mm", 2, 0, 2),
    Among::new("nn", 2, 0, 2),
    Among::new("pp", 2, 0, 2),
    Among::new("rr", 2, 0, 2),
    Among::new("at", 2, 0, 1),
    Among::new("tt", 2, 0, 2),
    Among::new("iz", 2, 0, 1),
];

const A_9: &[Among] = &[
    Among::new("anci", 4, -1, 3),
    Among::new("enci", 4, -1, 2),
    Among::new("ogi", 3, -1, 14),
    Among::new("li", 2, -1, 16),
    Among::new("bli", 3, 3, 12),
    Among::new("abli", 4, 4, 4),
    Among::new("alli", 4, 3, 8),
    Among::new("fulli", 5, 3, 9),
    Among::new("lessli", 6, 3, 15),
    Among::new("ousli", 5, 3, 10),
    Among::new("entli", 5, 3, 5),
    Among::new("aliti", 5, -1, 8),
    Among::new("biliti", 6, -1, 12),
    Among::new("iviti", 5, -1, 11),
    Among::new("tional", 6, -1, 1),
    Among::new("ational", 7, 14, 7),
    Among::new("alism", 5, -1, 8),
    Among::new("ation", 5, -1, 7),
    Among::new("ization", 7, 17, 6),
    Among::new("izer", 4, -1, 6),
    Among::new("ator", 4, -1, 7),
    Among::new("iveness", 7, -1, 11),
    Among::new("fulness", 7, -1, 9),
    Among::new("ousness", 7, -1, 10),
    Among::new("ogist", 5, -1, 13),
];

const A_10: &[Among] = &[
    Among::new("icate", 5, -1, 4),
    Among::new("ative", 5, -1, 6),
    Among::new("alize", 5, -1, 3),
    Among::new("iciti", 5, -1, 4),
    Among::new("ical", 4, -1, 4),
    Among::new("tional", 6, -1, 1),
    Among::new("ational", 7, 5, 2),
    Among::new("ful", 3, -1, 5),
    Among::new("ness", 4, -1, 5),
];

const A_11: &[Among] = &[
    Among::new("ic", 2, -1, 1),
    Among::new("ance", 4, -1, 1),
    Among::new("ence", 4, -1, 1),
    Among::new("able", 4, -1, 1),
    Among::new("ible", 4, -1, 1),
    Among::new("ate", 3, -1, 1),
    Among::new("ive", 3, -1, 1),
    Among::new("ize", 3, -1, 1),
    Among::new("iti", 3, -1, 1),
    Among::new("al", 2, -1, 1),
    Among::new("ism", 3, -1, 1),
    Among::new("ion", 3, -1, 2),
    Among::new("er", 2, -1, 1),
    Among::new("ous", 3, -1, 1),
    Among::new("ant", 3, -1, 1),
    Among::new("ent", 3, -1, 1),
    Among::new("ment", 4, 15, 1),
    Among::new("ement", 5, 16, 1),
];

const A_12: &[Among] = &[
    Among::new("'nd", 3, -1, 3),
    Among::new("e", 1, -1, 1),
    Among::new("'li", 3, -1, 6),
    Among::new("'ri", 3, -1, 5),
    Among::new("l", 1, -1, 2),
    Among::new("'n", 2, -1, 3),
    Among::new("'r", 2, -1, 4),
    Among::new("'rous", 5, -1, 4),
];

const A_13: &[Among] = &[
    Among::new("andes", 5, -1, -1),
    Among::new("atlas", 5, -1, -1),
    Among::new("bias", 4, -1, -1),
    Among::new("cosmos", 6, -1, -1),
    Among::new("early", 5, -1, 6),
    Among::new("gently", 6, -1, 4),
    Among::new("howe", 4, -1, -1),
    Among::new("idly", 4, -1, 3),
    Among::new("news", 4, -1, -1),
    Among::new("only", 4, -1, 7),
    Among::new("singly", 6, -1, 8),
    Among::new("skies", 5, -1, 2),
    Among::new("skis", 4, -1, 1),
    Among::new("sky", 3, -1, -1),
    Among::new("ugly", 4, -1, 5),
];

const AS_13: &[&str] = &[
    "ski", "sky", "idl", "gentl", "ugli", "earli", "onli", "singl",
];

fn r_shortv(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    'repeat1: {
        v_1 = m.limit - m.cursor;
        'lab0_2: {
            if !m.out_grouping_b(&G_V_WXY)? {
                break 'lab0_2;
            }
            if !m.in_grouping_b(&G_V)? {
                break 'lab0_2;
            }
            if !m.out_grouping_b(&G_V)? {
                break 'lab0_2;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_1;
        'lab0_3: {
            if !m.out_grouping_b(&G_V)? {
                break 'lab0_3;
            }
            if !m.in_grouping_b(&G_V)? {
                break 'lab0_3;
            }
            if m.cursor > m.limit_backward {
                break 'lab0_3;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_1;
        if !m.eq_s_b("past")? {
            return Ok(false);
        }
    }
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut B_Y_found: bool;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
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
    let mut v_24: isize;
    let mut v_25: isize;
    let mut v_26: isize;
    let mut v_27: isize;
    let mut v_28: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_31: isize;
    let mut v_32: isize;
    'repeat4: {
        v_1 = m.cursor;
        'lab0_5: {
            m.bra = m.cursor;
            among_var = m.find_among(A_13)?;
            if among_var == 0 {
                break 'lab0_5;
            }
            m.ket = m.cursor;
            if m.cursor < m.limit {
                break 'lab0_5;
            }
            if among_var > 0 {
                m.slice_from(pick(AS_13, among_var - 1)?)?;
            }
            break 'repeat4;
        }
        m.cursor = v_1;
        'lab0_6: {
            'lab1_7: {
                if m.cursor + 3 > m.limit {
                    break 'lab1_7;
                }
                m.cursor += 3;
                break 'lab0_6;
            }
            break 'repeat4;
        }
        m.cursor = v_1;
        'lab0_8: {
            v_2 = m.cursor;
            'lab1_9: {
                'repeat10: loop {
                    v_3 = m.cursor;
                    'lab2_11: {
                        m.bra = m.cursor;
                        among_var = m.find_among(A_0)?;
                        m.ket = m.cursor;
                        if among_var == 1 {
                            m.slice_from("ae")?;
                        } else {
                            if among_var == 2 {
                                m.slice_from("oe")?;
                            } else {
                                if among_var == 3 {
                                    m.slice_from("s")?;
                                } else {
                                    if m.cursor >= m.limit {
                                        break 'lab2_11;
                                    }
                                    m.cursor += 1;
                                }
                            }
                        }
                        continue 'repeat10;
                    }
                    m.cursor = v_3;
                    break 'repeat10;
                }
            }
            m.cursor = v_2;
            B_Y_found = false;
            v_4 = m.cursor;
            'lab1_12: {
                m.bra = m.cursor;
                if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
                    break 'lab1_12;
                }
                m.cursor += 1;
                m.ket = m.cursor;
                m.slice_from("")?;
            }
            m.cursor = v_4;
            v_5 = m.cursor;
            'lab1_13: {
                m.bra = m.cursor;
                if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                    break 'lab1_13;
                }
                m.cursor += 1;
                m.ket = m.cursor;
                m.slice_from("Y")?;
                B_Y_found = true;
            }
            m.cursor = v_5;
            v_6 = m.cursor;
            'lab1_14: {
                'repeat15: loop {
                    v_7 = m.cursor;
                    'lab2_16: {
                        'repeat17: loop {
                            v_8 = m.cursor;
                            'lab3_18: {
                                if !m.in_grouping(&G_V)? {
                                    break 'lab3_18;
                                }
                                m.bra = m.cursor;
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                                    break 'lab3_18;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                m.cursor = v_8;
                                break 'repeat17;
                            }
                            m.cursor = v_8;
                            if m.cursor >= m.limit {
                                break 'lab2_16;
                            }
                            m.cursor += 1;
                        }
                        m.slice_from("Y")?;
                        B_Y_found = true;
                        continue 'repeat15;
                    }
                    m.cursor = v_7;
                    break 'repeat15;
                }
            }
            m.cursor = v_6;
        }
        v_9 = m.cursor;
        'lab0_19: {
            m.bra = m.cursor;
            among_var = m.find_among(A_1)?;
            if among_var == 0 {
                break 'lab0_19;
            }
            m.ket = m.cursor;
            if among_var == 1 {
                m.slice_from("over")?;
            } else {
                if m.cursor >= m.limit {
                    break 'lab0_19;
                }
                m.slice_from("")?;
            }
        }
        m.cursor = v_9;
        'lab0_20: {
            I_p1 = m.limit;
            I_p2 = m.limit;
            v_10 = m.cursor;
            'lab1_21: {
                'repeat22: {
                    v_11 = m.cursor;
                    'lab2_23: {
                        if m.find_among(A_2)? == 0 {
                            break 'lab2_23;
                        }
                        break 'repeat22;
                    }
                    m.cursor = v_11;
                    if !m.go_out_grouping(&G_V)? {
                        break 'lab1_21;
                    }
                    m.cursor += 1;
                    if !m.go_in_grouping(&G_V)? {
                        break 'lab1_21;
                    }
                    m.cursor += 1;
                }
                I_p1 = m.cursor;
                if !m.go_out_grouping(&G_V)? {
                    break 'lab1_21;
                }
                m.cursor += 1;
                if !m.go_in_grouping(&G_V)? {
                    break 'lab1_21;
                }
                m.cursor += 1;
                I_p2 = m.cursor;
            }
            m.cursor = v_10;
        }
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        v_12 = m.limit - m.cursor;
        'lab0_24: {
            v_13 = m.limit - m.cursor;
            'lab1_25: {
                m.ket = m.cursor;
                if m.find_among_b(A_3)? == 0 {
                    m.cursor = m.limit - v_13;
                    break 'lab1_25;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
            }
            m.ket = m.cursor;
            among_var = m.find_among_b(A_4)?;
            if among_var == 0 {
                break 'lab0_24;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                m.slice_from("ss")?;
            } else {
                if among_var == 2 {
                    'repeat26: {
                        v_14 = m.limit - m.cursor;
                        'lab1_27: {
                            if m.cursor - 2 < m.limit_backward {
                                break 'lab1_27;
                            }
                            m.cursor -= 2;
                            m.slice_from("i")?;
                            break 'repeat26;
                        }
                        m.cursor = m.limit - v_14;
                        m.slice_from("ie")?;
                    }
                } else {
                    if among_var == 3 {
                        if m.cursor <= m.limit_backward {
                            break 'lab0_24;
                        }
                        m.cursor -= 1;
                        if !m.go_out_grouping_b(&G_V)? {
                            break 'lab0_24;
                        }
                        m.cursor -= 1;
                        m.slice_from("")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("ever")?;
                        } else {
                            if among_var == 5 {
                                if I_p1 > m.cursor {
                                    break 'lab0_24;
                                }
                                m.slice_from("ly")?;
                            }
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_12;
        v_15 = m.limit - m.cursor;
        'lab0_28: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_7)?;
            m.bra = m.cursor;
            'repeat29: {
                v_16 = m.limit - m.cursor;
                'lab1_30: {
                    if among_var == 1 {
                        v_17 = m.limit - m.cursor;
                        'lab2_31: {
                            if I_p1 > m.cursor {
                                break 'lab2_31;
                            }
                            'repeat32: {
                                v_18 = m.limit - m.cursor;
                                'lab3_33: {
                                    if m.find_among_b(A_5)? == 0 {
                                        break 'lab3_33;
                                    }
                                    if m.cursor > m.limit_backward {
                                        break 'lab3_33;
                                    }
                                    break 'repeat32;
                                }
                                m.cursor = m.limit - v_18;
                                m.slice_from("ee")?;
                            }
                        }
                        m.cursor = m.limit - v_17;
                    } else {
                        if among_var == 2 {
                            break 'lab1_30;
                        } else {
                            if among_var == 3 {
                                among_var = m.find_among_b(A_6)?;
                                if among_var == 0 {
                                    break 'lab1_30;
                                }
                                if among_var == 1 {
                                    v_19 = m.limit - m.cursor;
                                    if !m.out_grouping_b(&G_V)? {
                                        break 'lab1_30;
                                    }
                                    if m.cursor > m.limit_backward {
                                        break 'lab1_30;
                                    }
                                    m.cursor = m.limit - v_19;
                                    m.bra = m.cursor;
                                    m.slice_from("ie")?;
                                } else {
                                    if m.cursor > m.limit_backward {
                                        break 'lab1_30;
                                    }
                                }
                            }
                        }
                    }
                    break 'repeat29;
                }
                m.cursor = m.limit - v_16;
                v_20 = m.limit - m.cursor;
                if !m.go_out_grouping_b(&G_V)? {
                    break 'lab0_28;
                }
                m.cursor -= 1;
                m.cursor = m.limit - v_20;
                m.slice_from("")?;
                m.ket = m.cursor;
                m.bra = m.cursor;
                v_21 = m.limit - m.cursor;
                among_var = m.find_among_b(A_8)?;
                if among_var == 1 {
                    m.slice_from("e")?;
                    break 'lab0_28;
                } else {
                    if among_var == 2 {
                        v_22 = m.limit - m.cursor;
                        'lab1_34: {
                            if !m.in_grouping_b(&G_AEO)? {
                                break 'lab1_34;
                            }
                            if m.cursor > m.limit_backward {
                                break 'lab1_34;
                            }
                            break 'lab0_28;
                        }
                        m.cursor = m.limit - v_22;
                    } else {
                        if m.cursor != I_p1 {
                            break 'lab0_28;
                        }
                        v_23 = m.limit - m.cursor;
                        if !r_shortv(m)? {
                            break 'lab0_28;
                        }
                        m.cursor = m.limit - v_23;
                        m.slice_from("e")?;
                        break 'lab0_28;
                    }
                }
                m.cursor = m.limit - v_21;
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward {
                    break 'lab0_28;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                m.slice_from("")?;
            }
        }
        m.cursor = m.limit - v_15;
        v_24 = m.limit - m.cursor;
        'lab0_35: {
            m.ket = m.cursor;
            'repeat36: {
                'lab1_37: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'y' {
                        break 'lab1_37;
                    }
                    m.cursor -= 1;
                    break 'repeat36;
                }
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'Y' {
                    break 'lab0_35;
                }
                m.cursor -= 1;
            }
            m.bra = m.cursor;
            if !m.out_grouping_b(&G_V)? {
                break 'lab0_35;
            }
            if m.cursor <= m.limit_backward {
                break 'lab0_35;
            }
            m.slice_from("i")?;
        }
        m.cursor = m.limit - v_24;
        v_25 = m.limit - m.cursor;
        'lab0_38: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_9)?;
            if among_var == 0 {
                break 'lab0_38;
            }
            m.bra = m.cursor;
            if I_p1 > m.cursor {
                break 'lab0_38;
            }
            if among_var == 1 {
                m.slice_from("tion")?;
            } else {
                if among_var == 2 {
                    m.slice_from("ence")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("ance")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("able")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("ent")?;
                            } else {
                                if among_var == 6 {
                                    m.slice_from("ize")?;
                                } else {
                                    if among_var == 7 {
                                        m.slice_from("ate")?;
                                    } else {
                                        if among_var == 8 {
                                            m.slice_from("al")?;
                                        } else {
                                            if among_var == 9 {
                                                m.slice_from("ful")?;
                                            } else {
                                                if among_var == 10 {
                                                    m.slice_from("ous")?;
                                                } else {
                                                    if among_var == 11 {
                                                        m.slice_from("ive")?;
                                                    } else {
                                                        if among_var == 12 {
                                                            m.slice_from("ble")?;
                                                        } else {
                                                            if among_var == 13 {
                                                                m.slice_from("og")?;
                                                            } else {
                                                                if among_var == 14 {
                                                                    if m.cursor <= m.limit_backward
                                                                        || m.char_at(m.cursor - 1)?
                                                                            != 'l'
                                                                    {
                                                                        break 'lab0_38;
                                                                    }
                                                                    m.cursor -= 1;
                                                                    m.slice_from("og")?;
                                                                } else {
                                                                    if among_var == 15 {
                                                                        m.slice_from("less")?;
                                                                    } else {
                                                                        if !m.in_grouping_b(
                                                                            &G_VALID_LI,
                                                                        )? {
                                                                            break 'lab0_38;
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
        m.cursor = m.limit - v_25;
        v_26 = m.limit - m.cursor;
        'lab0_39: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_10)?;
            if among_var == 0 {
                break 'lab0_39;
            }
            m.bra = m.cursor;
            if I_p1 > m.cursor {
                break 'lab0_39;
            }
            if among_var == 1 {
                m.slice_from("tion")?;
            } else {
                if among_var == 2 {
                    m.slice_from("ate")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("al")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("ic")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("")?;
                            } else {
                                if I_p2 > m.cursor {
                                    break 'lab0_39;
                                }
                                m.slice_from("")?;
                            }
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_26;
        v_27 = m.limit - m.cursor;
        'lab0_40: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_11)?;
            if among_var == 0 {
                break 'lab0_40;
            }
            m.bra = m.cursor;
            if I_p2 > m.cursor {
                break 'lab0_40;
            }
            if among_var == 1 {
                m.slice_from("")?;
            } else {
                'repeat41: {
                    'lab1_42: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                            break 'lab1_42;
                        }
                        m.cursor -= 1;
                        break 'repeat41;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 't' {
                        break 'lab0_40;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("")?;
            }
        }
        m.cursor = m.limit - v_27;
        v_28 = m.limit - m.cursor;
        'lab0_43: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_12)?;
            if among_var == 0 {
                break 'lab0_43;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                'repeat44: {
                    'lab1_45: {
                        if I_p2 > m.cursor {
                            break 'lab1_45;
                        }
                        break 'repeat44;
                    }
                    if I_p1 > m.cursor {
                        break 'lab0_43;
                    }
                    v_29 = m.limit - m.cursor;
                    'lab1_46: {
                        if !r_shortv(m)? {
                            break 'lab1_46;
                        }
                        break 'lab0_43;
                    }
                    m.cursor = m.limit - v_29;
                }
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    if I_p2 > m.cursor {
                        break 'lab0_43;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'l' {
                        break 'lab0_43;
                    }
                    m.cursor -= 1;
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("en")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("er")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("eri")?;
                            } else {
                                m.slice_from("ili")?;
                            }
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_28;
        m.cursor = m.limit_backward;
        v_30 = m.cursor;
        'lab0_47: {
            if !B_Y_found {
                break 'lab0_47;
            }
            'repeat48: loop {
                v_31 = m.cursor;
                'lab1_49: {
                    'repeat50: loop {
                        v_32 = m.cursor;
                        'lab2_51: {
                            m.bra = m.cursor;
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'Y' {
                                break 'lab2_51;
                            }
                            m.cursor += 1;
                            m.ket = m.cursor;
                            m.cursor = v_32;
                            break 'repeat50;
                        }
                        m.cursor = v_32;
                        if m.cursor >= m.limit {
                            break 'lab1_49;
                        }
                        m.cursor += 1;
                    }
                    m.slice_from("y")?;
                    continue 'repeat48;
                }
                m.cursor = v_31;
                break 'repeat48;
            }
        }
        m.cursor = v_30;
    }
    return Ok(true);
}
