//! Translated from `czech_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(
    0x2208222000000000000000000000000,
    &['á', 'é', 'í', 'ó', 'ú', 'ý', 'ě', 'ů'],
);

const G_V_OR_SYLLABIC_C: Grouping = Grouping::new(
    0x2249222000000000000000000000000,
    &['á', 'é', 'í', 'ó', 'ú', 'ý', 'ě', 'ů'],
);

const G_EV_ENDING: Grouping = Grouping::new(0x4144900000000000000000000000000, &[]);

const G_ENV_ENDING: Grouping = Grouping::new(0x45d091c000000000000000000000000, &['č', 'š', 'ž']);

const A_0: &[Among] = &[
    Among::new("c", 1, -1, 1),
    Among::new("nc", 2, 0, -1),
    Among::new("ínc", 3, 1, 2),
    Among::new("avc", 3, 0, -1),
    Among::new("ovc", 3, 0, -1),
];

const AS_0: &[&str] = &["k", "ínk"];

const A_1: &[Among] = &[
    Among::new("c", 1, -1, 1),
    Among::new("nc", 2, 0, -1),
    Among::new("ínc", 3, 1, 2),
    Among::new("avc", 3, 0, -1),
    Among::new("ovc", 3, 0, -1),
    Among::new("čt", 2, -1, 3),
    Among::new("št", 2, -1, 4),
    Among::new("dešt", 4, 6, -1),
    Among::new("lešt", 4, 6, -1),
    Among::new("išt", 3, 6, -1),
    Among::new("poušt", 5, 6, -1),
    Among::new("ášt", 3, 6, -1),
    Among::new("íšt", 3, 6, -1),
];

const AS_1: &[&str] = &["k", "ínk", "ck", "sk"];

const A_2: &[Among] = &[
    Among::new("in", 2, -1, 2),
    Among::new("ov", 2, -1, 1),
    Among::new("ův", 2, -1, 1),
];

const A_3: &[Among] = &[
    Among::new("", 0, -1, 2),
    Among::new("l", 1, 0, 1),
    Among::new("tl", 2, 1, 2),
    Among::new("s", 1, 0, 1),
    Among::new("es", 2, 3, 2),
    Among::new("č", 1, 0, 1),
    Among::new("eč", 2, 5, 2),
    Among::new("ř", 1, 0, 1),
    Among::new("ž", 1, 0, 1),
];

const AS_3: &[&str] = &["", "et"];

const A_4: &[Among] = &[
    Among::new("obl", 3, -1, -1),
    Among::new("sn", 2, -1, -1),
    Among::new("dot", 3, -1, -1),
];

const A_5: &[Among] = &[
    Among::new("uc", 2, -1, -1),
    Among::new("h", 1, -1, -1),
    Among::new("ok", 2, -1, -1),
    Among::new("kar", 3, -1, -1),
    Among::new("č", 1, -1, -1),
];

const A_6: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("ama", 3, 0, 1),
    Among::new("ata", 3, 0, 1),
    Among::new("eb", 2, -1, 4),
    Among::new("ec", 2, -1, 5),
    Among::new("e", 1, -1, 2),
    Among::new("ete", 3, 5, 3),
    Among::new("ěte", 3, 5, 1),
    Among::new("ech", 3, -1, 2),
    Among::new("atech", 5, 8, 1),
    Among::new("ách", 3, -1, 1),
    Among::new("ích", 3, -1, 12),
    Among::new("ých", 3, -1, 1),
    Among::new("i", 1, -1, 12),
    Among::new("mi", 2, 13, 1),
    Among::new("ami", 3, 14, 1),
    Among::new("emi", 3, 14, 2),
    Among::new("ími", 3, 14, 12),
    Among::new("ými", 3, 14, 1),
    Among::new("ěmi", 3, 14, 1),
    Among::new("ťmi", 3, 14, 11),
    Among::new("eti", 3, 13, 3),
    Among::new("ěti", 3, 13, 1),
    Among::new("ovi", 3, 13, 1),
    Among::new("ek", 2, -1, 6),
    Among::new("ěk", 2, -1, 7),
    Among::new("em", 2, -1, 2),
    Among::new("etem", 4, 26, 3),
    Among::new("ětem", 4, 26, 1),
    Among::new("ám", 2, -1, 1),
    Among::new("ém", 2, -1, 1),
    Among::new("ím", 2, -1, 12),
    Among::new("ým", 2, -1, 1),
    Among::new("ěm", 2, -1, 1),
    Among::new("ům", 2, -1, 1),
    Among::new("atům", 4, 34, 1),
    Among::new("o", 1, -1, 1),
    Among::new("ého", 3, 36, 1),
    Among::new("ího", 3, 36, 12),
    Among::new("us", 2, -1, 1),
    Among::new("at", 2, -1, 1),
    Among::new("et", 2, -1, 9),
    Among::new("u", 1, -1, 1),
    Among::new("ému", 3, 42, 1),
    Among::new("ímu", 3, 42, 12),
    Among::new("ou", 2, 42, 1),
    Among::new("ev", 2, -1, 10),
    Among::new("y", 1, -1, 1),
    Among::new("aty", 3, 47, 1),
    Among::new("á", 1, -1, 1),
    Among::new("é", 1, -1, 1),
    Among::new("ové", 3, 50, 1),
    Among::new("í", 1, -1, 12),
    Among::new("ý", 1, -1, 1),
    Among::new("ě", 1, -1, 1),
    Among::new("eň", 2, -1, 8),
    Among::new("ť", 1, -1, 11),
    Among::new("ů", 1, -1, 1),
];

