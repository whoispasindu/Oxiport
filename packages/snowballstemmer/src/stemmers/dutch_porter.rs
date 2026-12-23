//! Translated from `dutch_porter_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &['è']);

const G_V_I: Grouping = Grouping::new(0x2208222000002000000000000000000, &['è']);

const G_V_J: Grouping = Grouping::new(0x2208622000000000000000000000000, &['è']);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 6),
    Among::new("á", 1, 0, 1),
    Among::new("ä", 1, 0, 1),
    Among::new("é", 1, 0, 2),
    Among::new("ë", 1, 0, 2),
    Among::new("í", 1, 0, 3),
    Among::new("ï", 1, 0, 3),
    Among::new("ó", 1, 0, 4),
    Among::new("ö", 1, 0, 4),
    Among::new("ú", 1, 0, 5),
    Among::new("ü", 1, 0, 5),
];

const A_1: &[Among] = &[
    Among::new("", 0, -1, 3),
    Among::new("I", 1, 0, 2),
    Among::new("Y", 1, 0, 1),
];

const A_2: &[Among] = &[
    Among::new("dd", 2, -1, -1),
    Among::new("kk", 2, -1, -1),
    Among::new("tt", 2, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("ene", 3, -1, 2),
    Among::new("se", 2, -1, 3),
    Among::new("en", 2, -1, 2),
    Among::new("heden", 5, 2, 1),
    Among::new("s", 1, -1, 3),
];

const A_4: &[Among] = &[
    Among::new("end", 3, -1, 1),
    Among::new("ig", 2, -1, 2),
    Among::new("ing", 3, -1, 1),
    Among::new("lijk", 4, -1, 3),
    Among::new("baar", 4, -1, 4),
    Among::new("bar", 3, -1, 5),
];

const A_5: &[Among] = &[
    Among::new("aa", 2, -1, -1),
    Among::new("ee", 2, -1, -1),
    Among::new("oo", 2, -1, -1),
    Among::new("uu", 2, -1, -1),
];

fn r_undouble(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    v_1 = m.limit - m.cursor;
    if m.find_among_b(A_2)? == 0 {
        return Ok(false);
    }
    m.cursor = m.limit - v_1;
    m.ket = m.cursor;
    if m.cursor <= m.limit_backward {
        return Ok(false);
    }
    m.cursor -= 1;
    m.bra = m.cursor;
    m.slice_from("")?;
    return Ok(true);
}

fn r_e_ending(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    m.set_var(1, isize::from(false));
    m.ket = m.cursor;
    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
        return Ok(false);
    }
    m.cursor -= 1;
    m.bra = m.cursor;
    if m.var(0) > m.cursor {
        return Ok(false);
    }
    v_1 = m.limit - m.cursor;
    if !m.out_grouping_b(&G_V)? {
        return Ok(false);
    }
    m.cursor = m.limit - v_1;
    m.slice_from("")?;
    m.set_var(1, isize::from(true));
    return Ok(r_undouble(m)?);
}

