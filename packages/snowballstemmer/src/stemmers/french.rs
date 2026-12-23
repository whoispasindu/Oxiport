//! Translated from `french_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(
    0x2208222000000000000000000000000,
    &['à', 'â', 'è', 'é', 'ê', 'ë', 'î', 'ï', 'ô', 'ù', 'û'],
);

const G_OUX_ENDING: Grouping = Grouping::new(0x15504000000000000000000000000, &[]);

const G_ELISION_CHAR: Grouping = Grouping::new(0x4187418000000000000000000000000, &[]);

const G_KEEP_WITH_S: Grouping = Grouping::new(0x288202000000000000000000000000, &['è']);

const A_0: &[Among] = &[
    Among::new("col", 3, -1, -1),
    Among::new("ni", 2, -1, 1),
    Among::new("par", 3, -1, -1),
    Among::new("tap", 3, -1, -1),
];

const A_1: &[Among] = &[
    Among::new("", 0, -1, 7),
    Among::new("H", 1, 0, 6),
    Among::new("He", 2, 1, 4),
    Among::new("Hi", 2, 1, 5),
    Among::new("I", 1, 0, 1),
    Among::new("U", 1, 0, 2),
    Among::new("Y", 1, 0, 3),
];

const A_2: &[Among] = &[
    Among::new("iqU", 3, -1, 3),
    Among::new("abl", 3, -1, 3),
    Among::new("Ièr", 3, -1, 4),
    Among::new("ièr", 3, -1, 4),
    Among::new("eus", 3, -1, 2),
    Among::new("iv", 2, -1, 1),
];

const A_3: &[Among] = &[
    Among::new("ic", 2, -1, 2),
    Among::new("abil", 4, -1, 1),
    Among::new("iv", 2, -1, 3),
];

const A_4: &[Among] = &[
    Among::new("iqUe", 4, -1, 1),
    Among::new("atrice", 6, -1, 2),
    Among::new("ance", 4, -1, 1),
    Among::new("ence", 4, -1, 5),
    Among::new("logie", 5, -1, 3),
    Among::new("able", 4, -1, 1),
    Among::new("isme", 4, -1, 1),
    Among::new("euse", 4, -1, 12),
    Among::new("iste", 4, -1, 1),
    Among::new("ive", 3, -1, 8),
    Among::new("if", 2, -1, 8),
    Among::new("usion", 5, -1, 4),
    Among::new("ation", 5, -1, 2),
    Among::new("ution", 5, -1, 4),
    Among::new("ateur", 5, -1, 2),
    Among::new("iqUes", 5, -1, 1),
    Among::new("atrices", 7, -1, 2),
    Among::new("ances", 5, -1, 1),
    Among::new("ences", 5, -1, 5),
    Among::new("logies", 6, -1, 3),
    Among::new("ables", 5, -1, 1),
    Among::new("ismes", 5, -1, 1),
    Among::new("euses", 5, -1, 12),
    Among::new("istes", 5, -1, 1),
    Among::new("ives", 4, -1, 8),
    Among::new("ifs", 3, -1, 8),
    Among::new("usions", 6, -1, 4),
    Among::new("ations", 6, -1, 2),
    Among::new("utions", 6, -1, 4),
    Among::new("ateurs", 6, -1, 2),
    Among::new("ments", 5, -1, 16),
    Among::new("ements", 6, 30, 6),
    Among::new("issements", 9, 31, 13),
    Among::new("ités", 4, -1, 7),
    Among::new("ment", 4, -1, 16),
    Among::new("ement", 5, 34, 6),
    Among::new("issement", 8, 35, 13),
    Among::new("amment", 6, 34, 14),
    Among::new("emment", 6, 34, 15),
    Among::new("aux", 3, -1, 10),
    Among::new("eaux", 4, 39, 9),
    Among::new("eux", 3, -1, 1),
    Among::new("oux", 3, -1, 11),
    Among::new("ité", 3, -1, 7),
];

