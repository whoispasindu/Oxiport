//! Translated from `hungarian_stemmer.py` by `generate/translate.py`. Do not edit.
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
    0x208222000000000000000000000000,
    &['á', 'é', 'í', 'ó', 'ö', 'ú', 'ü', 'ő', 'ű'],
);

const A_0: &[Among] = &[Among::new("á", 1, -1, 1), Among::new("é", 1, -1, 2)];

const AS_0: &[&str] = &["a", "e"];

const A_1: &[Among] = &[
    Among::new("bb", 2, -1, -1),
    Among::new("cc", 2, -1, -1),
    Among::new("dd", 2, -1, -1),
    Among::new("ff", 2, -1, -1),
    Among::new("gg", 2, -1, -1),
    Among::new("jj", 2, -1, -1),
    Among::new("kk", 2, -1, -1),
    Among::new("ll", 2, -1, -1),
    Among::new("mm", 2, -1, -1),
    Among::new("nn", 2, -1, -1),
    Among::new("pp", 2, -1, -1),
    Among::new("rr", 2, -1, -1),
    Among::new("ccs", 3, -1, -1),
    Among::new("ss", 2, -1, -1),
    Among::new("zzs", 3, -1, -1),
    Among::new("tt", 2, -1, -1),
    Among::new("vv", 2, -1, -1),
    Among::new("ggy", 3, -1, -1),
    Among::new("lly", 3, -1, -1),
    Among::new("nny", 3, -1, -1),
    Among::new("tty", 3, -1, -1),
    Among::new("ssz", 3, -1, -1),
    Among::new("zz", 2, -1, -1),
];

const A_2: &[Among] = &[Among::new("al", 2, -1, 1), Among::new("el", 2, -1, 1)];

const A_3: &[Among] = &[
    Among::new("ba", 2, -1, -1),
    Among::new("ra", 2, -1, -1),
    Among::new("be", 2, -1, -1),
    Among::new("re", 2, -1, -1),
    Among::new("ig", 2, -1, -1),
    Among::new("nak", 3, -1, -1),
    Among::new("nek", 3, -1, -1),
    Among::new("val", 3, -1, -1),
    Among::new("vel", 3, -1, -1),
    Among::new("ul", 2, -1, -1),
    Among::new("nál", 3, -1, -1),
    Among::new("nél", 3, -1, -1),
    Among::new("ból", 3, -1, -1),
    Among::new("ról", 3, -1, -1),
    Among::new("tól", 3, -1, -1),
    Among::new("ül", 2, -1, -1),
    Among::new("ből", 3, -1, -1),
    Among::new("ről", 3, -1, -1),
    Among::new("től", 3, -1, -1),
    Among::new("n", 1, -1, -1),
    Among::new("an", 2, 19, -1),
    Among::new("ban", 3, 20, -1),
    Among::new("en", 2, 19, -1),
    Among::new("ben", 3, 22, -1),
    Among::new("képpen", 6, 22, -1),
    Among::new("on", 2, 19, -1),
    Among::new("ön", 2, 19, -1),
    Among::new("képp", 4, -1, -1),
    Among::new("kor", 3, -1, -1),
    Among::new("t", 1, -1, -1),
    Among::new("at", 2, 29, -1),
    Among::new("et", 2, 29, -1),
    Among::new("ként", 4, 29, -1),
    Among::new("anként", 6, 32, -1),
    Among::new("enként", 6, 32, -1),
    Among::new("onként", 6, 32, -1),
    Among::new("ot", 2, 29, -1),
    Among::new("ért", 3, 29, -1),
    Among::new("öt", 2, 29, -1),
    Among::new("hez", 3, -1, -1),
    Among::new("hoz", 3, -1, -1),
    Among::new("höz", 3, -1, -1),
    Among::new("vá", 2, -1, -1),
    Among::new("vé", 2, -1, -1),
];

const A_4: &[Among] = &[
    Among::new("án", 2, -1, 2),
    Among::new("én", 2, -1, 1),
    Among::new("ánként", 6, -1, 2),
];

const AS_4: &[&str] = &["e", "a"];

const A_5: &[Among] = &[
    Among::new("stul", 4, -1, 1),
    Among::new("astul", 5, 0, 1),
    Among::new("ástul", 5, 0, 2),
    Among::new("stül", 4, -1, 1),
    Among::new("estül", 5, 3, 1),
    Among::new("éstül", 5, 3, 3),
];

