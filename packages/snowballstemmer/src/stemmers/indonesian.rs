//! Translated from `indonesian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_VOWEL: Grouping = Grouping::new(0x208222000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("kah", 3, -1, 1),
    Among::new("lah", 3, -1, 1),
    Among::new("pun", 3, -1, 1),
];

const A_1: &[Among] = &[
    Among::new("nya", 3, -1, 1),
    Among::new("ku", 2, -1, 1),
    Among::new("mu", 2, -1, 1),
];

const A_2: &[Among] = &[Among::new("i", 1, -1, 2), Among::new("an", 2, -1, 1)];

const A_3: &[Among] = &[
    Among::new("di", 2, -1, 1),
    Among::new("ke", 2, -1, 3),
    Among::new("me", 2, -1, 1),
    Among::new("mem", 3, 2, 5),
    Among::new("men", 3, 2, 2),
    Among::new("meng", 4, 4, 1),
    Among::new("pem", 3, -1, 6),
    Among::new("pen", 3, -1, 4),
    Among::new("peng", 4, 7, 3),
    Among::new("ter", 3, -1, 1),
];

const A_4: &[Among] = &[Among::new("be", 2, -1, 2), Among::new("pe", 2, -1, 1)];

fn r_remove_suffix(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    let mut v_1: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_2)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    if among_var == 1 {
        'repeat1: {
            v_1 = m.limit - m.cursor;
            'lab0_2: {
                if m.var(0) == 3 {
                    break 'lab0_2;
                }
                if m.var(0) == 2 {
                    break 'lab0_2;
                }
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'k' {
                    break 'lab0_2;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                break 'repeat1;
            }
            m.cursor = m.limit - v_1;
            if m.var(0) == 1 {
                return Ok(false);
            }
        }
    } else {
        if m.var(0) > 2 {
            return Ok(false);
        }
        'lab0_3: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                break 'lab0_3;
            }
            m.cursor -= 1;
            return Ok(false);
        }
    }
    m.slice_from("")?;
    m.set_var(1, m.var(1) - 1);
    return Ok(true);
}