fn r_palatalise_e(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_0)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    if among_var > 0 {
        m.slice_from(pick(AS_0, among_var - 1)?)?;
    }
    return Ok(true);
}

fn r_palatalise_i(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_1)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    if among_var > 0 {
        m.slice_from(pick(AS_1, among_var - 1)?)?;
    }
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut I_x: isize;
    let mut I_p1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_5: isize;
    let mut among_var: isize;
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
    v_1 = m.cursor;
    if m.cursor + 3 > m.limit {
        return Ok(false);
    }
    m.cursor += 3;
    I_x = m.cursor;
    m.cursor = v_1;
    I_p1 = m.limit;
    v_2 = m.cursor;
    'lab0_1: {
        'repeat2: {
            'lab1_3: {
                if !m.in_grouping(&G_V)? {
                    break 'lab1_3;
                }
                break 'repeat2;
            }
            if m.cursor >= m.limit {
                break 'lab0_1;
            }
            m.cursor += 1;
            if !m.go_out_grouping(&G_V_OR_SYLLABIC_C)? {
                break 'lab0_1;
            }
            m.cursor += 1;
        }
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_1;
        }
        m.cursor += 1;
        I_p1 = m.cursor;
        'lab1_4: {
            if I_p1 >= I_x {
                break 'lab1_4;
            }
            I_p1 = I_x;
        }
    }
    m.cursor = v_2;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_3 = m.limit - m.cursor;
    'lab0_5: {
        if m.cursor < I_p1 {
            break 'lab0_5;
        }
        v_5 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_6)?;
        if among_var == 0 {
            m.limit_backward = v_5;
            break 'lab0_5;
        }
        m.bra = m.cursor;
        m.limit_backward = v_5;
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                m.slice_from("")?;
                v_6 = m.limit - m.cursor;
                'lab1_6: {
                    if !r_palatalise_e(m)? {
                        m.cursor = m.limit - v_6;
                        break 'lab1_6;
                    }
                }
            } else {
                if among_var == 3 {
                    among_var = m.find_among_b(A_3)?;
                    m.slice_from(pick(AS_3, among_var - 1)?)?;
                } else {
                    if among_var == 4 {
                        v_7 = m.limit - m.cursor;
                        if !m.out_grouping_b(&G_V)? {
                            break 'lab0_5;
                        }
                        m.cursor = m.limit - v_7;
                        'lab1_7: {
                            if !m.eq_s_b("tř")? {
                                break 'lab1_7;
                            }
                            break 'lab0_5;
                        }
                        m.slice_from("b")?;
                    } else {
                        if among_var == 5 {
                            v_8 = m.limit - m.cursor;
                            if !m.out_grouping_b(&G_V)? {
                                break 'lab0_5;
                            }
                            m.cursor = m.limit - v_8;
                            m.slice_from("")?;
                            m.insert(m.cursor, m.cursor, "c")?;
                            v_9 = m.limit - m.cursor;
                            'lab1_8: {
                                if !r_palatalise_e(m)? {
                                    m.cursor = m.limit - v_9;
                                    break 'lab1_8;
                                }
                            }
                        } else {
                            if among_var == 6 {
                                v_10 = m.limit - m.cursor;
                                if !m.out_grouping_b(&G_V)? {
                                    break 'lab0_5;
                                }
                                m.cursor = m.limit - v_10;
                                v_11 = m.limit - m.cursor;
                                'lab1_9: {
                                    if m.find_among_b(A_4)? == 0 {
                                        break 'lab1_9;
                                    }
                                    break 'lab0_5;
                                }
                                m.cursor = m.limit - v_11;
                                m.slice_from("k")?;
                            } else {
                                if among_var == 7 {
                                    if m.cursor <= m.limit_backward
                                        || m.char_at(m.cursor - 1)? != 'n'
                                    {
                                        break 'lab0_5;
                                    }
                                    m.cursor -= 1;
                                    m.bra = m.cursor;
                                    m.slice_from("ňk")?;
                                } else {
                                    if among_var == 8 {
                                        v_12 = m.limit - m.cursor;
                                        if !m.in_grouping_b(&G_ENV_ENDING)? {
                                            break 'lab0_5;
                                        }
                                        m.cursor = m.limit - v_12;
                                        m.slice_from("n")?;
                                    } else {
                                        if among_var == 9 {
                                            if m.find_among_b(A_5)? == 0 {
                                                break 'lab0_5;
                                            }
                                            m.slice_from("t")?;
                                        } else {
                                            if among_var == 10 {
                                                if !m.in_grouping_b(&G_EV_ENDING)? {
                                                    break 'lab0_5;
                                                }
                                                m.slice_from("v")?;
                                            } else {
                                                if among_var == 11 {
                                                    m.slice_from("t")?;
                                                } else {
                                                    m.slice_from("")?;
                                                    v_13 = m.limit - m.cursor;
                                                    'lab1_10: {
                                                        if !r_palatalise_i(m)? {
                                                            m.cursor = m.limit - v_13;
                                                            break 'lab1_10;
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
    m.cursor = m.limit - v_3;
    v_14 = m.limit - m.cursor;
    'lab0_11: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_11;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_11;
        }
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            m.slice_from("")?;
            v_15 = m.limit - m.cursor;
            'lab1_12: {
                if !r_palatalise_i(m)? {
                    m.cursor = m.limit - v_15;
                    break 'lab1_12;
                }
            }
        }
    }
    m.cursor = m.limit - v_14;
    m.cursor = m.limit_backward;
    return Ok(true);
}
