//! Translated from `german_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &['ä', 'ö', 'ü']);

const G_ET_ENDING: Grouping = Grouping::new(0x41c78d0002000000000000000000000, &['ä']);

const G_S_ENDING: Grouping = Grouping::new(0x1479d4000000000000000000000000, &[]);

const G_ST_ENDING: Grouping = Grouping::new(0x1079d4000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 5),
    Among::new("ae", 2, 0, 2),
    Among::new("oe", 2, 0, 3),
    Among::new("qu", 2, 0, -1),
    Among::new("ue", 2, 0, 4),
    Among::new("ß", 1, 0, 1),
];

const A_1: &[Among] = &[
    Among::new("", 0, -1, 5),
    Among::new("U", 1, 0, 2),
    Among::new("Y", 1, 0, 1),
    Among::new("ä", 1, 0, 3),
    Among::new("ö", 1, 0, 4),
    Among::new("ü", 1, 0, 2),
];

const A_2: &[Among] = &[
    Among::new("e", 1, -1, 3),
    Among::new("em", 2, -1, 1),
    Among::new("en", 2, -1, 3),
    Among::new("erinnen", 7, 2, 2),
    Among::new("erin", 4, -1, 2),
    Among::new("ln", 2, -1, 5),
    Among::new("ern", 3, -1, 2),
    Among::new("er", 2, -1, 2),
    Among::new("s", 1, -1, 4),
    Among::new("es", 2, 8, 3),
    Among::new("lns", 3, 8, 5),
];

const A_3: &[Among] = &[
    Among::new("tick", 4, -1, -1),
    Among::new("plan", 4, -1, -1),
    Among::new("geordn", 6, -1, -1),
    Among::new("intern", 6, -1, -1),
    Among::new("tr", 2, -1, -1),
];

const A_4: &[Among] = &[
    Among::new("en", 2, -1, 1),
    Among::new("er", 2, -1, 1),
    Among::new("et", 2, -1, 3),
    Among::new("st", 2, -1, 2),
    Among::new("est", 3, 3, 1),
];

const A_5: &[Among] = &[Among::new("ig", 2, -1, 1), Among::new("lich", 4, -1, 1)];

const A_6: &[Among] = &[
    Among::new("end", 3, -1, 1),
    Among::new("ig", 2, -1, 2),
    Among::new("ung", 3, -1, 1),
    Among::new("lich", 4, -1, 3),
    Among::new("isch", 4, -1, 2),
    Among::new("ik", 2, -1, 2),
    Among::new("heit", 4, -1, 3),
    Among::new("keit", 4, -1, 4),
];

