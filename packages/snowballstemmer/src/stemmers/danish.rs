//! Translated from `danish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_UNDOUBLE_C: Grouping = Grouping::new(0x1d78d4000000000000000000000000, &[]);

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &['å', 'æ', 'ø']);

const G_S_ENDING: Grouping = Grouping::new(0x655fdde000000000000008000000000, &['å']);

const A_0: &[Among] = &[
    Among::new("hed", 3, -1, 1),
    Among::new("ethed", 5, 0, 1),
    Among::new("ered", 4, -1, 1),
    Among::new("e", 1, -1, 1),
    Among::new("erede", 5, 3, 1),
    Among::new("ende", 4, 3, 1),
    Among::new("erende", 6, 5, 1),
    Among::new("ene", 3, 3, 1),
    Among::new("erne", 4, 3, 1),
    Among::new("ere", 3, 3, 1),
    Among::new("en", 2, -1, 1),
    Among::new("heden", 5, 10, 1),
    Among::new("eren", 4, 10, 1),
    Among::new("er", 2, -1, 1),
    Among::new("heder", 5, 13, 1),
    Among::new("erer", 4, 13, 1),
    Among::new("s", 1, -1, 2),
    Among::new("heds", 4, 16, 1),
    Among::new("es", 2, 16, 1),
    Among::new("endes", 5, 18, 1),
    Among::new("erendes", 7, 19, 1),
    Among::new("enes", 4, 18, 1),
    Among::new("ernes", 5, 18, 1),
    Among::new("eres", 4, 18, 1),
    Among::new("ens", 3, 16, 1),
    Among::new("hedens", 6, 24, 1),
    Among::new("erens", 5, 24, 1),
    Among::new("ers", 3, 16, 1),
    Among::new("ets", 3, 16, 1),
    Among::new("erets", 5, 28, 1),
    Among::new("et", 2, -1, 1),
    Among::new("eret", 4, 30, 1),
];

const A_1: &[Among] = &[
    Among::new("gd", 2, -1, -1),
    Among::new("dt", 2, -1, -1),
    Among::new("gt", 2, -1, -1),
    Among::new("kt", 2, -1, -1),
];

const A_2: &[Among] = &[
    Among::new("ig", 2, -1, 1),
    Among::new("lig", 3, 0, 1),
    Among::new("elig", 4, 1, 1),
    Among::new("els", 3, -1, 1),
    Among::new("løst", 4, -1, 2),
];

fn r_consonant_pair(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_3: isize;
    v_1 = m.limit - m.cursor;
    if m.cursor < m.var(0) {
        return Ok(false);
    }
    v_3 = m.limit_backward;
    m.limit_backward = m.var(0);
    m.ket = m.cursor;
    if m.find_among_b(A_1)? == 0 {
        m.limit_backward = v_3;
        return Ok(false);
    }
    m.bra = m.cursor;
    m.limit_backward = v_3;
    m.cursor = m.limit - v_1;
    if m.cursor <= m.limit_backward {
        return Ok(false);
    }
    m.cursor -= 1;
    m.bra = m.cursor;
    m.slice_from("")?;
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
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
    let mut v_13: isize;
    let mut v_15: isize;
    let mut S_ch: String;
    m.set_var(0, m.limit);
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
        m.set_var(0, m.cursor);
    }
    m.cursor = v_1;
    v_3 = m.cursor;
    if m.cursor + 3 > m.limit {
        return Ok(false);
    }
    m.cursor += 3;
    'lab0_6: {
        if m.var(0) >= m.cursor {
            break 'lab0_6;
        }
        m.set_var(0, m.cursor);
    }
    m.cursor = v_3;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_4 = m.limit - m.cursor;
    'lab0_7: {
        if m.cursor < m.var(0) {
            break 'lab0_7;
        }
        v_6 = m.limit_backward;
        m.limit_backward = m.var(0);
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            m.limit_backward = v_6;
            break 'lab0_7;
        }
        m.bra = m.cursor;
        m.limit_backward = v_6;
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            if !m.in_grouping_b(&G_S_ENDING)? {
                break 'lab0_7;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_4;
    v_7 = m.limit - m.cursor;
    r_consonant_pair(m)?;
    m.cursor = m.limit - v_7;
    v_8 = m.limit - m.cursor;
    'lab0_8: {
        v_9 = m.limit - m.cursor;
        'lab1_9: {
            m.ket = m.cursor;
            if !m.eq_s_b("st")? {
                break 'lab1_9;
            }
            m.bra = m.cursor;
            if !m.eq_s_b("ig")? {
                break 'lab1_9;
            }
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_9;
        if m.cursor < m.var(0) {
            break 'lab0_8;
        }
        v_11 = m.limit_backward;
        m.limit_backward = m.var(0);
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            m.limit_backward = v_11;
            break 'lab0_8;
        }
        m.bra = m.cursor;
        m.limit_backward = v_11;
        if among_var == 1 {
            m.slice_from("")?;
            v_12 = m.limit - m.cursor;
            r_consonant_pair(m)?;
            m.cursor = m.limit - v_12;
        } else {
            m.slice_from("løs")?;
        }
    }
    m.cursor = m.limit - v_8;
    v_13 = m.limit - m.cursor;
    'lab0_10: {
        if m.cursor < m.var(0) {
            break 'lab0_10;
        }
        v_15 = m.limit_backward;
        m.limit_backward = m.var(0);
        m.ket = m.cursor;
        if !m.in_grouping_b(&G_UNDOUBLE_C)? {
            m.limit_backward = v_15;
            break 'lab0_10;
        }
        m.bra = m.cursor;
        S_ch = m.slice_to()?;
        m.limit_backward = v_15;
        if !m.eq_s_b(&S_ch)? {
            break 'lab0_10;
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_13;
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