const AS_5: &[&str] = &["", "a", "e"];

const A_6: &[Among] = &[Among::new("á", 1, -1, 1), Among::new("é", 1, -1, 1)];

const A_7: &[Among] = &[
    Among::new("k", 1, -1, 3),
    Among::new("ak", 2, 0, 3),
    Among::new("ek", 2, 0, 3),
    Among::new("ok", 2, 0, 3),
    Among::new("ák", 2, 0, 1),
    Among::new("ék", 2, 0, 2),
    Among::new("ök", 2, 0, 3),
];

const AS_7: &[&str] = &["a", "e", ""];

const A_8: &[Among] = &[
    Among::new("éi", 2, -1, 1),
    Among::new("áéi", 3, 0, 3),
    Among::new("ééi", 3, 0, 2),
    Among::new("é", 1, -1, 1),
    Among::new("ké", 2, 3, 1),
    Among::new("aké", 3, 4, 1),
    Among::new("eké", 3, 4, 1),
    Among::new("oké", 3, 4, 1),
    Among::new("áké", 3, 4, 3),
    Among::new("éké", 3, 4, 2),
    Among::new("öké", 3, 4, 1),
    Among::new("éé", 2, 3, 2),
];

const AS_8: &[&str] = &["", "e", "a"];

const A_9: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("ja", 2, 0, 1),
    Among::new("d", 1, -1, 1),
    Among::new("ad", 2, 2, 1),
    Among::new("ed", 2, 2, 1),
    Among::new("od", 2, 2, 1),
    Among::new("ád", 2, 2, 2),
    Among::new("éd", 2, 2, 3),
    Among::new("öd", 2, 2, 1),
    Among::new("e", 1, -1, 1),
    Among::new("je", 2, 9, 1),
    Among::new("nk", 2, -1, 1),
    Among::new("unk", 3, 11, 1),
    Among::new("ánk", 3, 11, 2),
    Among::new("énk", 3, 11, 3),
    Among::new("ünk", 3, 11, 1),
    Among::new("uk", 2, -1, 1),
    Among::new("juk", 3, 16, 1),
    Among::new("ájuk", 4, 17, 2),
    Among::new("ük", 2, -1, 1),
    Among::new("jük", 3, 19, 1),
    Among::new("éjük", 4, 20, 3),
    Among::new("m", 1, -1, 1),
    Among::new("am", 2, 22, 1),
    Among::new("em", 2, 22, 1),
    Among::new("om", 2, 22, 1),
    Among::new("ám", 2, 22, 2),
    Among::new("ém", 2, 22, 3),
    Among::new("o", 1, -1, 1),
    Among::new("á", 1, -1, 2),
    Among::new("é", 1, -1, 3),
];

const AS_9: &[&str] = &["", "a", "e"];

const A_10: &[Among] = &[
    Among::new("id", 2, -1, 1),
    Among::new("aid", 3, 0, 1),
    Among::new("jaid", 4, 1, 1),
    Among::new("eid", 3, 0, 1),
    Among::new("jeid", 4, 3, 1),
    Among::new("áid", 3, 0, 2),
    Among::new("éid", 3, 0, 3),
    Among::new("i", 1, -1, 1),
    Among::new("ai", 2, 7, 1),
    Among::new("jai", 3, 8, 1),
    Among::new("ei", 2, 7, 1),
    Among::new("jei", 3, 10, 1),
    Among::new("ái", 2, 7, 2),
    Among::new("éi", 2, 7, 3),
    Among::new("itek", 4, -1, 1),
    Among::new("eitek", 5, 14, 1),
    Among::new("jeitek", 6, 15, 1),
    Among::new("éitek", 5, 14, 3),
    Among::new("ik", 2, -1, 1),
    Among::new("aik", 3, 18, 1),
    Among::new("jaik", 4, 19, 1),
    Among::new("eik", 3, 18, 1),
    Among::new("jeik", 4, 21, 1),
    Among::new("áik", 3, 18, 2),
    Among::new("éik", 3, 18, 3),
    Among::new("ink", 3, -1, 1),
    Among::new("aink", 4, 25, 1),
    Among::new("jaink", 5, 26, 1),
    Among::new("eink", 4, 25, 1),
    Among::new("jeink", 5, 28, 1),
    Among::new("áink", 4, 25, 2),
    Among::new("éink", 4, 25, 3),
    Among::new("aitok", 5, -1, 1),
    Among::new("jaitok", 6, 32, 1),
    Among::new("áitok", 5, -1, 2),
    Among::new("im", 2, -1, 1),
    Among::new("aim", 3, 35, 1),
    Among::new("jaim", 4, 36, 1),
    Among::new("eim", 3, 35, 1),
    Among::new("jeim", 4, 38, 1),
    Among::new("áim", 3, 35, 2),
    Among::new("éim", 3, 35, 3),
];