fn r_remove_second_order_prefix(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    let mut v_1: isize;
    let mut v_2: isize;
    m.bra = m.cursor;
    among_var = m.find_among(A_4)?;
    if among_var == 0 {
        return Ok(false);
    }
    if among_var == 1 {
        'repeat4: {
            v_1 = m.cursor;
            'lab0_5: {
                if m.cursor == m.limit || m.char_at(m.cursor)? != 'r' {
                    break 'lab0_5;
                }
                m.cursor += 1;
                m.ket = m.cursor;
                m.set_var(0, 2);
                break 'repeat4;
            }
            m.cursor = v_1;
            'lab0_6: {
                if m.cursor == m.limit || m.char_at(m.cursor)? != 'l' {
                    break 'lab0_6;
                }
                m.cursor += 1;
                m.ket = m.cursor;
                if !m.eq_s("ajar")? {
                    break 'lab0_6;
                }
                break 'repeat4;
            }
            m.cursor = v_1;
            m.ket = m.cursor;
            m.set_var(0, 2);
        }
    } else {
        'repeat7: {
            v_2 = m.cursor;
            'lab0_8: {
                if m.cursor == m.limit || m.char_at(m.cursor)? != 'r' {
                    break 'lab0_8;
                }
                m.cursor += 1;
                m.ket = m.cursor;
                break 'repeat7;
            }
            m.cursor = v_2;
            'lab0_9: {
                if m.cursor == m.limit || m.char_at(m.cursor)? != 'l' {
                    break 'lab0_9;
                }
                m.cursor += 1;
                m.ket = m.cursor;
                if !m.eq_s("ajar")? {
                    break 'lab0_9;
                }
                break 'repeat7;
            }
            m.cursor = v_2;
            m.ket = m.cursor;
            if !m.out_grouping(&G_VOWEL)? {
                return Ok(false);
            }
            if !m.eq_s("er")? {
                return Ok(false);
            }
        }
        m.set_var(0, 4);
    }
    m.set_var(1, m.var(1) - 1);
    m.slice_from("")?;
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut among_var: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    m.set_var(1, 0);
    v_1 = m.cursor;
    'lab0_10: {
        'repeat11: loop {
            v_2 = m.cursor;
            'lab1_12: {
                if !m.go_out_grouping(&G_VOWEL)? {
                    break 'lab1_12;
                }
                m.cursor += 1;
                m.set_var(1, m.var(1) + 1);
                continue 'repeat11;
            }
            m.cursor = v_2;
            break 'repeat11;
        }
    }
    m.cursor = v_1;
    if m.var(1) < 3 {
        return Ok(false);
    }
    m.set_var(0, 0);
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_3 = m.limit - m.cursor;
    'lab0_13: {
        m.ket = m.cursor;
        if m.find_among_b(A_0)? == 0 {
            break 'lab0_13;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.set_var(1, m.var(1) - 1);
    }
    m.cursor = m.limit - v_3;
    if m.var(1) < 3 {
        return Ok(false);
    }
    v_4 = m.limit - m.cursor;
    'lab0_14: {
        m.ket = m.cursor;
        if m.find_among_b(A_1)? == 0 {
            break 'lab0_14;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.set_var(1, m.var(1) - 1);
    }
    m.cursor = m.limit - v_4;
    m.cursor = m.limit_backward;
    if m.var(1) < 3 {
        return Ok(false);
    }
    'repeat15: {
        v_5 = m.cursor;
        'lab0_16: {
            v_6 = m.cursor;
            m.bra = m.cursor;
            among_var = m.find_among(A_3)?;
            if among_var == 0 {
                break 'lab0_16;
            }
            m.ket = m.cursor;
            if among_var == 1 {
                m.slice_from("")?;
                m.set_var(0, 1);
                m.set_var(1, m.var(1) - 1);
            } else {
                if among_var == 2 {
                    'repeat17: {
                        v_7 = m.cursor;
                        'lab1_18: {
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                                break 'lab1_18;
                            }
                            m.cursor += 1;
                            v_8 = m.cursor;
                            if !m.in_grouping(&G_VOWEL)? {
                                break 'lab1_18;
                            }
                            m.cursor = v_8;
                            m.ket = m.cursor;
                            m.slice_from("s")?;
                            m.set_var(0, 1);
                            m.set_var(1, m.var(1) - 1);
                            break 'repeat17;
                        }
                        m.cursor = v_7;
                        m.slice_from("")?;
                        m.set_var(0, 1);
                        m.set_var(1, m.var(1) - 1);
                    }
                } else {
                    if among_var == 3 {
                        m.slice_from("")?;
                        m.set_var(0, 3);
                        m.set_var(1, m.var(1) - 1);
                    } else {
                        if among_var == 4 {
                            'repeat19: {
                                v_9 = m.cursor;
                                'lab1_20: {
                                    if m.cursor == m.limit || m.char_at(m.cursor)? != 'y' {
                                        break 'lab1_20;
                                    }
                                    m.cursor += 1;
                                    v_10 = m.cursor;
                                    if !m.in_grouping(&G_VOWEL)? {
                                        break 'lab1_20;
                                    }
                                    m.cursor = v_10;
                                    m.ket = m.cursor;
                                    m.slice_from("s")?;
                                    m.set_var(0, 3);
                                    m.set_var(1, m.var(1) - 1);
                                    break 'repeat19;
                                }
                                m.cursor = v_9;
                                m.slice_from("")?;
                                m.set_var(0, 3);
                                m.set_var(1, m.var(1) - 1);
                            }
                        } else {
                            if among_var == 5 {
                                m.set_var(0, 1);
                                m.set_var(1, m.var(1) - 1);
                                'repeat21: {
                                    v_11 = m.cursor;
                                    'lab1_22: {
                                        v_12 = m.cursor;
                                        if !m.in_grouping(&G_VOWEL)? {
                                            break 'lab1_22;
                                        }
                                        m.cursor = v_12;
                                        m.slice_from("p")?;
                                        break 'repeat21;
                                    }
                                    m.cursor = v_11;
                                    m.slice_from("")?;
                                }
                            } else {
                                m.set_var(0, 3);
                                m.set_var(1, m.var(1) - 1);
                                'repeat23: {
                                    v_13 = m.cursor;
                                    'lab1_24: {
                                        v_14 = m.cursor;
                                        if !m.in_grouping(&G_VOWEL)? {
                                            break 'lab1_24;
                                        }
                                        m.cursor = v_14;
                                        m.slice_from("p")?;
                                        break 'repeat23;
                                    }
                                    m.cursor = v_13;
                                    m.slice_from("")?;
                                }
                            }
                        }
                    }
                }
            }
            v_15 = m.cursor;
            'lab1_25: {
                v_16 = m.cursor;
                if m.var(1) < 3 {
                    break 'lab1_25;
                }
                m.limit_backward = m.cursor;
                m.cursor = m.limit;
                if !r_remove_suffix(m)? {
                    break 'lab1_25;
                }
                m.cursor = m.limit_backward;
                m.cursor = v_16;
                if m.var(1) < 3 {
                    break 'lab1_25;
                }
                if !r_remove_second_order_prefix(m)? {
                    break 'lab1_25;
                }
            }
            m.cursor = v_15;
            m.cursor = v_6;
            break 'repeat15;
        }
        m.cursor = v_5;
        v_17 = m.cursor;
        r_remove_second_order_prefix(m)?;
        m.cursor = v_17;
        v_18 = m.cursor;
        'lab0_26: {
            if m.var(1) < 3 {
                break 'lab0_26;
            }
            m.limit_backward = m.cursor;
            m.cursor = m.limit;
            if !r_remove_suffix(m)? {
                break 'lab0_26;
            }
            m.cursor = m.limit_backward;
        }
        m.cursor = v_18;
    }
    return Ok(true);
}
