//! Translated from `swedish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &['ä', 'å', 'ö']);

const G_S_ENDING: Grouping = Grouping::new(0x255fddc000000000000000000000000, &[]);

const G_OST_ENDING: Grouping = Grouping::new(0x755a00000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("fab", 3, -1, -1),
    Among::new("h", 1, -1, -1),
    Among::new("pak", 3, -1, -1),
    Among::new("rak", 3, -1, -1),
    Among::new("stak", 4, -1, -1),
    Among::new("kom", 3, -1, -1),
    Among::new("iet", 3, -1, -1),
    Among::new("cit", 3, -1, -1),
    Among::new("dit", 3, -1, -1),
    Among::new("alit", 4, -1, -1),
    Among::new("ilit", 4, -1, -1),
    Among::new("mit", 3, -1, -1),
    Among::new("nit", 3, -1, -1),
    Among::new("pit", 3, -1, -1),
    Among::new("rit", 3, -1, -1),
    Among::new("sit", 3, -1, -1),
    Among::new("tit", 3, -1, -1),
    Among::new("uit", 3, -1, -1),
    Among::new("ivit", 4, -1, -1),
    Among::new("kvit", 4, -1, -1),
    Among::new("xit", 3, -1, -1),
];

const A_1: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("arna", 4, 0, 1),
    Among::new("erna", 4, 0, 1),
    Among::new("heterna", 7, 2, 1),
    Among::new("orna", 4, 0, 1),
    Among::new("ad", 2, -1, 1),
    Among::new("e", 1, -1, 1),
    Among::new("ade", 3, 6, 1),
    Among::new("ande", 4, 6, 1),
    Among::new("arne", 4, 6, 1),
    Among::new("are", 3, 6, 1),
    Among::new("aste", 4, 6, 1),
    Among::new("en", 2, -1, 1),
    Among::new("anden", 5, 12, 1),
    Among::new("aren", 4, 12, 1),
    Among::new("heten", 5, 12, 1),
    Among::new("ern", 3, -1, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("er", 2, -1, 1),
    Among::new("heter", 5, 18, 1),
    Among::new("or", 2, -1, 1),
    Among::new("s", 1, -1, 2),
    Among::new("as", 2, 21, 1),
    Among::new("arnas", 5, 22, 1),
    Among::new("ernas", 5, 22, 1),
    Among::new("ornas", 5, 22, 1),
    Among::new("es", 2, 21, 1),
    Among::new("ades", 4, 26, 1),
    Among::new("andes", 5, 26, 1),
    Among::new("ens", 3, 21, 1),
    Among::new("arens", 5, 29, 1),
    Among::new("hetens", 6, 29, 1),
    Among::new("erns", 4, 21, 1),
    Among::new("at", 2, -1, 1),
    Among::new("et", 2, -1, 3),
    Among::new("andet", 5, 34, 1),
    Among::new("het", 3, 34, 1),
    Among::new("ast", 3, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("dd", 2, -1, -1),
    Among::new("gd", 2, -1, -1),
    Among::new("nn", 2, -1, -1),
    Among::new("dt", 2, -1, -1),
    Among::new("gt", 2, -1, -1),
    Among::new("kt", 2, -1, -1),
    Among::new("tt", 2, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("ig", 2, -1, 1),
    Among::new("lig", 3, 0, 1),
    Among::new("els", 3, -1, 1),
    Among::new("fullt", 5, -1, 3),
    Among::new("öst", 3, -1, 2),
];

fn r_et_condition(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    v_1 = m.limit - m.cursor;
    if !m.out_grouping_b(&G_V)? {
        return Ok(false);
    }
    if !m.in_grouping_b(&G_V)? {
        return Ok(false);
    }
    if m.cursor <= m.limit_backward {
        return Ok(false);
    }
    m.cursor = m.limit - v_1;
    v_2 = m.limit - m.cursor;
    'lab0_1: {
        if m.find_among_b(A_0)? == 0 {
            break 'lab0_1;
        }
        return Ok(false);
    }
    m.cursor = m.limit - v_2;
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut I_p1: isize;
    let mut v_2: isize;
    let mut I_x: isize;
    let mut v_3: isize;
    let mut v_5: isize;
    let mut among_var: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_13: isize;
    v_1 = m.cursor;
    'lab0_2: {
        I_p1 = m.limit;
        v_2 = m.cursor;
        if m.cursor + 3 > m.limit {
            break 'lab0_2;
        }
        m.cursor += 3;
        I_x = m.cursor;
        m.cursor = v_2;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_2;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_2;
        }
        m.cursor += 1;
        I_p1 = m.cursor;
        'lab1_3: {
            if I_p1 >= I_x {
                break 'lab1_3;
            }
            I_p1 = I_x;
        }
    }
    m.cursor = v_1;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_3 = m.limit - m.cursor;
    'lab0_4: {
        if m.cursor < I_p1 {
            break 'lab0_4;
        }
        v_5 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_1)?;
        if among_var == 0 {
            m.limit_backward = v_5;
            break 'lab0_4;
        }
        m.bra = m.cursor;
        m.limit_backward = v_5;
        match among_var {
            1 => {
                m.slice_from("")?;
            }
            2 => {
                'repeat5: {
                    v_6 = m.limit - m.cursor;
                    'lab1_6: {
                        if !m.eq_s_b("et")? {
                            break 'lab1_6;
                        }
                        if !r_et_condition(m)? {
                            break 'lab1_6;
                        }
                        m.bra = m.cursor;
                        break 'repeat5;
                    }
                    m.cursor = m.limit - v_6;
                    if !m.in_grouping_b(&G_S_ENDING)? {
                        break 'lab0_4;
                    }
                }
                m.slice_from("")?;
            }
            _ => {
                if !r_et_condition(m)? {
                    break 'lab0_4;
                }
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_3;
    v_7 = m.limit - m.cursor;
    'lab0_7: {
        if m.cursor < I_p1 {
            break 'lab0_7;
        }
        v_9 = m.limit_backward;
        m.limit_backward = I_p1;
        v_10 = m.limit - m.cursor;
        if m.find_among_b(A_2)? == 0 {
            m.limit_backward = v_9;
            break 'lab0_7;
        }
        m.cursor = m.limit - v_10;
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward {
            m.limit_backward = v_9;
            break 'lab0_7;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        m.slice_from("")?;
        m.limit_backward = v_9;
    }
    m.cursor = m.limit - v_7;
    v_11 = m.limit - m.cursor;
    'lab0_8: {
        if m.cursor < I_p1 {
            break 'lab0_8;
        }
        v_13 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_3)?;
        if among_var == 0 {
            m.limit_backward = v_13;
            break 'lab0_8;
        }
        m.bra = m.cursor;
        m.limit_backward = v_13;
        match among_var {
            1 => {
                m.slice_from("")?;
            }
            2 => {
                if !m.in_grouping_b(&G_OST_ENDING)? {
                    break 'lab0_8;
                }
                m.slice_from("ös")?;
            }
            _ => {
                m.slice_from("full")?;
            }
        }
    }
    m.cursor = m.limit - v_11;
    m.cursor = m.limit_backward;
    return Ok(true);
}
