//! Translated from `norwegian_stemmer.py` by `generate/translate.py`. Do not edit.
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
    &['å', 'æ', 'ê', 'ò', 'ó', 'ô', 'ø'],
);

const G_S_ENDING: Grouping = Grouping::new(0x651f5dc000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 1),
    Among::new("ind", 3, 0, -1),
    Among::new("kk", 2, 0, -1),
    Among::new("nk", 2, 0, -1),
    Among::new("amm", 3, 0, -1),
    Among::new("omm", 3, 0, -1),
    Among::new("kap", 3, 0, -1),
    Among::new("skap", 4, 6, 1),
    Among::new("pp", 2, 0, -1),
    Among::new("lt", 2, 0, -1),
    Among::new("ast", 3, 0, -1),
    Among::new("øst", 3, 0, -1),
    Among::new("v", 1, 0, -1),
    Among::new("hav", 3, 12, 1),
    Among::new("giv", 3, 12, 1),
];

const A_1: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("e", 1, -1, 1),
    Among::new("ede", 3, 1, 1),
    Among::new("ande", 4, 1, 1),
    Among::new("ende", 4, 1, 1),
    Among::new("ane", 3, 1, 1),
    Among::new("ene", 3, 1, 1),
    Among::new("hetene", 6, 6, 1),
    Among::new("erte", 4, 1, 4),
    Among::new("en", 2, -1, 1),
    Among::new("heten", 5, 9, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("er", 2, -1, 1),
    Among::new("heter", 5, 12, 1),
    Among::new("s", 1, -1, 3),
    Among::new("as", 2, 14, 1),
    Among::new("es", 2, 14, 1),
    Among::new("edes", 4, 16, 1),
    Among::new("endes", 5, 16, 1),
    Among::new("enes", 4, 16, 1),
    Among::new("hetenes", 7, 19, 1),
    Among::new("ens", 3, 14, 1),
    Among::new("hetens", 6, 21, 1),
    Among::new("ers", 3, 14, 2),
    Among::new("ets", 3, 14, 1),
    Among::new("et", 2, -1, 1),
    Among::new("het", 3, 25, 1),
    Among::new("ert", 3, -1, 4),
    Among::new("ast", 3, -1, 1),
];

const A_2: &[Among] = &[Among::new("dt", 2, -1, -1), Among::new("vt", 2, -1, -1)];

const A_3: &[Among] = &[
    Among::new("leg", 3, -1, 1),
    Among::new("eleg", 4, 0, 1),
    Among::new("ig", 2, -1, 1),
    Among::new("eig", 3, 2, 1),
    Among::new("lig", 3, 2, 1),
    Among::new("elig", 4, 4, 1),
    Among::new("els", 3, -1, 1),
    Among::new("lov", 3, -1, 1),
    Among::new("elov", 4, 7, 1),
    Among::new("slov", 4, 7, 1),
    Among::new("hetslov", 7, 9, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut I_p1: isize;
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_6: isize;
    let mut among_var: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_14: isize;
    I_p1 = m.limit;
    v_1 = m.cursor;
    'lab0_1: {
        'repeat2: {
            v_2 = m.cursor;
            'lab1_3: {
                'repeat4: loop {
                    'lab2_5: {
                        if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
                            break 'lab2_5;
                        }
                        m.cursor += 1;
                        break 'repeat4;
                    }
                    if m.cursor >= m.limit {
                        break 'lab1_3;
                    }
                    m.cursor += 1;
                }
                break 'repeat2;
            }
            m.cursor = v_2;
            if !m.go_out_grouping(&G_V)? {
                break 'lab0_1;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab0_1;
            }
            m.cursor += 1;
        }
        I_p1 = m.cursor;
    }
    m.cursor = v_1;
    v_3 = m.cursor;
    if m.cursor + 3 > m.limit {
        return Ok(false);
    }
    m.cursor += 3;
    'lab0_6: {
        if I_p1 >= m.cursor {
            break 'lab0_6;
        }
        I_p1 = m.cursor;
    }
    m.cursor = v_3;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_4 = m.limit - m.cursor;
    'lab0_7: {
        if m.cursor < I_p1 {
            break 'lab0_7;
        }
        v_6 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_1)?;
        if among_var == 0 {
            m.limit_backward = v_6;
            break 'lab0_7;
        }
        m.bra = m.cursor;
        m.limit_backward = v_6;
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                among_var = m.find_among_b(A_0)?;
                if among_var == 1 {
                    m.slice_from("")?;
                }
            } else {
                if among_var == 3 {
                    'repeat8: {
                        v_7 = m.limit - m.cursor;
                        'lab1_9: {
                            if !m.in_grouping_b(&G_S_ENDING)? {
                                break 'lab1_9;
                            }
                            break 'repeat8;
                        }
                        m.cursor = m.limit - v_7;
                        'lab1_10: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'r' {
                                break 'lab1_10;
                            }
                            m.cursor -= 1;
                            'lab2_11: {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                                    break 'lab2_11;
                                }
                                m.cursor -= 1;
                                break 'lab1_10;
                            }
                            break 'repeat8;
                        }
                        m.cursor = m.limit - v_7;
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'k' {
                            break 'lab0_7;
                        }
                        m.cursor -= 1;
                        if !m.out_grouping_b(&G_V)? {
                            break 'lab0_7;
                        }
                    }
                    m.slice_from("")?;
                } else {
                    m.slice_from("er")?;
                }
            }
        }
    }
    m.cursor = m.limit - v_4;
    v_8 = m.limit - m.cursor;
    'lab0_12: {
        v_9 = m.limit - m.cursor;
        if m.cursor < I_p1 {
            break 'lab0_12;
        }
        v_11 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        if m.find_among_b(A_2)? == 0 {
            m.limit_backward = v_11;
            break 'lab0_12;
        }
        m.bra = m.cursor;
        m.limit_backward = v_11;
        m.cursor = m.limit - v_9;
        if m.cursor <= m.limit_backward {
            break 'lab0_12;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_8;
    v_12 = m.limit - m.cursor;
    'lab0_13: {
        if m.cursor < I_p1 {
            break 'lab0_13;
        }
        v_14 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        if m.find_among_b(A_3)? == 0 {
            m.limit_backward = v_14;
            break 'lab0_13;
        }
        m.bra = m.cursor;
        m.limit_backward = v_14;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_12;
    m.ket = m.cursor;
    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
        return Ok(false);
    }
    m.cursor -= 1;
    m.bra = m.cursor;
    m.slice_from("")?;
    m.cursor = m.limit_backward;
    return Ok(true);
}