const A_7: &[Among] = &[
    Among::new("'", 1, -1, 1),
    Among::new("'sch", 4, -1, 1),
    Among::new("'s", 2, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut among_var: isize;
    let mut v_7: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut v_8: isize;
    let mut I_x: isize;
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
    v_1 = m.cursor;
    'lab0_1: {
        v_2 = m.cursor;
        'repeat2: loop {
            v_3 = m.cursor;
            'lab1_3: {
                'repeat4: loop {
                    v_4 = m.cursor;
                    'lab2_5: {
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_5;
                        }
                        m.bra = m.cursor;
                        'repeat6: {
                            v_5 = m.cursor;
                            'lab3_7: {
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'u' {
                                    break 'lab3_7;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                if !m.in_grouping(&G_V)? {
                                    break 'lab3_7;
                                }
                                m.slice_from("U")?;
                                break 'repeat6;
                            }
                            m.cursor = v_5;
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                                break 'lab2_5;
                            }
                            m.cursor += 1;
                            m.ket = m.cursor;
                            if !m.in_grouping(&G_V)? {
                                break 'lab2_5;
                            }
                            m.slice_from("Y")?;
                        }
                        m.cursor = v_4;
                        break 'repeat4;
                    }
                    m.cursor = v_4;
                    if m.cursor >= m.limit {
                        break 'lab1_3;
                    }
                    m.cursor += 1;
                }
                continue 'repeat2;
            }
            m.cursor = v_3;
            break 'repeat2;
        }
        m.cursor = v_2;
        'repeat8: loop {
            v_6 = m.cursor;
            'lab1_9: {
                m.bra = m.cursor;
                among_var = m.find_among(A_0)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("ss")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("ä")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("ö")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("ü")?;
                            } else {
                                if among_var == 5 {
                                    if m.cursor >= m.limit {
                                        break 'lab1_9;
                                    }
                                    m.cursor += 1;
                                }
                            }
                        }
                    }
                }
                continue 'repeat8;
            }
            m.cursor = v_6;
            break 'repeat8;
        }
    }
    m.cursor = v_1;
    v_7 = m.cursor;
    'lab0_10: {
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_8 = m.cursor;
        if m.cursor + 3 > m.limit {
            break 'lab0_10;
        }
        m.cursor += 3;
        I_x = m.cursor;
        m.cursor = v_8;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_10;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_10;
        }
        m.cursor += 1;
        I_p1 = m.cursor;
        'lab1_11: {
            if I_p1 >= I_x {
                break 'lab1_11;
            }
            I_p1 = I_x;
        }
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_10;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_10;
        }
        m.cursor += 1;
        I_p2 = m.cursor;
    }
    m.cursor = v_7;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    'lab0_12: {
        v_9 = m.limit - m.cursor;
        'lab1_13: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_2)?;
            if among_var == 0 {
                break 'lab1_13;
            }
            m.bra = m.cursor;
            if I_p1 > m.cursor {
                break 'lab1_13;
            }
            if among_var == 1 {
                'lab2_14: {
                    if !m.eq_s_b("syst")? {
                        break 'lab2_14;
                    }
                    break 'lab1_13;
                }
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("")?;
                        v_10 = m.limit - m.cursor;
                        'lab2_15: {
                            m.ket = m.cursor;
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                                m.cursor = m.limit - v_10;
                                break 'lab2_15;
                            }
                            m.cursor -= 1;
                            m.bra = m.cursor;
                            if !m.eq_s_b("nis")? {
                                m.cursor = m.limit - v_10;
                                break 'lab2_15;
                            }
                            m.slice_from("")?;
                        }
                    } else {
                        if among_var == 4 {
                            if !m.in_grouping_b(&G_S_ENDING)? {
                                break 'lab1_13;
                            }
                            m.slice_from("")?;
                        } else {
                            m.slice_from("l")?;
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_9;
        v_11 = m.limit - m.cursor;
        'lab1_16: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_4)?;
            if among_var == 0 {
                break 'lab1_16;
            }
            m.bra = m.cursor;
            if I_p1 > m.cursor {
                break 'lab1_16;
            }
            if among_var == 1 {
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    if !m.in_grouping_b(&G_ST_ENDING)? {
                        break 'lab1_16;
                    }
                    if m.cursor - 3 < m.limit_backward {
                        break 'lab1_16;
                    }
                    m.cursor -= 3;
                    m.slice_from("")?;
                } else {
                    v_12 = m.limit - m.cursor;
                    if !m.in_grouping_b(&G_ET_ENDING)? {
                        break 'lab1_16;
                    }
                    m.cursor = m.limit - v_12;
                    v_13 = m.limit - m.cursor;
                    'lab2_17: {
                        if m.find_among_b(A_3)? == 0 {
                            break 'lab2_17;
                        }
                        break 'lab1_16;
                    }
                    m.cursor = m.limit - v_13;
                    m.slice_from("")?;
                }
            }
        }
        m.cursor = m.limit - v_11;
        v_14 = m.limit - m.cursor;
        'lab1_18: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_6)?;
            if among_var == 0 {
                break 'lab1_18;
            }
            m.bra = m.cursor;
            if I_p2 > m.cursor {
                break 'lab1_18;
            }
            if among_var == 1 {
                m.slice_from("")?;
                v_15 = m.limit - m.cursor;
                'lab2_19: {
                    m.ket = m.cursor;
                    if !m.eq_s_b("ig")? {
                        m.cursor = m.limit - v_15;
                        break 'lab2_19;
                    }
                    m.bra = m.cursor;
                    'lab3_20: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                            break 'lab3_20;
                        }
                        m.cursor -= 1;
                        m.cursor = m.limit - v_15;
                        break 'lab2_19;
                    }
                    if I_p2 > m.cursor {
                        m.cursor = m.limit - v_15;
                        break 'lab2_19;
                    }
                    m.slice_from("")?;
                }
            } else {
                if among_var == 2 {
                    'lab2_21: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                            break 'lab2_21;
                        }
                        m.cursor -= 1;
                        break 'lab1_18;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("")?;
                        v_16 = m.limit - m.cursor;
                        'lab2_22: {
                            m.ket = m.cursor;
                            'repeat23: {
                                'lab3_24: {
                                    if !m.eq_s_b("er")? {
                                        break 'lab3_24;
                                    }
                                    break 'repeat23;
                                }
                                if !m.eq_s_b("en")? {
                                    m.cursor = m.limit - v_16;
                                    break 'lab2_22;
                                }
                            }
                            m.bra = m.cursor;
                            if I_p1 > m.cursor {
                                m.cursor = m.limit - v_16;
                                break 'lab2_22;
                            }
                            m.slice_from("")?;
                        }
                    } else {
                        m.slice_from("")?;
                        v_17 = m.limit - m.cursor;
                        'lab2_25: {
                            m.ket = m.cursor;
                            if m.find_among_b(A_5)? == 0 {
                                m.cursor = m.limit - v_17;
                                break 'lab2_25;
                            }
                            m.bra = m.cursor;
                            if I_p2 > m.cursor {
                                m.cursor = m.limit - v_17;
                                break 'lab2_25;
                            }
                            m.slice_from("")?;
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_14;
        v_18 = m.limit - m.cursor;
        'lab1_26: {
            m.ket = m.cursor;
            if m.find_among_b(A_7)? == 0 {
                break 'lab1_26;
            }
            m.bra = m.cursor;
            if m.cursor <= m.limit_backward {
                break 'lab1_26;
            }
            m.cursor -= 1;
            if m.cursor <= m.limit_backward {
                break 'lab1_26;
            }
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_18;
    }
    m.cursor = m.limit_backward;
    v_19 = m.cursor;
    'lab0_27: {
        'repeat28: loop {
            v_20 = m.cursor;
            'lab1_29: {
                m.bra = m.cursor;
                among_var = m.find_among(A_1)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("y")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("u")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("a")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("o")?;
                            } else {
                                if m.cursor >= m.limit {
                                    break 'lab1_29;
                                }
                                m.cursor += 1;
                            }
                        }
                    }
                }
                continue 'repeat28;
            }
            m.cursor = v_20;
            break 'repeat28;
        }
    }
    m.cursor = v_19;
    return Ok(true);
}
