//! Translated from `esperanto_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_VOWEL: Grouping = Grouping::new(0x208222000000000000000000000000, &[]);

const G_AOU: Grouping = Grouping::new(0x208002000000000000000000000000, &[]);

const G_DIGIT: Grouping = Grouping::new(0x3ff000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 14),
    Among::new("-", 1, 0, 13),
    Among::new("cx", 2, 0, 1),
    Among::new("gx", 2, 0, 2),
    Among::new("hx", 2, 0, 3),
    Among::new("jx", 2, 0, 4),
    Among::new("q", 1, 0, 12),
    Among::new("sx", 2, 0, 5),
    Among::new("ux", 2, 0, 6),
    Among::new("w", 1, 0, 12),
    Among::new("x", 1, 0, 12),
    Among::new("y", 1, 0, 12),
    Among::new("á", 1, 0, 7),
    Among::new("é", 1, 0, 8),
    Among::new("í", 1, 0, 9),
    Among::new("ó", 1, 0, 10),
    Among::new("ú", 1, 0, 11),
];

const A_1: &[Among] = &[
    Among::new("as", 2, -1, -1),
    Among::new("i", 1, -1, -1),
    Among::new("is", 2, 1, -1),
    Among::new("os", 2, -1, -1),
    Among::new("u", 1, -1, -1),
    Among::new("us", 2, 4, -1),
];

const A_2: &[Among] = &[
    Among::new("ci", 2, -1, -1),
    Among::new("gi", 2, -1, -1),
    Among::new("hi", 2, -1, -1),
    Among::new("li", 2, -1, -1),
    Among::new("ili", 3, 3, -1),
    Among::new("ŝli", 3, 3, -1),
    Among::new("mi", 2, -1, -1),
    Among::new("ni", 2, -1, -1),
    Among::new("oni", 3, 7, -1),
    Among::new("ri", 2, -1, -1),
    Among::new("si", 2, -1, -1),
    Among::new("vi", 2, -1, -1),
    Among::new("ivi", 3, 11, -1),
    Among::new("ĝi", 2, -1, -1),
    Among::new("ŝi", 2, -1, -1),
    Among::new("iŝi", 3, 14, -1),
    Among::new("malŝi", 5, 14, -1),
];

const A_3: &[Among] = &[
    Among::new("amb", 3, -1, -1),
    Among::new("bald", 4, -1, -1),
    Among::new("malbald", 7, 1, -1),
    Among::new("morg", 4, -1, -1),
    Among::new("postmorg", 8, 3, -1),
    Among::new("adi", 3, -1, -1),
    Among::new("hodi", 4, -1, -1),
    Among::new("ank", 3, -1, -1),
    Among::new("ĉirk", 4, -1, -1),
    Among::new("tutĉirk", 7, 8, -1),
    Among::new("presk", 5, -1, -1),
    Among::new("almen", 5, -1, -1),
    Among::new("apen", 4, -1, -1),
    Among::new("hier", 4, -1, -1),
    Among::new("antaŭhier", 9, 13, -1),
    Among::new("malgr", 5, -1, -1),
    Among::new("ankor", 5, -1, -1),
    Among::new("kontr", 5, -1, -1),
    Among::new("anstat", 6, -1, -1),
    Among::new("kvaz", 4, -1, -1),
];

const A_4: &[Among] = &[Among::new("aliu", 4, -1, -1), Among::new("unu", 3, -1, -1)];

