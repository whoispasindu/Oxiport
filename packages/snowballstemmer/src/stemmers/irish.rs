//! Translated from `irish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x208222000000000000000000000000, &['á', 'é', 'í', 'ó', 'ú']);

const A_0: &[Among] = &[
    Among::new("b'", 2, -1, 1),
    Among::new("bh", 2, -1, 4),
    Among::new("bhf", 3, 1, 2),
    Among::new("bp", 2, -1, 8),
    Among::new("ch", 2, -1, 5),
    Among::new("d'", 2, -1, 1),
    Among::new("d'fh", 4, 5, 2),
    Among::new("dh", 2, -1, 6),
    Among::new("dt", 2, -1, 9),
    Among::new("fh", 2, -1, 2),
    Among::new("gc", 2, -1, 5),
    Among::new("gh", 2, -1, 7),
    Among::new("h-", 2, -1, 1),
    Among::new("m'", 2, -1, 1),
    Among::new("mb", 2, -1, 4),
    Among::new("mh", 2, -1, 10),
    Among::new("n-", 2, -1, 1),
    Among::new("nd", 2, -1, 6),
    Among::new("ng", 2, -1, 7),
    Among::new("ph", 2, -1, 8),
    Among::new("sh", 2, -1, 3),
    Among::new("t-", 2, -1, 1),
    Among::new("th", 2, -1, 9),
    Among::new("ts", 2, -1, 3),
];

const AS_0: &[&str] = &["", "f", "s", "b", "c", "d", "g", "p", "t", "m"];

const A_1: &[Among] = &[
    Among::new("íochta", 6, -1, 1),
    Among::new("aíochta", 7, 0, 1),
    Among::new("ire", 3, -1, 2),
    Among::new("aire", 4, 2, 2),
    Among::new("abh", 3, -1, 1),
    Among::new("eabh", 4, 4, 1),
    Among::new("ibh", 3, -1, 1),
    Among::new("aibh", 4, 6, 1),
    Among::new("amh", 3, -1, 1),
    Among::new("eamh", 4, 8, 1),
    Among::new("imh", 3, -1, 1),
    Among::new("aimh", 4, 10, 1),
    Among::new("íocht", 5, -1, 1),
    Among::new("aíocht", 6, 12, 1),
    Among::new("irí", 3, -1, 2),
    Among::new("airí", 4, 14, 2),
];

const A_2: &[Among] = &[
    Among::new("óideacha", 8, -1, 6),
    Among::new("patacha", 7, -1, 5),
    Among::new("achta", 5, -1, 1),
    Among::new("arcachta", 8, 2, 2),
    Among::new("eachta", 6, 2, 1),
    Among::new("grafaíochta", 11, -1, 4),
    Among::new("paite", 5, -1, 5),
    Among::new("ach", 3, -1, 1),
    Among::new("each", 4, 7, 1),
    Among::new("óideach", 7, 8, 6),
    Among::new("gineach", 7, 8, 3),
    Among::new("patach", 6, 7, 5),
    Among::new("grafaíoch", 9, -1, 4),
    Among::new("pataigh", 7, -1, 5),
    Among::new("óidigh", 6, -1, 6),
    Among::new("achtúil", 7, -1, 1),
    Among::new("eachtúil", 8, 15, 1),
    Among::new("gineas", 6, -1, 3),
    Among::new("ginis", 5, -1, 3),
    Among::new("acht", 4, -1, 1),
    Among::new("arcacht", 7, 19, 2),
    Among::new("eacht", 5, 19, 1),
    Among::new("grafaíocht", 10, -1, 4),
    Among::new("arcachtaí", 9, -1, 2),
    Among::new("grafaíochtaí", 12, -1, 4),
];

const A_3: &[Among] = &[
    Among::new("imid", 4, -1, 1),
    Among::new("aimid", 5, 0, 1),
    Among::new("ímid", 4, -1, 1),
    Among::new("aímid", 5, 2, 1),
    Among::new("adh", 3, -1, 2),
    Among::new("eadh", 4, 4, 2),
    Among::new("faidh", 5, -1, 1),
    Among::new("fidh", 4, -1, 1),
    Among::new("áil", 3, -1, 2),
    Among::new("ain", 3, -1, 2),
    Among::new("tear", 4, -1, 2),
    Among::new("tar", 3, -1, 2),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut among_var: isize;
    let mut I_pV: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        among_var = m.find_among(A_0)?;
        if among_var == 0 {
            break 'lab0_1;
        }
        m.ket = m.cursor;
        m.slice_from(pick(AS_0, among_var - 1)?)?;
    }
    m.cursor = v_1;
    'lab0_2: {
        I_pV = m.limit;
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_2 = m.cursor;
        'lab1_3: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_3;
            }
            m.cursor += 1;
            I_pV = m.cursor;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_3;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_3;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_3;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_2;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_3 = m.limit - m.cursor;
    'lab0_4: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_1)?;
        if among_var == 0 {
            break 'lab0_4;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_p1 > m.cursor {
                break 'lab0_4;
            }
            m.slice_from("")?;
        } else {
            if I_p2 > m.cursor {
                break 'lab0_4;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_3;
    v_4 = m.limit - m.cursor;
    'lab0_5: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_5;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_p2 > m.cursor {
                break 'lab0_5;
            }
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                m.slice_from("arc")?;
            } else {
                if among_var == 3 {
                    m.slice_from("gin")?;
                } else {
                    if among_var == 4 {
                        m.slice_from("graf")?;
                    } else {
                        if among_var == 5 {
                            m.slice_from("paite")?;
                        } else {
                            m.slice_from("óid")?;
                        }
                    }
                }
            }
        }
    }
    m.cursor = m.limit - v_4;
    v_5 = m.limit - m.cursor;
    'lab0_6: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_3)?;
        if among_var == 0 {
            break 'lab0_6;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_pV > m.cursor {
                break 'lab0_6;
            }
            m.slice_from("")?;
        } else {
            if I_p1 > m.cursor {
                break 'lab0_6;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_5;
    m.cursor = m.limit_backward;
    return Ok(true);
}
