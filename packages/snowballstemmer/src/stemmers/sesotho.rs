//! Translated from `sesotho_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x208222000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("ba", 2, -1, -1),
    Among::new("boi", 3, -1, -1),
    Among::new("le", 2, -1, -1),
    Among::new("li", 2, -1, -1),
    Among::new("ma", 2, -1, -1),
    Among::new("me", 2, -1, -1),
    Among::new("mo", 2, -1, -1),
    Among::new("se", 2, -1, -1),
];

const A_1: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("ela", 3, 0, 1),
    Among::new("isa", 3, 0, 1),
    Among::new("wa", 2, 0, 1),
    Among::new("ile", 3, -1, 1),
    Among::new("etse", 4, -1, 1),
    Among::new("ang", 3, -1, 1),
    Among::new("eng", 3, -1, 1),
    Among::new("ong", 3, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("ana", 3, -1, 1),
    Among::new("nyana", 5, 0, 1),
    Among::new("oa", 2, -1, 1),
    Among::new("i", 1, -1, 1),
    Among::new("ano", 3, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut I_pV: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    v_1 = m.cursor;
    if !m.go_out_grouping(&G_V)? {
        return Ok(false);
    }
    m.cursor += 1;
    I_pV = m.cursor;
    m.cursor = v_1;
    v_2 = m.cursor;
    if m.cursor + 2 > m.limit {
        return Ok(false);
    }
    m.cursor += 2;
    'lab0_1: {
        if m.cursor <= I_pV {
            break 'lab0_1;
        }
        I_pV = m.cursor;
    }
    m.cursor = v_2;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_3 = m.limit - m.cursor;
    'lab0_2: {
        if m.cursor < I_pV {
            break 'lab0_2;
        }
        v_5 = m.limit_backward;
        m.limit_backward = I_pV;
        m.ket = m.cursor;
        if m.find_among_b(A_2)? == 0 {
            m.limit_backward = v_5;
            break 'lab0_2;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.limit_backward = v_5;
    }
    m.cursor = m.limit - v_3;
    v_6 = m.limit - m.cursor;
    'lab0_3: {
        if m.cursor < I_pV {
            break 'lab0_3;
        }
        v_8 = m.limit_backward;
        m.limit_backward = I_pV;
        m.ket = m.cursor;
        if m.find_among_b(A_1)? == 0 {
            m.limit_backward = v_8;
            break 'lab0_3;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.limit_backward = v_8;
    }
    m.cursor = m.limit - v_6;
    m.cursor = m.limit_backward;
    v_9 = m.cursor;
    'lab0_4: {
        m.bra = m.cursor;
        if m.find_among(A_0)? == 0 {
            break 'lab0_4;
        }
        m.ket = m.cursor;
        v_10 = m.cursor;
        if m.cursor >= m.limit {
            break 'lab0_4;
        }
        m.cursor += 1;
        if m.cursor >= m.limit {
            break 'lab0_4;
        }
        m.cursor = v_10;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_4;
        }
        m.cursor += 1;
        m.slice_from("")?;
    }
    m.cursor = v_9;
    return Ok(true);
}
