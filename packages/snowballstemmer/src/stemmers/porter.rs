//! Translated from `porter_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &[]);

const G_V_WXY: Grouping = Grouping::new(0x3a08222020000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("s", 1, -1, 3),
    Among::new("ies", 3, 0, 2),
    Among::new("sses", 4, 0, 1),
    Among::new("ss", 2, 0, -1),
];

const AS_0: &[&str] = &["ss", "i", ""];

const A_1: &[Among] = &[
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

const A_2: &[Among] = &[
    Among::new("ed", 2, -1, 2),
    Among::new("eed", 3, 0, 1),
    Among::new("ing", 3, -1, 2),
];

const A_3: &[Among] = &[
    Among::new("anci", 4, -1, 3),
    Among::new("enci", 4, -1, 2),
    Among::new("abli", 4, -1, 4),
    Among::new("eli", 3, -1, 6),
    Among::new("alli", 4, -1, 9),
    Among::new("ousli", 5, -1, 11),
    Among::new("entli", 5, -1, 5),
    Among::new("aliti", 5, -1, 9),
    Among::new("biliti", 6, -1, 13),
    Among::new("iviti", 5, -1, 12),
    Among::new("tional", 6, -1, 1),
    Among::new("ational", 7, 10, 8),
    Among::new("alism", 5, -1, 9),
    Among::new("ation", 5, -1, 8),
    Among::new("ization", 7, 13, 7),
    Among::new("izer", 4, -1, 7),
    Among::new("ator", 4, -1, 8),
    Among::new("iveness", 7, -1, 12),
    Among::new("fulness", 7, -1, 10),
    Among::new("ousness", 7, -1, 11),
];

const AS_3: &[&str] = &[
    "tion", "ence", "ance", "able", "ent", "e", "ize", "ate", "al", "ful", "ous", "ive", "ble",
];

const A_4: &[Among] = &[
    Among::new("icate", 5, -1, 2),
    Among::new("ative", 5, -1, 3),
    Among::new("alize", 5, -1, 1),
    Among::new("iciti", 5, -1, 2),
    Among::new("ical", 4, -1, 2),
    Among::new("ful", 3, -1, 3),
    Among::new("ness", 4, -1, 3),
];

const AS_4: &[&str] = &["al", "ic", ""];

const A_5: &[Among] = &[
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
    Among::new("ou", 2, -1, 1),
];

fn r_shortv(m: &mut Machine) -> Step<bool> {
    if !m.out_grouping_b(&G_V_WXY)? {
        return Ok(false);
    }
    if !m.in_grouping_b(&G_V)? {
        return Ok(false);
    }
    return Ok(m.out_grouping_b(&G_V)?);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut B_Y_found: bool;
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut among_var: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut c: isize;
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
    B_Y_found = false;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
            break 'lab0_1;
        }
        m.cursor += 1;
        m.ket = m.cursor;
        m.slice_from("Y")?;
        B_Y_found = true;
    }
    m.cursor = v_1;
    v_2 = m.cursor;
    'lab0_2: {
        'repeat3: loop {
            v_3 = m.cursor;
            'lab1_4: {
                'repeat5: loop {
                    v_4 = m.cursor;
                    'lab2_6: {
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_6;
                        }
                        m.bra = m.cursor;
                        if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                            break 'lab2_6;
                        }
                        m.cursor += 1;
                        m.ket = m.cursor;
                        m.cursor = v_4;
                        break 'repeat5;
                    }
                    m.cursor = v_4;
                    if m.cursor >= m.limit {
                        break 'lab1_4;
                    }
                    m.cursor += 1;
                }
                m.slice_from("Y")?;
                B_Y_found = true;
                continue 'repeat3;
            }
            m.cursor = v_3;
            break 'repeat3;
        }
    }
    m.cursor = v_2;
    I_p1 = m.limit;
    I_p2 = m.limit;
    v_5 = m.cursor;
    'lab0_7: {
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_7;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_7;
        }
        m.cursor += 1;
        I_p1 = m.cursor;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_7;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_7;
        }
        m.cursor += 1;
        I_p2 = m.cursor;
    }
    m.cursor = v_5;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_6 = m.limit - m.cursor;
    'lab0_8: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            break 'lab0_8;
        }
        m.bra = m.cursor;
        if among_var > 0 {
            m.slice_from(pick(AS_0, among_var - 1)?)?;
        }
    }
    m.cursor = m.limit - v_6;
    v_7 = m.limit - m.cursor;
    'lab0_9: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_9;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_p1 > m.cursor {
                break 'lab0_9;
            }
            m.slice_from("ee")?;
        } else {
            v_8 = m.limit - m.cursor;
            if !m.go_out_grouping_b(&G_V)? {
                break 'lab0_9;
            }
            m.cursor -= 1;
            m.cursor = m.limit - v_8;
            m.slice_from("")?;
            v_9 = m.limit - m.cursor;
            among_var = m.find_among_b(A_1)?;
            m.cursor = m.limit - v_9;
            match among_var {
                1 => {
                    c = m.cursor;
                    m.insert(m.cursor, m.cursor, "e")?;
                    m.cursor = c;
                }
                2 => {
                    m.ket = m.cursor;
                    if m.cursor <= m.limit_backward {
                        break 'lab0_9;
                    }
                    m.cursor -= 1;
                    m.bra = m.cursor;
                    m.slice_from("")?;
                }
                _ => {
                    if m.cursor != I_p1 {
                        break 'lab0_9;
                    }
                    v_10 = m.limit - m.cursor;
                    if !r_shortv(m)? {
                        break 'lab0_9;
                    }
                    m.cursor = m.limit - v_10;
                    c = m.cursor;
                    m.insert(m.cursor, m.cursor, "e")?;
                    m.cursor = c;
                }
            }
        }
    }
    m.cursor = m.limit - v_7;
    v_11 = m.limit - m.cursor;
    'lab0_10: {
        m.ket = m.cursor;
        'repeat11: {
            'lab1_12: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'y' {
                    break 'lab1_12;
                }
                m.cursor -= 1;
                break 'repeat11;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'Y' {
                break 'lab0_10;
            }
            m.cursor -= 1;
        }
        m.bra = m.cursor;
        if !m.go_out_grouping_b(&G_V)? {
            break 'lab0_10;
        }
        m.cursor -= 1;
        m.slice_from("i")?;
    }
    m.cursor = m.limit - v_11;
    v_12 = m.limit - m.cursor;
    'lab0_13: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_3)?;
        if among_var == 0 {
            break 'lab0_13;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_13;
        }
        m.slice_from(pick(AS_3, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_12;
    v_13 = m.limit - m.cursor;
    'lab0_14: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_4)?;
        if among_var == 0 {
            break 'lab0_14;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_14;
        }
        m.slice_from(pick(AS_4, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_13;
    v_14 = m.limit - m.cursor;
    'lab0_15: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_5)?;
        if among_var == 0 {
            break 'lab0_15;
        }
        m.bra = m.cursor;
        if I_p2 > m.cursor {
            break 'lab0_15;
        }
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            'repeat16: {
                'lab1_17: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                        break 'lab1_17;
                    }
                    m.cursor -= 1;
                    break 'repeat16;
                }
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 't' {
                    break 'lab0_15;
                }
                m.cursor -= 1;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_14;
    v_15 = m.limit - m.cursor;
    'lab0_18: {
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
            break 'lab0_18;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        'repeat19: {
            'lab1_20: {
                if I_p2 > m.cursor {
                    break 'lab1_20;
                }
                break 'repeat19;
            }
            if I_p1 > m.cursor {
                break 'lab0_18;
            }
            v_16 = m.limit - m.cursor;
            'lab1_21: {
                if !r_shortv(m)? {
                    break 'lab1_21;
                }
                break 'lab0_18;
            }
            m.cursor = m.limit - v_16;
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_15;
    v_17 = m.limit - m.cursor;
    'lab0_22: {
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'l' {
            break 'lab0_22;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        if I_p2 > m.cursor {
            break 'lab0_22;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'l' {
            break 'lab0_22;
        }
        m.cursor -= 1;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_17;
    m.cursor = m.limit_backward;
    v_18 = m.cursor;
    'lab0_23: {
        if !B_Y_found {
            break 'lab0_23;
        }
        'repeat24: loop {
            v_19 = m.cursor;
            'lab1_25: {
                'repeat26: loop {
                    v_20 = m.cursor;
                    'lab2_27: {
                        m.bra = m.cursor;
                        if m.cursor == m.limit || m.char_at(m.cursor)? != 'Y' {
                            break 'lab2_27;
                        }
                        m.cursor += 1;
                        m.ket = m.cursor;
                        m.cursor = v_20;
                        break 'repeat26;
                    }
                    m.cursor = v_20;
                    if m.cursor >= m.limit {
                        break 'lab1_25;
                    }
                    m.cursor += 1;
                }
                m.slice_from("y")?;
                continue 'repeat24;
            }
            m.cursor = v_19;
            break 'repeat24;
        }
    }
    m.cursor = v_18;
    return Ok(true);
}