fn r_en_ending(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    if m.var(0) > m.cursor {
        return Ok(false);
    }
    v_1 = m.limit - m.cursor;
    if !m.out_grouping_b(&G_V)? {
        return Ok(false);
    }
    m.cursor = m.limit - v_1;
    'lab0_1: {
        if !m.eq_s_b("gem")? {
            break 'lab0_1;
        }
        return Ok(false);
    }
    m.slice_from("")?;
    return Ok(r_undouble(m)?);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut among_var: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut I_p2: isize;
    let mut v_10: isize;
    let mut I_x: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    v_1 = m.cursor;
    'lab0_2: {
        v_2 = m.cursor;
        'repeat3: loop {
            v_3 = m.cursor;
            'lab1_4: {
                m.bra = m.cursor;
                among_var = m.find_among(A_0)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("a")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("e")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("i")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("o")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("u")?;
                                } else {
                                    if m.cursor >= m.limit {
                                        break 'lab1_4;
                                    }
                                    m.cursor += 1;
                                }
                            }
                        }
                    }
                }
                continue 'repeat3;
            }
            m.cursor = v_3;
            break 'repeat3;
        }
        m.cursor = v_2;
        v_4 = m.cursor;
        'lab1_5: {
            m.bra = m.cursor;
            if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                m.cursor = v_4;
                break 'lab1_5;
            }
            m.cursor += 1;
            m.ket = m.cursor;
            m.slice_from("Y")?;
        }
        'repeat6: loop {
            v_5 = m.cursor;
            'lab1_7: {
                if !m.go_out_grouping(&G_V)? {
                    break 'lab1_7;
                }
                m.cursor += 1;
                v_6 = m.cursor;
                'lab2_8: {
                    m.bra = m.cursor;
                    'repeat9: {
                        v_7 = m.cursor;
                        'lab3_10: {
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'i' {
                                break 'lab3_10;
                            }
                            m.cursor += 1;
                            m.ket = m.cursor;
                            v_8 = m.cursor;
                            'lab4_11: {
                                if !m.in_grouping(&G_V)? {
                                    break 'lab4_11;
                                }
                                m.slice_from("I")?;
                            }
                            m.cursor = v_8;
                            break 'repeat9;
                        }
                        m.cursor = v_7;
                        if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                            m.cursor = v_6;
                            break 'lab2_8;
                        }
                        m.cursor += 1;
                        m.ket = m.cursor;
                        m.slice_from("Y")?;
                    }
                }
                continue 'repeat6;
            }
            m.cursor = v_5;
            break 'repeat6;
        }
    }
    m.cursor = v_1;
    v_9 = m.cursor;
    'lab0_12: {
        m.set_var(0, m.limit);
        I_p2 = m.limit;
        v_10 = m.cursor;
        if m.cursor + 3 > m.limit {
            break 'lab0_12;
        }
        m.cursor += 3;
        I_x = m.cursor;
        m.cursor = v_10;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_12;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_12;
        }
        m.cursor += 1;
        m.set_var(0, m.cursor);
        'lab1_13: {
            if m.var(0) >= I_x {
                break 'lab1_13;
            }
            m.set_var(0, I_x);
        }
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_12;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_12;
        }
        m.cursor += 1;
        I_p2 = m.cursor;
    }
    m.cursor = v_9;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    'lab0_14: {
        v_11 = m.limit - m.cursor;
        'lab1_15: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_3)?;
            if among_var == 0 {
                break 'lab1_15;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if m.var(0) > m.cursor {
                    break 'lab1_15;
                }
                m.slice_from("heid")?;
            } else {
                if among_var == 2 {
                    if !r_en_ending(m)? {
                        break 'lab1_15;
                    }
                } else {
                    if m.var(0) > m.cursor {
                        break 'lab1_15;
                    }
                    if !m.out_grouping_b(&G_V_J)? {
                        break 'lab1_15;
                    }
                    m.slice_from("")?;
                }
            }
        }
        m.cursor = m.limit - v_11;
        v_12 = m.limit - m.cursor;
        r_e_ending(m)?;
        m.cursor = m.limit - v_12;
        v_13 = m.limit - m.cursor;
        'lab1_16: {
            m.ket = m.cursor;
            if !m.eq_s_b("heid")? {
                break 'lab1_16;
            }
            m.bra = m.cursor;
            if I_p2 > m.cursor {
                break 'lab1_16;
            }
            'lab2_17: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'c' {
                    break 'lab2_17;
                }
                m.cursor -= 1;
                break 'lab1_16;
            }
            m.slice_from("")?;
            m.ket = m.cursor;
            if !m.eq_s_b("en")? {
                break 'lab1_16;
            }
            m.bra = m.cursor;
            if !r_en_ending(m)? {
                break 'lab1_16;
            }
        }
        m.cursor = m.limit - v_13;
        v_14 = m.limit - m.cursor;
        'lab1_18: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_4)?;
            if among_var == 0 {
                break 'lab1_18;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_p2 > m.cursor {
                    break 'lab1_18;
                }
                m.slice_from("")?;
                'repeat19: {
                    v_15 = m.limit - m.cursor;
                    'lab2_20: {
                        m.ket = m.cursor;
                        if !m.eq_s_b("ig")? {
                            break 'lab2_20;
                        }
                        m.bra = m.cursor;
                        if I_p2 > m.cursor {
                            break 'lab2_20;
                        }
                        'lab3_21: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                                break 'lab3_21;
                            }
                            m.cursor -= 1;
                            break 'lab2_20;
                        }
                        m.slice_from("")?;
                        break 'repeat19;
                    }
                    m.cursor = m.limit - v_15;
                    if !r_undouble(m)? {
                        break 'lab1_18;
                    }
                }
            } else {
                if among_var == 2 {
                    if I_p2 > m.cursor {
                        break 'lab1_18;
                    }
                    'lab2_22: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                            break 'lab2_22;
                        }
                        m.cursor -= 1;
                        break 'lab1_18;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        if I_p2 > m.cursor {
                            break 'lab1_18;
                        }
                        m.slice_from("")?;
                        if !r_e_ending(m)? {
                            break 'lab1_18;
                        }
                    } else {
                        if among_var == 4 {
                            if I_p2 > m.cursor {
                                break 'lab1_18;
                            }
                            m.slice_from("")?;
                        } else {
                            if I_p2 > m.cursor {
                                break 'lab1_18;
                            }
                            if !(m.var(1) != 0) {
                                break 'lab1_18;
                            }
                            m.slice_from("")?;
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_14;
        v_16 = m.limit - m.cursor;
        'lab1_23: {
            if !m.out_grouping_b(&G_V_I)? {
                break 'lab1_23;
            }
            v_17 = m.limit - m.cursor;
            if m.find_among_b(A_5)? == 0 {
                break 'lab1_23;
            }
            if !m.out_grouping_b(&G_V)? {
                break 'lab1_23;
            }
            m.cursor = m.limit - v_17;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward {
                break 'lab1_23;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_16;
    }
    m.cursor = m.limit_backward;
    v_18 = m.cursor;
    'lab0_24: {
        'repeat25: loop {
            v_19 = m.cursor;
            'lab1_26: {
                m.bra = m.cursor;
                among_var = m.find_among(A_1)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("y")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("i")?;
                    } else {
                        if m.cursor >= m.limit {
                            break 'lab1_26;
                        }
                        m.cursor += 1;
                    }
                }
                continue 'repeat25;
            }
            m.cursor = v_19;
            break 'repeat25;
        }
    }
    m.cursor = v_18;
    return Ok(true);
}