const AS_10: &[&str] = &["", "a", "e"];

fn r_double(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    v_1 = m.limit - m.cursor;
    if m.find_among_b(A_1)? == 0 {
        return Ok(false);
    }
    m.cursor = m.limit - v_1;
    return Ok(true);
}

fn r_undouble(m: &mut Machine) -> Step<bool> {
    if m.cursor <= m.limit_backward {
        return Ok(false);
    }
    m.cursor -= 1;
    m.ket = m.cursor;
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
    let mut I_p1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut among_var: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    v_1 = m.cursor;
    'lab0_1: {
        I_p1 = m.limit;
        'repeat2: {
            v_2 = m.cursor;
            'lab1_3: {
                if !m.in_grouping(&G_V)? {
                    break 'lab1_3;
                }
                v_3 = m.cursor;
                'lab2_4: {
                    if !m.go_in_grouping(&G_V)? {
                        break 'lab2_4;
                    }
                    m.cursor += 1;
                    I_p1 = m.cursor;
                }
                m.cursor = v_3;
                break 'repeat2;
            }
            m.cursor = v_2;
            if !m.go_out_grouping(&G_V)? {
                break 'lab0_1;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
        }
    }
    m.cursor = v_1;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_4 = m.limit - m.cursor;
    'lab0_5: {
        m.ket = m.cursor;
        if m.find_among_b(A_2)? == 0 {
            break 'lab0_5;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_5;
        }
        if !r_double(m)? {
            break 'lab0_5;
        }
        m.slice_from("")?;
        if !r_undouble(m)? {
            break 'lab0_5;
        }
    }
    m.cursor = m.limit - v_4;
    v_5 = m.limit - m.cursor;
    'lab0_6: {
        m.ket = m.cursor;
        if m.find_among_b(A_3)? == 0 {
            break 'lab0_6;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_6;
        }
        m.slice_from("")?;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            break 'lab0_6;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_6;
        }
        m.slice_from(pick(AS_0, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_5;
    v_6 = m.limit - m.cursor;
    'lab0_7: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_4)?;
        if among_var == 0 {
            break 'lab0_7;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_7;
        }
        m.slice_from(pick(AS_4, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_6;
    v_7 = m.limit - m.cursor;
    'lab0_8: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_5)?;
        if among_var == 0 {
            break 'lab0_8;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_8;
        }
        m.slice_from(pick(AS_5, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_7;
    v_8 = m.limit - m.cursor;
    'lab0_9: {
        m.ket = m.cursor;
        if m.find_among_b(A_6)? == 0 {
            break 'lab0_9;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_9;
        }
        if !r_double(m)? {
            break 'lab0_9;
        }
        m.slice_from("")?;
        if !r_undouble(m)? {
            break 'lab0_9;
        }
    }
    m.cursor = m.limit - v_8;
    v_9 = m.limit - m.cursor;
    'lab0_10: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_8)?;
        if among_var == 0 {
            break 'lab0_10;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_10;
        }
        m.slice_from(pick(AS_8, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_9;
    v_10 = m.limit - m.cursor;
    'lab0_11: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_9)?;
        if among_var == 0 {
            break 'lab0_11;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_11;
        }
        m.slice_from(pick(AS_9, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_10;
    v_11 = m.limit - m.cursor;
    'lab0_12: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_10)?;
        if among_var == 0 {
            break 'lab0_12;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_12;
        }
        m.slice_from(pick(AS_10, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_11;
    v_12 = m.limit - m.cursor;
    'lab0_13: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_7)?;
        if among_var == 0 {
            break 'lab0_13;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_13;
        }
        m.slice_from(pick(AS_7, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_12;
    m.cursor = m.limit_backward;
    return Ok(true);
}
