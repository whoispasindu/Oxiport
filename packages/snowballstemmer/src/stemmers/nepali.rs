//! Translated from `nepali_stemmer.py` by `generate/translate.py`. Do not edit.
#![allow(
    clippy::all,
    non_snake_case,
    unreachable_code,
    unused_assignments,
    unused_labels
)]
#![allow(unused_mut, unused_parens, unused_variables)]

use crate::among::Among;
use crate::machine::{Machine, Step};

const A_0: &[Among] = &[
    Among::new("ल\u{93e}इ", 3, -1, 1),
    Among::new("ल\u{93e}ई", 3, -1, 1),
    Among::new("स\u{901}ग", 3, -1, 1),
    Among::new("स\u{902}ग", 3, -1, 1),
    Among::new("म\u{93e}र\u{94d}फत", 6, -1, 1),
    Among::new("रत", 2, -1, 1),
    Among::new("क\u{93e}", 2, -1, 2),
    Among::new("म\u{93e}", 2, -1, 1),
    Among::new("द\u{94d}व\u{93e}र\u{93e}", 6, -1, 1),
    Among::new("क\u{93f}", 2, -1, 2),
    Among::new("पछ\u{93f}", 3, -1, 1),
    Among::new("क\u{940}", 2, -1, 2),
    Among::new("ल\u{947}", 2, -1, 1),
    Among::new("क\u{948}", 2, -1, 2),
    Among::new("स\u{901}ग\u{948}", 4, -1, 1),
    Among::new("म\u{948}", 2, -1, 1),
    Among::new("क\u{94b}", 2, -1, 2),
];

const A_1: &[Among] = &[
    Among::new("\u{901}", 1, -1, 1),
    Among::new("\u{902}", 1, -1, 1),
    Among::new("\u{948}", 1, -1, 2),
];