const A_5: &[Among] = &[
    Among::new("aha", 3, -1, -1),
    Among::new("haha", 4, 0, -1),
    Among::new("haleluja", 8, -1, -1),
    Among::new("hola", 4, -1, -1),
    Among::new("hosana", 6, -1, -1),
    Among::new("maltra", 6, -1, -1),
    Among::new("hura", 4, -1, -1),
    Among::new("ĥaĥa", 4, -1, -1),
    Among::new("ekde", 4, -1, -1),
    Among::new("elde", 4, -1, -1),
    Among::new("disde", 5, -1, -1),
    Among::new("ehe", 3, -1, -1),
    Among::new("maltre", 6, -1, -1),
    Among::new("dirlididi", 9, -1, -1),
    Among::new("malpli", 6, -1, -1),
    Among::new("malĉi", 5, -1, -1),
    Among::new("malkaj", 6, -1, -1),
    Among::new("amen", 4, -1, -1),
    Among::new("tamen", 5, 17, -1),
    Among::new("oho", 3, -1, -1),
    Among::new("maltro", 6, -1, -1),
    Among::new("minus", 5, -1, -1),
    Among::new("uhu", 3, -1, -1),
    Among::new("muu", 3, -1, -1),
];

const A_6: &[Among] = &[
    Among::new("tri", 3, -1, -1),
    Among::new("du", 2, -1, -1),
    Among::new("unu", 3, -1, -1),
];

const A_7: &[Among] = &[Among::new("dek", 3, -1, -1), Among::new("cent", 4, -1, -1)];

const A_8: &[Among] = &[
    Among::new("k", 1, -1, -1),
    Among::new("kelk", 4, 0, -1),
    Among::new("nen", 3, -1, -1),
    Among::new("t", 1, -1, -1),
    Among::new("mult", 4, 3, -1),
    Among::new("samt", 4, 3, -1),
    Among::new("ĉ", 1, -1, -1),
];

