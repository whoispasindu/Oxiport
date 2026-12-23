//! Translated from `tamil_stemmer.py` by `generate/translate.py`. Do not edit.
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
use crate::slices::pick;

const A_0: &[Among] = &[
    Among::new("வ\u{bc1}", 2, -1, 3),
    Among::new("வ\u{bc2}", 2, -1, 4),
    Among::new("வ\u{bca}", 2, -1, 2),
    Among::new("வ\u{bcb}", 2, -1, 1),
];

const AS_0: &[&str] = &["ஓ", "ஒ", "உ", "ஊ"];

const A_1: &[Among] = &[
    Among::new("க", 1, -1, -1),
    Among::new("ங", 1, -1, -1),
    Among::new("ச", 1, -1, -1),
    Among::new("ஞ", 1, -1, -1),
    Among::new("த", 1, -1, -1),
    Among::new("ந", 1, -1, -1),
    Among::new("ப", 1, -1, -1),
    Among::new("ம", 1, -1, -1),
    Among::new("ய", 1, -1, -1),
    Among::new("வ", 1, -1, -1),
];

const A_2: &[Among] = &[
    Among::new("\u{bbf}", 1, -1, -1),
    Among::new("\u{bc0}", 1, -1, -1),
    Among::new("\u{bc8}", 1, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("\u{bbe}", 1, -1, -1),
    Among::new("\u{bbf}", 1, -1, -1),
    Among::new("\u{bc0}", 1, -1, -1),
    Among::new("\u{bc1}", 1, -1, -1),
    Among::new("\u{bc2}", 1, -1, -1),
    Among::new("\u{bc6}", 1, -1, -1),
    Among::new("\u{bc7}", 1, -1, -1),
    Among::new("\u{bc8}", 1, -1, -1),
];

const A_4: &[Among] = &[
    Among::new("", 0, -1, 2),
    Among::new("\u{bc8}", 1, 0, 1),
    Among::new("\u{bcd}", 1, 0, 1),
];

const AS_4: &[&str] = &["", "ம\u{bcd}"];

const A_5: &[Among] = &[
    Among::new("ந\u{bcd}த", 3, -1, 1),
    Among::new("ய", 1, -1, 1),
    Among::new("வ", 1, -1, 1),
    Among::new("ன\u{bc1}", 2, -1, 8),
    Among::new("\u{bc1}க\u{bcd}", 3, -1, 7),
    Among::new("\u{bc1}க\u{bcd}க\u{bcd}", 5, -1, 7),
    Among::new("ட\u{bcd}க\u{bcd}", 4, -1, 3),
    Among::new("ற\u{bcd}க\u{bcd}", 4, -1, 4),
    Among::new("ங\u{bcd}", 2, -1, 9),
    Among::new("ட\u{bcd}ட\u{bcd}", 4, -1, 5),
    Among::new("த\u{bcd}த\u{bcd}", 4, -1, 6),
    Among::new("ந\u{bcd}த\u{bcd}", 4, -1, 1),
    Among::new("ந\u{bcd}", 2, -1, 1),
    Among::new("ட\u{bcd}ப\u{bcd}", 4, -1, 3),
    Among::new("ய\u{bcd}", 2, -1, 2),
    Among::new("ன\u{bcd}ற\u{bcd}", 4, -1, 4),
    Among::new("வ\u{bcd}", 2, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("க", 1, -1, -1),
    Among::new("ச", 1, -1, -1),
    Among::new("ட", 1, -1, -1),
    Among::new("த", 1, -1, -1),
    Among::new("ப", 1, -1, -1),
    Among::new("ற", 1, -1, -1),
];

const A_7: &[Among] = &[
    Among::new("ஞ", 1, -1, -1),
    Among::new("ண", 1, -1, -1),
    Among::new("ந", 1, -1, -1),
    Among::new("ன", 1, -1, -1),
    Among::new("ம", 1, -1, -1),
    Among::new("ய", 1, -1, -1),
    Among::new("ர", 1, -1, -1),
    Among::new("ல", 1, -1, -1),
    Among::new("ள", 1, -1, -1),
    Among::new("ழ", 1, -1, -1),
    Among::new("வ", 1, -1, -1),
];

const A_8: &[Among] = &[
    Among::new("\u{bbe}", 1, -1, -1),
    Among::new("\u{bbf}", 1, -1, -1),
    Among::new("\u{bc0}", 1, -1, -1),
    Among::new("\u{bc1}", 1, -1, -1),
    Among::new("\u{bc2}", 1, -1, -1),
    Among::new("\u{bc6}", 1, -1, -1),
    Among::new("\u{bc7}", 1, -1, -1),
    Among::new("\u{bc8}", 1, -1, -1),
    Among::new("\u{bcd}", 1, -1, -1),
];

const A_9: &[Among] = &[
    Among::new("அ", 1, -1, -1),
    Among::new("இ", 1, -1, -1),
    Among::new("உ", 1, -1, -1),
];

const A_10: &[Among] = &[
    Among::new("கள\u{bcd}", 3, -1, 4),
    Among::new("\u{bc1}ங\u{bcd}கள\u{bcd}", 6, 0, 1),
    Among::new("ட\u{bcd}கள\u{bcd}", 5, 0, 3),
    Among::new("ற\u{bcd}கள\u{bcd}", 5, 0, 2),
];

const A_11: &[Among] = &[
    Among::new("\u{bbe}", 1, -1, -1),
    Among::new("\u{bc7}", 1, -1, -1),
    Among::new("\u{bcb}", 1, -1, -1),
];

const A_12: &[Among] = &[
    Among::new("ப\u{bbf}", 2, -1, -1),
    Among::new("வ\u{bbf}", 2, -1, -1),
];

const A_13: &[Among] = &[
    Among::new("பட\u{bcd}ட", 4, -1, 3),
    Among::new("பட\u{bcd}டண", 5, -1, 3),
    Among::new("த\u{bbe}ன", 3, -1, 3),
    Among::new("பட\u{bbf}த\u{bbe}ன", 6, 2, 3),
    Among::new("\u{bc6}ன", 2, -1, 1),
    Among::new("\u{bbe}க\u{bbf}ய", 4, -1, 1),
    Among::new("க\u{bc1}ர\u{bbf}ய", 5, -1, 3),
    Among::new("\u{bc1}ட\u{bc8}ய", 4, -1, 1),
    Among::new("ல\u{bcd}ல", 3, -1, 2),
    Among::new("\u{bc1}ள\u{bcd}ள", 4, -1, 1),
    Among::new("\u{bbe}க\u{bbf}", 3, -1, 1),
    Among::new("பட\u{bbf}", 3, -1, 3),
    Among::new("\u{bbf}ன\u{bcd}ற\u{bbf}", 5, -1, 1),
    Among::new("பற\u{bcd}ற\u{bbf}", 5, -1, 3),
    Among::new("பட\u{bc1}", 3, -1, 3),
    Among::new("வ\u{bbf}ட\u{bc1}", 4, -1, 3),
    Among::new("பட\u{bcd}ட\u{bc1}", 5, -1, 3),
    Among::new("வ\u{bbf}ட\u{bcd}ட\u{bc1}", 6, -1, 3),
    Among::new("பட\u{bcd}டத\u{bc1}", 6, -1, 3),
    Among::new("\u{bc6}ன\u{bcd}ற\u{bc1}", 5, -1, 1),
    Among::new("\u{bc1}ட\u{bc8}", 3, -1, 1),
    Among::new("\u{bbf}ல\u{bcd}ல\u{bc8}", 5, -1, 1),
    Among::new("\u{bc1}டன\u{bcd}", 4, -1, 1),
    Among::new("\u{bbf}டம\u{bcd}", 4, -1, 1),
    Among::new("\u{bc6}ல\u{bcd}ல\u{bbe}ம\u{bcd}", 7, -1, 3),
    Among::new("\u{bc6}ன\u{bc1}ம\u{bcd}", 5, -1, 1),
];

const A_14: &[Among] = &[
    Among::new("வ\u{bbf}ட", 3, -1, 2),
    Among::new("\u{bc0}", 1, -1, 7),
    Among::new("\u{bca}ட\u{bc1}", 3, -1, 2),
    Among::new("\u{bcb}ட\u{bc1}", 3, -1, 2),
    Among::new("த\u{bc1}", 2, -1, 6),
    Among::new("\u{bbf}ர\u{bc1}ந\u{bcd}த\u{bc1}", 7, 4, 2),
    Among::new("\u{bbf}ன\u{bcd}ற\u{bc1}", 5, -1, 2),
    Among::new("\u{bc1}ட\u{bc8}", 3, -1, 2),
    Among::new("ன\u{bc8}", 2, -1, 1),
    Among::new("கண\u{bcd}", 3, -1, 1),
    Among::new("\u{bbf}ன\u{bcd}", 3, -1, 3),
    Among::new("ம\u{bc1}ன\u{bcd}", 4, -1, 1),
    Among::new("\u{bbf}டம\u{bcd}", 4, -1, 4),
    Among::new("\u{bbf}ற\u{bcd}", 3, -1, 2),
    Among::new("ம\u{bc7}ற\u{bcd}", 4, -1, 1),
    Among::new("ல\u{bcd}", 2, -1, 5),
    Among::new("\u{bbe}மல\u{bcd}", 4, 15, 2),
    Among::new("\u{bbe}ல\u{bcd}", 3, 15, 2),
    Among::new("\u{bbf}ல\u{bcd}", 3, 15, 2),
    Among::new("ம\u{bc7}ல\u{bcd}", 4, 15, 1),
    Among::new("\u{bc1}ள\u{bcd}", 3, -1, 2),
    Among::new("க\u{bc0}ழ\u{bcd}", 4, -1, 1),
];

const A_15: &[Among] = &[
    Among::new("அ", 1, -1, -1),
    Among::new("ஆ", 1, -1, -1),
    Among::new("இ", 1, -1, -1),
    Among::new("ஈ", 1, -1, -1),
    Among::new("உ", 1, -1, -1),
    Among::new("ஊ", 1, -1, -1),
    Among::new("எ", 1, -1, -1),
    Among::new("ஏ", 1, -1, -1),
    Among::new("ஐ", 1, -1, -1),
    Among::new("ஒ", 1, -1, -1),
    Among::new("ஓ", 1, -1, -1),
    Among::new("ஔ", 1, -1, -1),
];

const A_16: &[Among] = &[
    Among::new("க", 1, -1, 1),
    Among::new("த", 1, -1, 1),
    Among::new("ன", 1, -1, 1),
    Among::new("ப", 1, -1, 1),
    Among::new("ய", 1, -1, 1),
    Among::new("\u{bbe}", 1, -1, 5),
    Among::new("க\u{bc1}", 2, -1, 6),
    Among::new("பட\u{bc1}", 3, -1, 1),
    Among::new("த\u{bc1}", 2, -1, 3),
    Among::new("\u{bbf}ற\u{bcd}ற\u{bc1}", 5, -1, 1),
    Among::new("ன\u{bc8}", 2, -1, 1),
    Among::new("வ\u{bc8}", 2, -1, 1),
    Among::new("னன\u{bcd}", 3, -1, 1),
    Among::new("பன\u{bcd}", 3, -1, 1),
    Among::new("வன\u{bcd}", 3, -1, 2),
    Among::new("\u{bbe}ன\u{bcd}", 3, -1, 4),
    Among::new("ன\u{bbe}ன\u{bcd}", 4, 15, 1),
    Among::new("ம\u{bbf}ன\u{bcd}", 4, -1, 1),
    Among::new("ன\u{bc6}ன\u{bcd}", 4, -1, 1),
    Among::new("\u{bc7}ன\u{bcd}", 3, -1, 5),
    Among::new("னம\u{bcd}", 3, -1, 1),
    Among::new("பம\u{bcd}", 3, -1, 1),
    Among::new("\u{bbe}ம\u{bcd}", 3, -1, 5),
    Among::new("க\u{bc1}ம\u{bcd}", 4, -1, 1),
    Among::new("ட\u{bc1}ம\u{bcd}", 4, -1, 5),
    Among::new("த\u{bc1}ம\u{bcd}", 4, -1, 1),
    Among::new("ற\u{bc1}ம\u{bcd}", 4, -1, 1),
    Among::new("\u{bc6}ம\u{bcd}", 3, -1, 5),
    Among::new("\u{bc7}ம\u{bcd}", 3, -1, 5),
    Among::new("\u{bcb}ம\u{bcd}", 3, -1, 5),
    Among::new("\u{bbe}ய\u{bcd}", 3, -1, 5),
    Among::new("னர\u{bcd}", 3, -1, 1),
    Among::new("பர\u{bcd}", 3, -1, 1),
    Among::new("\u{bc0}யர\u{bcd}", 4, -1, 5),
    Among::new("வர\u{bcd}", 3, -1, 1),
    Among::new("\u{bbe}ர\u{bcd}", 3, -1, 5),
    Among::new("ன\u{bbe}ர\u{bcd}", 4, 35, 1),
    Among::new("ம\u{bbe}ர\u{bcd}", 4, 35, 1),
    Among::new("க\u{bca}ண\u{bcd}ட\u{bbf}ர\u{bcd}", 8, -1, 1),
    Among::new("ன\u{bbf}ர\u{bcd}", 4, -1, 5),
    Among::new("\u{bc0}ர\u{bcd}", 3, -1, 5),
    Among::new("னள\u{bcd}", 3, -1, 1),
    Among::new("பள\u{bcd}", 3, -1, 1),
    Among::new("வள\u{bcd}", 3, -1, 1),
    Among::new("\u{bbe}ள\u{bcd}", 3, -1, 5),
    Among::new("ன\u{bbe}ள\u{bcd}", 4, 44, 1),
];

const A_17: &[Among] = &[
    Among::new("க\u{bbf}ற", 3, -1, -1),
    Among::new("க\u{bbf}ன\u{bcd}ற", 5, -1, -1),
    Among::new("\u{bbe}ந\u{bbf}ன\u{bcd}ற", 6, -1, -1),
    Among::new("க\u{bbf}ற\u{bcd}", 4, -1, -1),
    Among::new("க\u{bbf}ன\u{bcd}ற\u{bcd}", 6, -1, -1),
    Among::new("\u{bbe}ந\u{bbf}ன\u{bcd}ற\u{bcd}", 7, -1, -1),
];

fn r_fix_va_start(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    m.bra = m.cursor;
    among_var = m.find_among(A_0)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.ket = m.cursor;
    m.slice_from(pick(AS_0, among_var - 1)?)?;
    return Ok(true);
}

fn r_fix_endings(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    v_1 = m.cursor;
    'lab0_1: {
        'repeat2: loop {
            v_2 = m.cursor;
            'lab1_3: {
                if !r_fix_ending(m)? {
                    break 'lab1_3;
                }
                continue 'repeat2;
            }
            m.cursor = v_2;
            break 'repeat2;
        }
    }
    m.cursor = v_1;
    return Ok(true);
}