const A_2: &[Among] = &[
    Among::new("थ\u{93f}ए", 3, -1, 1),
    Among::new("छ", 1, -1, 1),
    Among::new("इछ", 2, 1, 1),
    Among::new("एछ", 2, 1, 1),
    Among::new("\u{93f}छ", 2, 1, 1),
    Among::new("\u{947}छ", 2, 1, 1),
    Among::new("न\u{947}छ", 3, 5, 1),
    Among::new("ह\u{941}न\u{947}छ", 5, 6, 1),
    Among::new("इन\u{94d}छ", 4, 1, 1),
    Among::new("\u{93f}न\u{94d}छ", 4, 1, 1),
    Among::new("ह\u{941}न\u{94d}छ", 5, 1, 1),
    Among::new("एक\u{93e}", 3, -1, 1),
    Among::new("इएक\u{93e}", 4, 11, 1),
    Among::new("\u{93f}एक\u{93e}", 4, 11, 1),
    Among::new("\u{947}क\u{93e}", 3, -1, 1),
    Among::new("न\u{947}क\u{93e}", 4, 14, 1),
    Among::new("द\u{93e}", 2, -1, 1),
    Among::new("इद\u{93e}", 3, 16, 1),
    Among::new("\u{93f}द\u{93e}", 3, 16, 1),
    Among::new("द\u{947}ख\u{93f}", 4, -1, 1),
    Among::new("म\u{93e}थ\u{93f}", 4, -1, 1),
    Among::new("एक\u{940}", 3, -1, 1),
    Among::new("इएक\u{940}", 4, 21, 1),
    Among::new("\u{93f}एक\u{940}", 4, 21, 1),
    Among::new("\u{947}क\u{940}", 3, -1, 1),
    Among::new("द\u{947}ख\u{940}", 4, -1, 1),
    Among::new("थ\u{940}", 2, -1, 1),
    Among::new("द\u{940}", 2, -1, 1),
    Among::new("छ\u{941}", 2, -1, 1),
    Among::new("एछ\u{941}", 3, 28, 1),
    Among::new("\u{947}छ\u{941}", 3, 28, 1),
    Among::new("न\u{947}छ\u{941}", 4, 30, 1),
    Among::new("न\u{941}", 2, -1, 1),
    Among::new("हर\u{941}", 3, -1, 1),
    Among::new("हर\u{942}", 3, -1, 1),
    Among::new("छ\u{947}", 2, -1, 1),
    Among::new("थ\u{947}", 2, -1, 1),
    Among::new("न\u{947}", 2, -1, 1),
    Among::new("एक\u{948}", 3, -1, 1),
    Among::new("\u{947}क\u{948}", 3, -1, 1),
    Among::new("न\u{947}क\u{948}", 4, 39, 1),
    Among::new("द\u{948}", 2, -1, 1),
    Among::new("इद\u{948}", 3, 41, 1),
    Among::new("\u{93f}द\u{948}", 3, 41, 1),
    Among::new("एक\u{94b}", 3, -1, 1),
    Among::new("इएक\u{94b}", 4, 44, 1),
    Among::new("\u{93f}एक\u{94b}", 4, 44, 1),
    Among::new("\u{947}क\u{94b}", 3, -1, 1),
    Among::new("न\u{947}क\u{94b}", 4, 47, 1),
    Among::new("द\u{94b}", 2, -1, 1),
    Among::new("इद\u{94b}", 3, 49, 1),
    Among::new("\u{93f}द\u{94b}", 3, 49, 1),
    Among::new("य\u{94b}", 2, -1, 1),
    Among::new("इय\u{94b}", 3, 52, 1),
    Among::new("भय\u{94b}", 3, 52, 1),
    Among::new("\u{93f}य\u{94b}", 3, 52, 1),
    Among::new("थ\u{93f}य\u{94b}", 4, 55, 1),
    Among::new("द\u{93f}य\u{94b}", 4, 55, 1),
    Among::new("थ\u{94d}य\u{94b}", 4, 52, 1),
    Among::new("छ\u{94c}", 2, -1, 1),
    Among::new("इछ\u{94c}", 3, 59, 1),
    Among::new("एछ\u{94c}", 3, 59, 1),
    Among::new("\u{93f}छ\u{94c}", 3, 59, 1),
    Among::new("\u{947}छ\u{94c}", 3, 59, 1),
    Among::new("न\u{947}छ\u{94c}", 4, 63, 1),
    Among::new("य\u{94c}", 2, -1, 1),
    Among::new("थ\u{93f}य\u{94c}", 4, 65, 1),
    Among::new("छ\u{94d}य\u{94c}", 4, 65, 1),
    Among::new("थ\u{94d}य\u{94c}", 4, 65, 1),
    Among::new("छन\u{94d}", 3, -1, 1),
    Among::new("इछन\u{94d}", 4, 69, 1),
    Among::new("एछन\u{94d}", 4, 69, 1),
    Among::new("\u{93f}छन\u{94d}", 4, 69, 1),
    Among::new("\u{947}छन\u{94d}", 4, 69, 1),
    Among::new("न\u{947}छन\u{94d}", 5, 73, 1),
    Among::new("ल\u{93e}न\u{94d}", 4, -1, 1),
    Among::new("छ\u{93f}न\u{94d}", 4, -1, 1),
    Among::new("थ\u{93f}न\u{94d}", 4, -1, 1),
    Among::new("पर\u{94d}", 3, -1, 1),
    Among::new("इस\u{94d}", 3, -1, 1),
    Among::new("थ\u{93f}इस\u{94d}", 5, 79, 1),
    Among::new("छस\u{94d}", 3, -1, 1),
    Among::new("इछस\u{94d}", 4, 81, 1),
    Among::new("एछस\u{94d}", 4, 81, 1),
    Among::new("\u{93f}छस\u{94d}", 4, 81, 1),
    Among::new("\u{947}छस\u{94d}", 4, 81, 1),
    Among::new("न\u{947}छस\u{94d}", 5, 85, 1),
    Among::new("\u{93f}स\u{94d}", 3, -1, 1),
    Among::new("थ\u{93f}स\u{94d}", 4, 87, 1),
    Among::new("छ\u{947}स\u{94d}", 4, -1, 1),
    Among::new("ह\u{94b}स\u{94d}", 4, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_1 = m.limit - m.cursor;
    'lab0_1: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            break 'lab0_1;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            'repeat2: {
                'lab1_3: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ए' {
                        break 'lab1_3;
                    }
                    m.cursor -= 1;
                    break 'repeat2;
                }
                'lab1_4: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\u{947}' {
                        break 'lab1_4;
                    }
                    m.cursor -= 1;
                    break 'repeat2;
                }
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_1;
    'repeat5: loop {
        v_2 = m.limit - m.cursor;
        'lab0_6: {
            v_3 = m.limit - m.cursor;
            'lab1_7: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_1)?;
                if among_var == 0 {
                    break 'lab1_7;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    'repeat8: {
                        'lab2_9: {
                            if !m.eq_s_b("य\u{94c}")? {
                                break 'lab2_9;
                            }
                            break 'repeat8;
                        }
                        'lab2_10: {
                            if !m.eq_s_b("छ\u{94c}")? {
                                break 'lab2_10;
                            }
                            break 'repeat8;
                        }
                        'lab2_11: {
                            if !m.eq_s_b("न\u{94c}")? {
                                break 'lab2_11;
                            }
                            break 'repeat8;
                        }
                        if !m.eq_s_b("थ\u{947}")? {
                            break 'lab1_7;
                        }
                    }
                    m.slice_from("")?;
                } else {
                    if !m.eq_s_b("त\u{94d}र")? {
                        break 'lab1_7;
                    }
                    m.slice_from("")?;
                }
            }
            m.cursor = m.limit - v_3;
            m.ket = m.cursor;
            if m.find_among_b(A_2)? == 0 {
                break 'lab0_6;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            continue 'repeat5;
        }
        m.cursor = m.limit - v_2;
        break 'repeat5;
    }
    m.cursor = m.limit_backward;
    return Ok(true);
}