const A_9: &[Among] = &[
    Among::new("a", 1, -1, -1),
    Among::new("e", 1, -1, -1),
    Among::new("i", 1, -1, -1),
    Among::new("j", 1, -1, 1),
    Among::new("aj", 2, 3, -1),
    Among::new("oj", 2, 3, -1),
    Among::new("n", 1, -1, 1),
    Among::new("an", 2, 6, -1),
    Among::new("en", 2, 6, -1),
    Among::new("jn", 2, 6, 1),
    Among::new("ajn", 3, 9, -1),
    Among::new("ojn", 3, 9, -1),
    Among::new("on", 2, 6, -1),
    Among::new("o", 1, -1, -1),
    Among::new("as", 2, -1, -1),
    Among::new("is", 2, -1, -1),
    Among::new("os", 2, -1, -1),
    Among::new("us", 2, -1, -1),
    Among::new("u", 1, -1, -1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut B_foreign: bool;
    let mut v_2: isize;
    let mut among_var: isize;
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
    v_1 = m.cursor;
    B_foreign = false;
    'repeat1: loop {
        v_2 = m.cursor;
        'lab0_2: {
            m.bra = m.cursor;
            among_var = m.find_among(A_0)?;
            m.ket = m.cursor;
            if among_var == 1 {
                m.slice_from("ĉ")?;
            } else {
                if among_var == 2 {
                    m.slice_from("ĝ")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("ĥ")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("ĵ")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("ŝ")?;
                            } else {
                                if among_var == 6 {
                                    m.slice_from("ŭ")?;
                                } else {
                                    if among_var == 7 {
                                        m.slice_from("a")?;
                                        B_foreign = true;
                                    } else {
                                        if among_var == 8 {
                                            m.slice_from("e")?;
                                            B_foreign = true;
                                        } else {
                                            if among_var == 9 {
                                                m.slice_from("i")?;
                                                B_foreign = true;
                                            } else {
                                                if among_var == 10 {
                                                    m.slice_from("o")?;
                                                    B_foreign = true;
                                                } else {
                                                    if among_var == 11 {
                                                        m.slice_from("u")?;
                                                        B_foreign = true;
                                                    } else {
                                                        if among_var == 12 {
                                                            B_foreign = true;
                                                        } else {
                                                            if among_var == 13 {
                                                                B_foreign = false;
                                                            } else {
                                                                if m.cursor >= m.limit {
                                                                    break 'lab0_2;
                                                                }
                                                                m.cursor += 1;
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
            continue 'repeat1;
        }
        m.cursor = v_2;
        break 'repeat1;
    }
    if B_foreign {
        return Ok(false);
    }
    m.cursor = v_1;
    v_3 = m.cursor;
    'lab0_3: {
        m.bra = m.cursor;
        if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
            break 'lab0_3;
        }
        m.cursor += 1;
        m.ket = m.cursor;
        if !m.eq_s("st")? {
            break 'lab0_3;
        }
        if m.find_among(A_1)? == 0 {
            break 'lab0_3;
        }
        if m.cursor < m.limit {
            break 'lab0_3;
        }
        m.slice_from("e")?;
    }
    m.cursor = v_3;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_4 = m.limit - m.cursor;
    'lab0_4: {
        m.ket = m.cursor;
        v_5 = m.limit - m.cursor;
        'lab1_5: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                m.cursor = m.limit - v_5;
                break 'lab1_5;
            }
            m.cursor -= 1;
        }
        m.bra = m.cursor;
        if m.find_among_b(A_2)? == 0 {
            break 'lab0_4;
        }
        'repeat6: {
            'lab1_7: {
                if m.cursor > m.limit_backward {
                    break 'lab1_7;
                }
                break 'repeat6;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                break 'lab0_4;
            }
            m.cursor -= 1;
        }
        m.slice_from("")?;
        return Ok(false);
    }
    m.cursor = m.limit - v_4;
    v_6 = m.limit - m.cursor;
    'lab0_8: {
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            break 'lab0_8;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        'repeat9: {
            v_7 = m.limit - m.cursor;
            'lab1_10: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'l' {
                    break 'lab1_10;
                }
                m.cursor -= 1;
                if m.cursor > m.limit_backward {
                    break 'lab1_10;
                }
                m.slice_from("a")?;
                break 'repeat9;
            }
            m.cursor = m.limit - v_7;
            'lab1_11: {
                if !m.eq_s_b("un")? {
                    break 'lab1_11;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_11;
                }
                m.slice_from("u")?;
                break 'repeat9;
            }
            m.cursor = m.limit - v_7;
            'lab1_12: {
                if m.find_among_b(A_3)? == 0 {
                    break 'lab1_12;
                }
                'repeat13: {
                    'lab2_14: {
                        if m.cursor > m.limit_backward {
                            break 'lab2_14;
                        }
                        break 'repeat13;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                        break 'lab1_12;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("aŭ")?;
                break 'repeat9;
            }
            m.cursor = m.limit - v_7;
            m.slice_from("o")?;
        }
    }
    m.cursor = m.limit - v_6;
    v_8 = m.limit - m.cursor;
    'lab0_15: {
        m.ket = m.cursor;
        m.bra = m.cursor;
        v_9 = m.limit - m.cursor;
        'repeat16: {
            v_10 = m.limit - m.cursor;
            'lab1_17: {
                v_11 = m.limit - m.cursor;
                'lab2_18: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                        m.cursor = m.limit - v_11;
                        break 'lab2_18;
                    }
                    m.cursor -= 1;
                }
                m.bra = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                    break 'lab1_17;
                }
                m.cursor -= 1;
                break 'repeat16;
            }
            m.cursor = m.limit - v_10;
            v_12 = m.limit - m.cursor;
            'lab1_19: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                    m.cursor = m.limit - v_12;
                    break 'lab1_19;
                }
                m.cursor -= 1;
            }
            v_13 = m.limit - m.cursor;
            'lab1_20: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'j' {
                    m.cursor = m.limit - v_13;
                    break 'lab1_20;
                }
                m.cursor -= 1;
            }
            m.bra = m.cursor;
            if !m.in_grouping_b(&G_AOU)? {
                break 'lab0_15;
            }
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
            break 'lab0_15;
        }
        m.cursor -= 1;
        v_14 = m.limit - m.cursor;
        'lab1_21: {
            if m.find_among_b(A_8)? == 0 {
                m.cursor = m.limit - v_14;
                break 'lab1_21;
            }
        }
        'repeat22: {
            'lab1_23: {
                if m.cursor > m.limit_backward {
                    break 'lab1_23;
                }
                break 'repeat22;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                break 'lab0_15;
            }
            m.cursor -= 1;
        }
        m.cursor = m.limit - v_9;
        m.slice_from("")?;
        return Ok(false);
    }
    m.cursor = m.limit - v_8;
    v_15 = m.limit - m.cursor;
    'lab0_24: {
        if m.find_among_b(A_5)? == 0 {
            break 'lab0_24;
        }
        'repeat25: {
            'lab1_26: {
                if m.cursor > m.limit_backward {
                    break 'lab1_26;
                }
                break 'repeat25;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                break 'lab0_24;
            }
            m.cursor -= 1;
        }
        return Ok(false);
    }
    m.cursor = m.limit - v_15;
    v_16 = m.limit - m.cursor;
    'lab0_27: {
        if m.find_among_b(A_6)? == 0 {
            break 'lab0_27;
        }
        if m.find_among_b(A_7)? == 0 {
            break 'lab0_27;
        }
        return Ok(false);
    }
    m.cursor = m.limit - v_16;
    v_17 = m.limit - m.cursor;
    'lab0_28: {
        m.ket = m.cursor;
        v_18 = m.limit - m.cursor;
        'lab1_29: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                m.cursor = m.limit - v_18;
                break 'lab1_29;
            }
            m.cursor -= 1;
        }
        v_19 = m.limit - m.cursor;
        'lab1_30: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'j' {
                m.cursor = m.limit - v_19;
                break 'lab1_30;
            }
            m.cursor -= 1;
        }
        m.bra = m.cursor;
        if m.find_among_b(A_4)? == 0 {
            break 'lab0_28;
        }
        'repeat31: {
            'lab1_32: {
                if m.cursor > m.limit_backward {
                    break 'lab1_32;
                }
                break 'repeat31;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                break 'lab0_28;
            }
            m.cursor -= 1;
        }
        m.slice_from("")?;
        return Ok(false);
    }
    m.cursor = m.limit - v_17;
    v_20 = m.limit - m.cursor;
    'repeat33: {
        v_21 = m.limit - m.cursor;
        'lab0_34: {
            'repeat35: for _ in 0..2 {
                if !m.go_out_grouping_b(&G_VOWEL)? {
                    break 'lab0_34;
                }
                m.cursor -= 1;
            }
            break 'repeat33;
        }
        m.cursor = m.limit - v_21;
        'lab0_36: {
            'repeat37: loop {
                'lab1_38: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                        break 'lab1_38;
                    }
                    m.cursor -= 1;
                    break 'repeat37;
                }
                if m.cursor <= m.limit_backward {
                    break 'lab0_36;
                }
                m.cursor -= 1;
            }
            if m.cursor <= m.limit_backward {
                break 'lab0_36;
            }
            m.cursor -= 1;
            break 'repeat33;
        }
        m.cursor = m.limit - v_21;
        if !m.go_out_grouping_b(&G_DIGIT)? {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    m.cursor = m.limit - v_20;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_9)?;
    if among_var == 0 {
        return Ok(false);
    }
    if among_var == 1 {
        v_22 = m.limit - m.cursor;
        'repeat39: {
            'lab0_40: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
                    break 'lab0_40;
                }
                m.cursor -= 1;
                break 'repeat39;
            }
            if !m.in_grouping_b(&G_DIGIT)? {
                return Ok(false);
            }
        }
        m.cursor = m.limit - v_22;
    }
    v_23 = m.limit - m.cursor;
    'lab0_41: {
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '-' {
            m.cursor = m.limit - v_23;
            break 'lab0_41;
        }
        m.cursor -= 1;
    }
    m.bra = m.cursor;
    m.slice_from("")?;
    m.cursor = m.limit_backward;
    return Ok(true);
}