fn r_fix_ending(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    if m.len() < 4 {
        return Ok(false);
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    'repeat4: {
        v_1 = m.limit - m.cursor;
        'lab0_5: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_5)?;
            if among_var == 0 {
                break 'lab0_5;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    v_2 = m.limit - m.cursor;
                    if m.find_among_b(A_2)? == 0 {
                        break 'lab0_5;
                    }
                    m.cursor = m.limit - v_2;
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("ள\u{bcd}")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("ல\u{bcd}")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("ட\u{bc1}")?;
                            } else {
                                if among_var == 6 {
                                    if !(m.var(0) != 0) {
                                        break 'lab0_5;
                                    }
                                    'lab1_6: {
                                        if m.cursor <= m.limit_backward
                                            || m.char_at(m.cursor - 1)? != '\u{bc8}'
                                        {
                                            break 'lab1_6;
                                        }
                                        m.cursor -= 1;
                                        break 'lab0_5;
                                    }
                                    m.slice_from("ம\u{bcd}")?;
                                } else {
                                    if among_var == 7 {
                                        m.slice_from("\u{bcd}")?;
                                    } else {
                                        if among_var == 8 {
                                            v_3 = m.limit - m.cursor;
                                            'lab1_7: {
                                                if m.find_among_b(A_3)? == 0 {
                                                    break 'lab1_7;
                                                }
                                                break 'lab0_5;
                                            }
                                            m.cursor = m.limit - v_3;
                                            m.slice_from("")?;
                                        } else {
                                            among_var = m.find_among_b(A_4)?;
                                            m.slice_from(pick(AS_4, among_var - 1)?)?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            break 'repeat4;
        }
        m.cursor = m.limit - v_1;
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\u{bcd}' {
            return Ok(false);
        }
        m.cursor -= 1;
        'repeat8: {
            v_4 = m.limit - m.cursor;
            'lab0_9: {
                if m.find_among_b(A_6)? == 0 {
                    break 'lab0_9;
                }
                v_5 = m.limit - m.cursor;
                'lab1_10: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\u{bcd}' {
                        m.cursor = m.limit - v_5;
                        break 'lab1_10;
                    }
                    m.cursor -= 1;
                    if m.find_among_b(A_6)? == 0 {
                        m.cursor = m.limit - v_5;
                        break 'lab1_10;
                    }
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                break 'repeat8;
            }
            m.cursor = m.limit - v_4;
            'lab0_11: {
                if m.find_among_b(A_7)? == 0 {
                    break 'lab0_11;
                }
                m.bra = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\u{bcd}' {
                    break 'lab0_11;
                }
                m.cursor -= 1;
                m.slice_from("")?;
                break 'repeat8;
            }
            m.cursor = m.limit - v_4;
            v_6 = m.limit - m.cursor;
            if m.find_among_b(A_8)? == 0 {
                return Ok(false);
            }
            m.cursor = m.limit - v_6;
            m.bra = m.cursor;
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit_backward;
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut among_var: isize;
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
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    let mut v_25: isize;
    let mut B_found_a_match: bool;
    let mut v_26: isize;
    let mut v_27: isize;
    let mut v_28: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_31: isize;
    m.set_var(0, isize::from(false));
    v_1 = m.cursor;
    r_fix_ending(m)?;
    m.cursor = v_1;
    if m.len() < 5 {
        return Ok(false);
    }
    v_2 = m.cursor;
    'lab0_12: {
        m.bra = m.cursor;
        if m.cursor == m.limit || m.char_at(m.cursor)? != 'எ' {
            break 'lab0_12;
        }
        m.cursor += 1;
        if m.find_among(A_1)? == 0 {
            break 'lab0_12;
        }
        if m.cursor == m.limit || m.char_at(m.cursor)? != '\u{bcd}' {
            break 'lab0_12;
        }
        m.cursor += 1;
        m.ket = m.cursor;
        m.slice_from("")?;
        v_3 = m.cursor;
        r_fix_va_start(m)?;
        m.cursor = v_3;
    }
    m.cursor = v_2;
    v_4 = m.cursor;
    'lab0_13: {
        m.bra = m.cursor;
        if m.find_among(A_9)? == 0 {
            break 'lab0_13;
        }
        if m.find_among(A_1)? == 0 {
            break 'lab0_13;
        }
        if m.cursor == m.limit || m.char_at(m.cursor)? != '\u{bcd}' {
            break 'lab0_13;
        }
        m.cursor += 1;
        m.ket = m.cursor;
        m.slice_from("")?;
        v_5 = m.cursor;
        r_fix_va_start(m)?;
        m.cursor = v_5;
    }
    m.cursor = v_4;
    'lab0_14: {
        if m.len() < 5 {
            break 'lab0_14;
        }
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        v_6 = m.limit - m.cursor;
        'lab1_15: {
            m.ket = m.cursor;
            if m.find_among_b(A_11)? == 0 {
                break 'lab1_15;
            }
            m.bra = m.cursor;
            m.slice_from("\u{bcd}")?;
        }
        m.cursor = m.limit - v_6;
        m.cursor = m.limit_backward;
        r_fix_endings(m)?;
    }
    v_7 = m.cursor;
    'lab0_16: {
        if m.len() < 5 {
            break 'lab0_16;
        }
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        m.ket = m.cursor;
        if !m.eq_s_b("\u{bc1}ம\u{bcd}")? {
            break 'lab0_16;
        }
        m.bra = m.cursor;
        m.slice_from("\u{bcd}")?;
        m.cursor = m.limit_backward;
        v_8 = m.cursor;
        r_fix_ending(m)?;
        m.cursor = v_8;
    }
    m.cursor = v_7;
    v_9 = m.cursor;
    'lab0_17: {
        if m.len() < 5 {
            break 'lab0_17;
        }
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_13)?;
        if among_var == 0 {
            break 'lab0_17;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            m.slice_from("\u{bcd}")?;
        } else {
            if among_var == 2 {
                v_10 = m.limit - m.cursor;
                'lab1_18: {
                    if m.find_among_b(A_3)? == 0 {
                        break 'lab1_18;
                    }
                    break 'lab0_17;
                }
                m.cursor = m.limit - v_10;
                m.slice_from("\u{bcd}")?;
            } else {
                m.slice_from("")?;
            }
        }
        m.cursor = m.limit_backward;
        r_fix_endings(m)?;
    }
    m.cursor = v_9;
    v_11 = m.cursor;
    'lab0_19: {
        m.set_var(0, isize::from(false));
        if m.len() < 5 {
            break 'lab0_19;
        }
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        'repeat20: {
            v_12 = m.limit - m.cursor;
            'lab1_21: {
                v_13 = m.limit - m.cursor;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_14)?;
                if among_var == 0 {
                    break 'lab1_21;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    m.slice_from("")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("\u{bcd}")?;
                    } else {
                        if among_var == 3 {
                            'lab2_22: {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ம'
                                {
                                    break 'lab2_22;
                                }
                                m.cursor -= 1;
                                break 'lab1_21;
                            }
                            m.slice_from("\u{bcd}")?;
                        } else {
                            if among_var == 4 {
                                if m.len() < 7 {
                                    break 'lab1_21;
                                }
                                m.slice_from("\u{bcd}")?;
                            } else {
                                if among_var == 5 {
                                    v_14 = m.limit - m.cursor;
                                    'lab2_23: {
                                        if m.find_among_b(A_3)? == 0 {
                                            break 'lab2_23;
                                        }
                                        break 'lab1_21;
                                    }
                                    m.cursor = m.limit - v_14;
                                    m.slice_from("\u{bcd}")?;
                                } else {
                                    if among_var == 6 {
                                        v_15 = m.limit - m.cursor;
                                        'lab2_24: {
                                            if m.find_among_b(A_3)? == 0 {
                                                break 'lab2_24;
                                            }
                                            break 'lab1_21;
                                        }
                                        m.cursor = m.limit - v_15;
                                        m.slice_from("")?;
                                    } else {
                                        m.slice_from("\u{bbf}")?;
                                    }
                                }
                            }
                        }
                    }
                }
                m.cursor = m.limit - v_13;
                break 'repeat20;
            }
            m.cursor = m.limit - v_12;
            v_16 = m.limit - m.cursor;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\u{bc8}' {
                break 'lab0_19;
            }
            m.cursor -= 1;
            'repeat25: {
                v_17 = m.limit - m.cursor;
                'lab1_26: {
                    v_18 = m.limit - m.cursor;
                    'lab2_27: {
                        if m.find_among_b(A_6)? == 0 {
                            break 'lab2_27;
                        }
                        break 'lab1_26;
                    }
                    m.cursor = m.limit - v_18;
                    break 'repeat25;
                }
                m.cursor = m.limit - v_17;
                v_19 = m.limit - m.cursor;
                if m.find_among_b(A_6)? == 0 {
                    break 'lab0_19;
                }
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\u{bcd}' {
                    break 'lab0_19;
                }
                m.cursor -= 1;
                m.cursor = m.limit - v_19;
            }
            m.bra = m.cursor;
            m.slice_from("\u{bcd}")?;
            m.cursor = m.limit - v_16;
        }
        m.set_var(0, isize::from(true));
        v_20 = m.limit - m.cursor;
        'lab1_28: {
            m.ket = m.cursor;
            if !m.eq_s_b("\u{bbf}ன\u{bcd}")? {
                break 'lab1_28;
            }
            m.bra = m.cursor;
            m.slice_from("\u{bcd}")?;
        }
        m.cursor = m.limit - v_20;
        m.cursor = m.limit_backward;
        r_fix_endings(m)?;
    }
    m.cursor = v_11;
    v_21 = m.cursor;
    'lab0_29: {
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_10)?;
        if among_var == 0 {
            break 'lab0_29;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            'repeat30: {
                v_22 = m.limit - m.cursor;
                'lab1_31: {
                    if m.find_among_b(A_6)? == 0 {
                        break 'lab1_31;
                    }
                    m.slice_from("\u{bc1}ங\u{bcd}")?;
                    break 'repeat30;
                }
                m.cursor = m.limit - v_22;
                m.slice_from("\u{bcd}")?;
            }
        } else {
            if among_var == 2 {
                m.slice_from("ல\u{bcd}")?;
            } else {
                if among_var == 3 {
                    m.slice_from("ள\u{bcd}")?;
                } else {
                    m.slice_from("")?;
                }
            }
        }
        m.cursor = m.limit_backward;
    }
    m.cursor = v_21;
    v_23 = m.cursor;
    'lab0_32: {
        if m.len() < 5 {
            break 'lab0_32;
        }
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        m.ket = m.cursor;
        if m.find_among_b(A_12)? == 0 {
            break 'lab0_32;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.cursor = m.limit_backward;
    }
    m.cursor = v_23;
    v_24 = m.cursor;
    'lab0_33: {
        'repeat34: loop {
            v_25 = m.cursor;
            'lab1_35: {
                B_found_a_match = false;
                if m.len() < 5 {
                    break 'lab1_35;
                }
                m.limit_backward = m.cursor;
                m.cursor = m.limit;
                v_26 = m.limit - m.cursor;
                'lab2_36: {
                    v_27 = m.limit - m.cursor;
                    m.ket = m.cursor;
                    among_var = m.find_among_b(A_16)?;
                    if among_var == 0 {
                        break 'lab2_36;
                    }
                    m.bra = m.cursor;
                    if among_var == 1 {
                        m.slice_from("")?;
                    } else {
                        if among_var == 2 {
                            v_28 = m.limit - m.cursor;
                            'lab3_37: {
                                if m.find_among_b(A_15)? == 0 {
                                    break 'lab3_37;
                                }
                                break 'lab2_36;
                            }
                            m.cursor = m.limit - v_28;
                            m.slice_from("")?;
                        } else {
                            if among_var == 3 {
                                v_29 = m.limit - m.cursor;
                                'lab3_38: {
                                    if m.find_among_b(A_3)? == 0 {
                                        break 'lab3_38;
                                    }
                                    break 'lab2_36;
                                }
                                m.cursor = m.limit - v_29;
                                m.slice_from("")?;
                            } else {
                                if among_var == 4 {
                                    'lab3_39: {
                                        if m.cursor <= m.limit_backward
                                            || m.char_at(m.cursor - 1)? != 'ச'
                                        {
                                            break 'lab3_39;
                                        }
                                        m.cursor -= 1;
                                        break 'lab2_36;
                                    }
                                    m.slice_from("\u{bcd}")?;
                                } else {
                                    if among_var == 5 {
                                        m.slice_from("\u{bcd}")?;
                                    } else {
                                        v_30 = m.limit - m.cursor;
                                        if m.cursor <= m.limit_backward
                                            || m.char_at(m.cursor - 1)? != '\u{bcd}'
                                        {
                                            break 'lab2_36;
                                        }
                                        m.cursor -= 1;
                                        m.cursor = m.limit - v_30;
                                        m.slice_from("")?;
                                    }
                                }
                            }
                        }
                    }
                    B_found_a_match = true;
                    m.cursor = m.limit - v_27;
                }
                m.cursor = m.limit - v_26;
                v_31 = m.limit - m.cursor;
                'lab2_40: {
                    m.ket = m.cursor;
                    if m.find_among_b(A_17)? == 0 {
                        break 'lab2_40;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    B_found_a_match = true;
                }
                m.cursor = m.limit - v_31;
                m.cursor = m.limit_backward;
                r_fix_endings(m)?;
                if !B_found_a_match {
                    break 'lab1_35;
                }
                continue 'repeat34;
            }
            m.cursor = v_25;
            break 'repeat34;
        }
    }
    m.cursor = v_24;
    return Ok(true);
}