const A_5: &[Among] = &[
    Among::new("ira", 3, -1, 1),
    Among::new("ie", 2, -1, 1),
    Among::new("isse", 4, -1, 1),
    Among::new("issante", 7, -1, 1),
    Among::new("i", 1, -1, 1),
    Among::new("irai", 4, 4, 1),
    Among::new("ir", 2, -1, 1),
    Among::new("iras", 4, -1, 1),
    Among::new("ies", 3, -1, 1),
    Among::new("îmes", 4, -1, 1),
    Among::new("isses", 5, -1, 1),
    Among::new("issantes", 8, -1, 1),
    Among::new("îtes", 4, -1, 1),
    Among::new("is", 2, -1, 1),
    Among::new("irais", 5, 13, 1),
    Among::new("issais", 6, 13, 1),
    Among::new("irions", 6, -1, 1),
    Among::new("issions", 7, -1, 1),
    Among::new("irons", 5, -1, 1),
    Among::new("issons", 6, -1, 1),
    Among::new("issants", 7, -1, 1),
    Among::new("it", 2, -1, 1),
    Among::new("irait", 5, 21, 1),
    Among::new("issait", 6, 21, 1),
    Among::new("issant", 6, -1, 1),
    Among::new("iraIent", 7, -1, 1),
    Among::new("issaIent", 8, -1, 1),
    Among::new("irent", 5, -1, 1),
    Among::new("issent", 6, -1, 1),
    Among::new("iront", 5, -1, 1),
    Among::new("ît", 2, -1, 1),
    Among::new("iriez", 5, -1, 1),
    Among::new("issiez", 6, -1, 1),
    Among::new("irez", 4, -1, 1),
    Among::new("issez", 5, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("al", 2, -1, 1),
    Among::new("épl", 3, -1, -1),
    Among::new("auv", 3, -1, -1),
];

const A_7: &[Among] = &[
    Among::new("a", 1, -1, 3),
    Among::new("era", 3, 0, 2),
    Among::new("aise", 4, -1, 4),
    Among::new("asse", 4, -1, 3),
    Among::new("ante", 4, -1, 3),
    Among::new("ée", 2, -1, 2),
    Among::new("ai", 2, -1, 3),
    Among::new("erai", 4, 6, 2),
    Among::new("er", 2, -1, 2),
    Among::new("as", 2, -1, 3),
    Among::new("eras", 4, 9, 2),
    Among::new("âmes", 4, -1, 3),
    Among::new("aises", 5, -1, 4),
    Among::new("asses", 5, -1, 3),
    Among::new("antes", 5, -1, 3),
    Among::new("âtes", 4, -1, 3),
    Among::new("ées", 3, -1, 2),
    Among::new("ais", 3, -1, 4),
    Among::new("eais", 4, 17, 2),
    Among::new("erais", 5, 17, 2),
    Among::new("ions", 4, -1, 1),
    Among::new("erions", 6, 20, 2),
    Among::new("assions", 7, 20, 3),
    Among::new("erons", 5, -1, 2),
    Among::new("ants", 4, -1, 3),
    Among::new("és", 2, -1, 2),
    Among::new("ait", 3, -1, 3),
    Among::new("erait", 5, 26, 2),
    Among::new("ant", 3, -1, 3),
    Among::new("aIent", 5, -1, 3),
    Among::new("eraIent", 7, 29, 2),
    Among::new("èrent", 5, -1, 2),
    Among::new("assent", 6, -1, 3),
    Among::new("eront", 5, -1, 2),
    Among::new("ât", 2, -1, 3),
    Among::new("ez", 2, -1, 2),
    Among::new("iez", 3, 35, 2),
    Among::new("eriez", 5, 36, 2),
    Among::new("assiez", 6, 36, 3),
    Among::new("erez", 4, 35, 2),
    Among::new("é", 1, -1, 2),
];

const A_8: &[Among] = &[
    Among::new("e", 1, -1, 3),
    Among::new("Ière", 4, 0, 2),
    Among::new("ière", 4, 0, 2),
    Among::new("ion", 3, -1, 1),
    Among::new("Ier", 3, -1, 2),
    Among::new("ier", 3, -1, 2),
];

const A_9: &[Among] = &[
    Among::new("ell", 3, -1, -1),
    Among::new("eill", 4, -1, -1),
    Among::new("enn", 3, -1, -1),
    Among::new("onn", 3, -1, -1),
    Among::new("ett", 3, -1, -1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut I_pV: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut among_var: isize;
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
    let mut v_24: isize;
    let mut v_26: isize;
    let mut v_28: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_31: isize;
    let mut v_32: isize;
    let mut v_33: isize;
    let mut v_34: isize;
    let mut v_36: isize;
    let mut v_37: isize;
    let mut v_38: isize;
    let mut v_39: isize;
    let mut v_40: isize;
    let mut v_41: isize;
    let mut v_42: isize;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        'repeat2: {
            'lab1_3: {
                if !m.in_grouping(&G_ELISION_CHAR)? {
                    break 'lab1_3;
                }
                break 'repeat2;
            }
            if !m.eq_s("qu")? {
                break 'lab0_1;
            }
        }
        if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
            break 'lab0_1;
        }
        m.cursor += 1;
        m.ket = m.cursor;
        if m.cursor >= m.limit {
            break 'lab0_1;
        }
        m.slice_from("")?;
    }
    m.cursor = v_1;
    v_2 = m.cursor;
    'lab0_4: {
        'repeat5: loop {
            v_3 = m.cursor;
            'lab1_6: {
                'repeat7: loop {
                    v_4 = m.cursor;
                    'lab2_8: {
                        'repeat9: {
                            v_5 = m.cursor;
                            'lab3_10: {
                                if !m.in_grouping(&G_V)? {
                                    break 'lab3_10;
                                }
                                m.bra = m.cursor;
                                'repeat11: {
                                    v_6 = m.cursor;
                                    'lab4_12: {
                                        if m.cursor == m.limit || m.char_at(m.cursor)? != 'u' {
                                            break 'lab4_12;
                                        }
                                        m.cursor += 1;
                                        m.ket = m.cursor;
                                        if !m.in_grouping(&G_V)? {
                                            break 'lab4_12;
                                        }
                                        m.slice_from("U")?;
                                        break 'repeat11;
                                    }
                                    m.cursor = v_6;
                                    'lab4_13: {
                                        if m.cursor == m.limit || m.char_at(m.cursor)? != 'i' {
                                            break 'lab4_13;
                                        }
                                        m.cursor += 1;
                                        m.ket = m.cursor;
                                        if !m.in_grouping(&G_V)? {
                                            break 'lab4_13;
                                        }
                                        m.slice_from("I")?;
                                        break 'repeat11;
                                    }
                                    m.cursor = v_6;
                                    if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                                        break 'lab3_10;
                                    }
                                    m.cursor += 1;
                                    m.ket = m.cursor;
                                    m.slice_from("Y")?;
                                }
                                break 'repeat9;
                            }
                            m.cursor = v_5;
                            'lab3_14: {
                                m.bra = m.cursor;
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'ë' {
                                    break 'lab3_14;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                m.slice_from("He")?;
                                break 'repeat9;
                            }
                            m.cursor = v_5;
                            'lab3_15: {
                                m.bra = m.cursor;
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'ï' {
                                    break 'lab3_15;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                m.slice_from("Hi")?;
                                break 'repeat9;
                            }
                            m.cursor = v_5;
                            'lab3_16: {
                                m.bra = m.cursor;
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                                    break 'lab3_16;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                if !m.in_grouping(&G_V)? {
                                    break 'lab3_16;
                                }
                                m.slice_from("Y")?;
                                break 'repeat9;
                            }
                            m.cursor = v_5;
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'q' {
                                break 'lab2_8;
                            }
                            m.cursor += 1;
                            m.bra = m.cursor;
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'u' {
                                break 'lab2_8;
                            }
                            m.cursor += 1;
                            m.ket = m.cursor;
                            m.slice_from("U")?;
                        }
                        m.cursor = v_4;
                        break 'repeat7;
                    }
                    m.cursor = v_4;
                    if m.cursor >= m.limit {
                        break 'lab1_6;
                    }
                    m.cursor += 1;
                }
                continue 'repeat5;
            }
            m.cursor = v_3;
            break 'repeat5;
        }
    }
    m.cursor = v_2;
    'lab0_17: {
        I_pV = m.limit;
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_7 = m.cursor;
        'lab1_18: {
            'repeat19: {
                v_8 = m.cursor;
                'lab2_20: {
                    if !m.in_grouping(&G_V)? {
                        break 'lab2_20;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab2_20;
                    }
                    if m.cursor >= m.limit {
                        break 'lab2_20;
                    }
                    m.cursor += 1;
                    break 'repeat19;
                }
                m.cursor = v_8;
                'lab2_21: {
                    among_var = m.find_among(A_0)?;
                    if among_var == 0 {
                        break 'lab2_21;
                    }
                    if among_var == 1 {
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_21;
                        }
                    }
                    break 'repeat19;
                }
                m.cursor = v_8;
                if m.cursor >= m.limit {
                    break 'lab1_18;
                }
                m.cursor += 1;
                if !m.go_out_grouping(&G_V)? {
                    break 'lab1_18;
                }
                m.cursor += 1;
            }
            I_pV = m.cursor;
        }
        m.cursor = v_7;
        v_9 = m.cursor;
        'lab1_22: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_9;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_10 = m.limit - m.cursor;
    'lab0_23: {
        'repeat24: {
            v_11 = m.limit - m.cursor;
            'lab1_25: {
                v_12 = m.limit - m.cursor;
                'repeat26: {
                    v_13 = m.limit - m.cursor;
                    'lab2_27: {
                        m.ket = m.cursor;
                        among_var = m.find_among_b(A_4)?;
                        if among_var == 0 {
                            break 'lab2_27;
                        }
                        m.bra = m.cursor;
                        if among_var == 1 {
                            if I_p2 > m.cursor {
                                break 'lab2_27;
                            }
                            m.slice_from("")?;
                        } else {
                            if among_var == 2 {
                                if I_p2 > m.cursor {
                                    break 'lab2_27;
                                }
                                m.slice_from("")?;
                                v_14 = m.limit - m.cursor;
                                'lab3_28: {
                                    m.ket = m.cursor;
                                    if !m.eq_s_b("ic")? {
                                        m.cursor = m.limit - v_14;
                                        break 'lab3_28;
                                    }
                                    m.bra = m.cursor;
                                    'repeat29: {
                                        v_15 = m.limit - m.cursor;
                                        'lab4_30: {
                                            if I_p2 > m.cursor {
                                                break 'lab4_30;
                                            }
                                            m.slice_from("")?;
                                            break 'repeat29;
                                        }
                                        m.cursor = m.limit - v_15;
                                        m.slice_from("iqU")?;
                                    }
                                }
                            } else {
                                if among_var == 3 {
                                    if I_p2 > m.cursor {
                                        break 'lab2_27;
                                    }
                                    m.slice_from("log")?;
                                } else {
                                    if among_var == 4 {
                                        if I_p2 > m.cursor {
                                            break 'lab2_27;
                                        }
                                        m.slice_from("u")?;
                                    } else {
                                        if among_var == 5 {
                                            if I_p2 > m.cursor {
                                                break 'lab2_27;
                                            }
                                            m.slice_from("ent")?;
                                        } else {
                                            if among_var == 6 {
                                                if I_pV > m.cursor {
                                                    break 'lab2_27;
                                                }
                                                m.slice_from("")?;
                                                v_16 = m.limit - m.cursor;
                                                'lab3_31: {
                                                    m.ket = m.cursor;
                                                    among_var = m.find_among_b(A_2)?;
                                                    if among_var == 0 {
                                                        m.cursor = m.limit - v_16;
                                                        break 'lab3_31;
                                                    }
                                                    m.bra = m.cursor;
                                                    if among_var == 1 {
                                                        if I_p2 > m.cursor {
                                                            m.cursor = m.limit - v_16;
                                                            break 'lab3_31;
                                                        }
                                                        m.slice_from("")?;
                                                        m.ket = m.cursor;
                                                        if !m.eq_s_b("at")? {
                                                            m.cursor = m.limit - v_16;
                                                            break 'lab3_31;
                                                        }
                                                        m.bra = m.cursor;
                                                        if I_p2 > m.cursor {
                                                            m.cursor = m.limit - v_16;
                                                            break 'lab3_31;
                                                        }
                                                        m.slice_from("")?;
                                                    } else {
                                                        if among_var == 2 {
                                                            'repeat32: {
                                                                v_17 = m.limit - m.cursor;
                                                                'lab4_33: {
                                                                    if I_p2 > m.cursor {
                                                                        break 'lab4_33;
                                                                    }
                                                                    m.slice_from("")?;
                                                                    break 'repeat32;
                                                                }
                                                                m.cursor = m.limit - v_17;
                                                                if I_p1 > m.cursor {
                                                                    m.cursor = m.limit - v_16;
                                                                    break 'lab3_31;
                                                                }
                                                                m.slice_from("eux")?;
                                                            }
                                                        } else {
                                                            if among_var == 3 {
                                                                if I_p2 > m.cursor {
                                                                    m.cursor = m.limit - v_16;
                                                                    break 'lab3_31;
                                                                }
                                                                m.slice_from("")?;
                                                            } else {
                                                                if I_pV > m.cursor {
                                                                    m.cursor = m.limit - v_16;
                                                                    break 'lab3_31;
                                                                }
                                                                m.slice_from("i")?;
                                                            }
                                                        }
                                                    }
                                                }
                                            } else {
                                                if among_var == 7 {
                                                    if I_p2 > m.cursor {
                                                        break 'lab2_27;
                                                    }
                                                    m.slice_from("")?;
                                                    v_18 = m.limit - m.cursor;
                                                    'lab3_34: {
                                                        m.ket = m.cursor;
                                                        among_var = m.find_among_b(A_3)?;
                                                        if among_var == 0 {
                                                            m.cursor = m.limit - v_18;
                                                            break 'lab3_34;
                                                        }
                                                        m.bra = m.cursor;
                                                        if among_var == 1 {
                                                            'repeat35: {
                                                                v_19 = m.limit - m.cursor;
                                                                'lab4_36: {
                                                                    if I_p2 > m.cursor {
                                                                        break 'lab4_36;
                                                                    }
                                                                    m.slice_from("")?;
                                                                    break 'repeat35;
                                                                }
                                                                m.cursor = m.limit - v_19;
                                                                m.slice_from("abl")?;
                                                            }
                                                        } else {
                                                            if among_var == 2 {
                                                                'repeat37: {
                                                                    v_20 = m.limit - m.cursor;
                                                                    'lab4_38: {
                                                                        if I_p2 > m.cursor {
                                                                            break 'lab4_38;
                                                                        }
                                                                        m.slice_from("")?;
                                                                        break 'repeat37;
                                                                    }
                                                                    m.cursor = m.limit - v_20;
                                                                    m.slice_from("iqU")?;
                                                                }
                                                            } else {
                                                                if I_p2 > m.cursor {
                                                                    m.cursor = m.limit - v_18;
                                                                    break 'lab3_34;
                                                                }
                                                                m.slice_from("")?;
                                                            }
                                                        }
                                                    }
                                                } else {
                                                    if among_var == 8 {
                                                        if I_p2 > m.cursor {
                                                            break 'lab2_27;
                                                        }
                                                        m.slice_from("")?;
                                                        v_21 = m.limit - m.cursor;
                                                        'lab3_39: {
                                                            m.ket = m.cursor;
                                                            if !m.eq_s_b("at")? {
                                                                m.cursor = m.limit - v_21;
                                                                break 'lab3_39;
                                                            }
                                                            m.bra = m.cursor;
                                                            if I_p2 > m.cursor {
                                                                m.cursor = m.limit - v_21;
                                                                break 'lab3_39;
                                                            }
                                                            m.slice_from("")?;
                                                            m.ket = m.cursor;
                                                            if !m.eq_s_b("ic")? {
                                                                m.cursor = m.limit - v_21;
                                                                break 'lab3_39;
                                                            }
                                                            m.bra = m.cursor;
                                                            'repeat40: {
                                                                v_22 = m.limit - m.cursor;
                                                                'lab4_41: {
                                                                    if I_p2 > m.cursor {
                                                                        break 'lab4_41;
                                                                    }
                                                                    m.slice_from("")?;
                                                                    break 'repeat40;
                                                                }
                                                                m.cursor = m.limit - v_22;
                                                                m.slice_from("iqU")?;
                                                            }
                                                        }
                                                    } else {
                                                        if among_var == 9 {
                                                            m.slice_from("eau")?;
                                                        } else {
                                                            if among_var == 10 {
                                                                if I_p1 > m.cursor {
                                                                    break 'lab2_27;
                                                                }
                                                                m.slice_from("al")?;
                                                            } else {
                                                                if among_var == 11 {
                                                                    if !m.in_grouping_b(
                                                                        &G_OUX_ENDING,
                                                                    )? {
                                                                        break 'lab2_27;
                                                                    }
                                                                    m.slice_from("ou")?;
                                                                } else {
                                                                    if among_var == 12 {
                                                                        'repeat42: {
                                                                            v_23 =
                                                                                m.limit - m.cursor;
                                                                            'lab3_43: {
                                                                                if I_p2 > m.cursor {
                                                                                    break 'lab3_43;
                                                                                }
                                                                                m.slice_from("")?;
                                                                                break 'repeat42;
                                                                            }
                                                                            m.cursor =
                                                                                m.limit - v_23;
                                                                            if I_p1 > m.cursor {
                                                                                break 'lab2_27;
                                                                            }
                                                                            m.slice_from("eux")?;
                                                                        }
                                                                    } else {
                                                                        if among_var == 13 {
                                                                            if I_p1 > m.cursor {
                                                                                break 'lab2_27;
                                                                            }
                                                                            if !m.out_grouping_b(
                                                                                &G_V,
                                                                            )? {
                                                                                break 'lab2_27;
                                                                            }
                                                                            m.slice_from("")?;
                                                                        } else {
                                                                            if among_var == 14 {
                                                                                if I_pV > m.cursor {
                                                                                    break 'lab2_27;
                                                                                }
                                                                                m.slice_from(
                                                                                    "ant",
                                                                                )?;
                                                                                break 'lab2_27;
                                                                            } else {
                                                                                if among_var == 15 {
                                                                                    if I_pV
                                                                                        > m.cursor
                                                                                    {
                                                                                        break 'lab2_27;
                                                                                    }
                                                                                    m.slice_from(
                                                                                        "ent",
                                                                                    )?;
                                                                                    break 'lab2_27;
                                                                                } else {
                                                                                    v_24 = m.limit
                                                                                        - m.cursor;
                                                                                    if !m.in_grouping_b(&G_V)? {
break 'lab2_27;
}
                                                                                    if I_pV
                                                                                        > m.cursor
                                                                                    {
                                                                                        break 'lab2_27;
                                                                                    }
                                                                                    m.cursor = m
                                                                                        .limit
                                                                                        - v_24;
                                                                                    m.slice_from(
                                                                                        "",
                                                                                    )?;
                                                                                    break 'lab2_27;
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
                        break 'repeat26;
                    }
                    m.cursor = m.limit - v_13;
                    'lab2_44: {
                        if m.cursor < I_pV {
                            break 'lab2_44;
                        }
                        v_26 = m.limit_backward;
                        m.limit_backward = I_pV;
                        m.ket = m.cursor;
                        if m.find_among_b(A_5)? == 0 {
                            m.limit_backward = v_26;
                            break 'lab2_44;
                        }
                        m.bra = m.cursor;
                        'lab3_45: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'H' {
                                break 'lab3_45;
                            }
                            m.cursor -= 1;
                            m.limit_backward = v_26;
                            break 'lab2_44;
                        }
                        if !m.out_grouping_b(&G_V)? {
                            m.limit_backward = v_26;
                            break 'lab2_44;
                        }
                        m.slice_from("")?;
                        m.limit_backward = v_26;
                        break 'repeat26;
                    }
                    m.cursor = m.limit - v_13;
                    if m.cursor < I_pV {
                        break 'lab1_25;
                    }
                    v_28 = m.limit_backward;
                    m.limit_backward = I_pV;
                    m.ket = m.cursor;
                    among_var = m.find_among_b(A_7)?;
                    if among_var == 0 {
                        m.limit_backward = v_28;
                        break 'lab1_25;
                    }
                    m.bra = m.cursor;
                    m.limit_backward = v_28;
                    if among_var == 1 {
                        if I_p2 > m.cursor {
                            break 'lab1_25;
                        }
                        m.slice_from("")?;
                    } else {
                        if among_var == 2 {
                            m.slice_from("")?;
                        } else {
                            if among_var == 3 {
                                v_29 = m.limit - m.cursor;
                                'lab2_46: {
                                    if m.cursor <= m.limit_backward
                                        || m.char_at(m.cursor - 1)? != 'e'
                                    {
                                        m.cursor = m.limit - v_29;
                                        break 'lab2_46;
                                    }
                                    m.cursor -= 1;
                                    if I_pV > m.cursor {
                                        m.cursor = m.limit - v_29;
                                        break 'lab2_46;
                                    }
                                    m.bra = m.cursor;
                                }
                                m.slice_from("")?;
                            } else {
                                v_30 = m.limit - m.cursor;
                                'lab2_47: {
                                    among_var = m.find_among_b(A_6)?;
                                    if among_var == 0 {
                                        break 'lab2_47;
                                    }
                                    if among_var == 1 {
                                        if m.cursor <= m.limit_backward {
                                            break 'lab2_47;
                                        }
                                        m.cursor -= 1;
                                        if m.cursor > m.limit_backward {
                                            break 'lab2_47;
                                        }
                                    }
                                    break 'lab1_25;
                                }
                                m.cursor = m.limit - v_30;
                                m.slice_from("")?;
                            }
                        }
                    }
                }
                m.cursor = m.limit - v_12;
                v_31 = m.limit - m.cursor;
                'lab2_48: {
                    m.ket = m.cursor;
                    'repeat49: {
                        v_32 = m.limit - m.cursor;
                        'lab3_50: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'Y' {
                                break 'lab3_50;
                            }
                            m.cursor -= 1;
                            m.bra = m.cursor;
                            m.slice_from("i")?;
                            break 'repeat49;
                        }
                        m.cursor = m.limit - v_32;
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ç' {
                            m.cursor = m.limit - v_31;
                            break 'lab2_48;
                        }
                        m.cursor -= 1;
                        m.bra = m.cursor;
                        m.slice_from("c")?;
                    }
                }
                break 'repeat24;
            }
            m.cursor = m.limit - v_11;
            v_33 = m.limit - m.cursor;
            'lab1_51: {
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                    m.cursor = m.limit - v_33;
                    break 'lab1_51;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                v_34 = m.limit - m.cursor;
                'repeat52: {
                    'lab2_53: {
                        if !m.eq_s_b("Hi")? {
                            break 'lab2_53;
                        }
                        break 'repeat52;
                    }
                    if !m.out_grouping_b(&G_KEEP_WITH_S)? {
                        m.cursor = m.limit - v_33;
                        break 'lab1_51;
                    }
                }
                m.cursor = m.limit - v_34;
                m.slice_from("")?;
            }
            if m.cursor < I_pV {
                break 'lab0_23;
            }
            v_36 = m.limit_backward;
            m.limit_backward = I_pV;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_8)?;
            if among_var == 0 {
                m.limit_backward = v_36;
                break 'lab0_23;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_p2 > m.cursor {
                    m.limit_backward = v_36;
                    break 'lab0_23;
                }
                'repeat54: {
                    'lab1_55: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                            break 'lab1_55;
                        }
                        m.cursor -= 1;
                        break 'repeat54;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 't' {
                        m.limit_backward = v_36;
                        break 'lab0_23;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    m.slice_from("i")?;
                } else {
                    m.slice_from("")?;
                }
            }
            m.limit_backward = v_36;
        }
    }
    m.cursor = m.limit - v_10;
    v_37 = m.limit - m.cursor;
    'lab0_56: {
        v_38 = m.limit - m.cursor;
        if m.find_among_b(A_9)? == 0 {
            break 'lab0_56;
        }
        m.cursor = m.limit - v_38;
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward {
            break 'lab0_56;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_37;
    v_39 = m.limit - m.cursor;
    'lab0_57: {
        v_40 = 1;
        'repeat58: loop {
            'lab1_59: {
                if !m.out_grouping_b(&G_V)? {
                    break 'lab1_59;
                }
                v_40 -= 1;
                continue 'repeat58;
            }
            break 'repeat58;
        }
        if v_40 > 0 {
            break 'lab0_57;
        }
        m.ket = m.cursor;
        'repeat60: {
            'lab1_61: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'é' {
                    break 'lab1_61;
                }
                m.cursor -= 1;
                break 'repeat60;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'è' {
                break 'lab0_57;
            }
            m.cursor -= 1;
        }
        m.bra = m.cursor;
        m.slice_from("e")?;
    }
    m.cursor = m.limit - v_39;
    m.cursor = m.limit_backward;
    v_41 = m.cursor;
    'lab0_62: {
        'repeat63: loop {
            v_42 = m.cursor;
            'lab1_64: {
                m.bra = m.cursor;
                among_var = m.find_among(A_1)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("i")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("u")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("y")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("ë")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("ï")?;
                                } else {
                                    if among_var == 6 {
                                        m.slice_from("")?;
                                    } else {
                                        if m.cursor >= m.limit {
                                            break 'lab1_64;
                                        }
                                        m.cursor += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'repeat63;
            }
            m.cursor = v_42;
            break 'repeat63;
        }
    }
    m.cursor = v_41;
    return Ok(true);
}
