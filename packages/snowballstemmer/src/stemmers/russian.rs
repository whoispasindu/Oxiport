//! Translated from `russian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x0, &['а', 'е', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я']);

const A_0: &[Among] = &[
    Among::new("в", 1, -1, 1),
    Among::new("ив", 2, 0, 2),
    Among::new("ыв", 2, 0, 2),
    Among::new("вши", 3, -1, 1),
    Among::new("ивши", 4, 3, 2),
    Among::new("ывши", 4, 3, 2),
    Among::new("вшись", 5, -1, 1),
    Among::new("ившись", 6, 6, 2),
    Among::new("ывшись", 6, 6, 2),
];

const A_1: &[Among] = &[
    Among::new("ее", 2, -1, 1),
    Among::new("ие", 2, -1, 1),
    Among::new("ое", 2, -1, 1),
    Among::new("ые", 2, -1, 1),
    Among::new("ими", 3, -1, 1),
    Among::new("ыми", 3, -1, 1),
    Among::new("ей", 2, -1, 1),
    Among::new("ий", 2, -1, 1),
    Among::new("ой", 2, -1, 1),
    Among::new("ый", 2, -1, 1),
    Among::new("ем", 2, -1, 1),
    Among::new("им", 2, -1, 1),
    Among::new("ом", 2, -1, 1),
    Among::new("ым", 2, -1, 1),
    Among::new("его", 3, -1, 1),
    Among::new("ого", 3, -1, 1),
    Among::new("ему", 3, -1, 1),
    Among::new("ому", 3, -1, 1),
    Among::new("их", 2, -1, 1),
    Among::new("ых", 2, -1, 1),
    Among::new("ею", 2, -1, 1),
    Among::new("ою", 2, -1, 1),
    Among::new("ую", 2, -1, 1),
    Among::new("юю", 2, -1, 1),
    Among::new("ая", 2, -1, 1),
    Among::new("яя", 2, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("ем", 2, -1, 1),
    Among::new("нн", 2, -1, 1),
    Among::new("вш", 2, -1, 1),
    Among::new("ивш", 3, 2, 2),
    Among::new("ывш", 3, 2, 2),
    Among::new("щ", 1, -1, 1),
    Among::new("ющ", 2, 5, 1),
    Among::new("ующ", 3, 6, 2),
];

const A_3: &[Among] = &[Among::new("сь", 2, -1, 1), Among::new("ся", 2, -1, 1)];

const A_4: &[Among] = &[
    Among::new("ла", 2, -1, 1),
    Among::new("ила", 3, 0, 2),
    Among::new("ыла", 3, 0, 2),
    Among::new("на", 2, -1, 1),
    Among::new("ена", 3, 3, 2),
    Among::new("ете", 3, -1, 1),
    Among::new("ите", 3, -1, 2),
    Among::new("йте", 3, -1, 1),
    Among::new("ейте", 4, 7, 2),
    Among::new("уйте", 4, 7, 2),
    Among::new("ли", 2, -1, 1),
    Among::new("или", 3, 10, 2),
    Among::new("ыли", 3, 10, 2),
    Among::new("й", 1, -1, 1),
    Among::new("ей", 2, 13, 2),
    Among::new("уй", 2, 13, 2),
    Among::new("л", 1, -1, 1),
    Among::new("ил", 2, 16, 2),
    Among::new("ыл", 2, 16, 2),
    Among::new("ем", 2, -1, 1),
    Among::new("им", 2, -1, 2),
    Among::new("ым", 2, -1, 2),
    Among::new("н", 1, -1, 1),
    Among::new("ен", 2, 22, 2),
    Among::new("ло", 2, -1, 1),
    Among::new("ило", 3, 24, 2),
    Among::new("ыло", 3, 24, 2),
    Among::new("но", 2, -1, 1),
    Among::new("ено", 3, 27, 2),
    Among::new("нно", 3, 27, 1),
    Among::new("ет", 2, -1, 1),
    Among::new("ует", 3, 30, 2),
    Among::new("ит", 2, -1, 2),
    Among::new("ыт", 2, -1, 2),
    Among::new("ют", 2, -1, 1),
    Among::new("уют", 3, 34, 2),
    Among::new("ят", 2, -1, 2),
    Among::new("ны", 2, -1, 1),
    Among::new("ены", 3, 37, 2),
    Among::new("ть", 2, -1, 1),
    Among::new("ить", 3, 39, 2),
    Among::new("ыть", 3, 39, 2),
    Among::new("ешь", 3, -1, 1),
    Among::new("ишь", 3, -1, 2),
    Among::new("ю", 1, -1, 2),
    Among::new("ую", 2, 44, 2),
];

const A_5: &[Among] = &[
    Among::new("а", 1, -1, 1),
    Among::new("ев", 2, -1, 1),
    Among::new("ов", 2, -1, 1),
    Among::new("е", 1, -1, 1),
    Among::new("ие", 2, 3, 1),
    Among::new("ье", 2, 3, 1),
    Among::new("и", 1, -1, 1),
    Among::new("еи", 2, 6, 1),
    Among::new("ии", 2, 6, 1),
    Among::new("ами", 3, 6, 1),
    Among::new("ями", 3, 6, 1),
    Among::new("иями", 4, 10, 1),
    Among::new("й", 1, -1, 1),
    Among::new("ей", 2, 12, 1),
    Among::new("ией", 3, 13, 1),
    Among::new("ий", 2, 12, 1),
    Among::new("ой", 2, 12, 1),
    Among::new("ам", 2, -1, 1),
    Among::new("ем", 2, -1, 1),
    Among::new("ием", 3, 18, 1),
    Among::new("ом", 2, -1, 1),
    Among::new("ям", 2, -1, 1),
    Among::new("иям", 3, 21, 1),
    Among::new("о", 1, -1, 1),
    Among::new("у", 1, -1, 1),
    Among::new("ах", 2, -1, 1),
    Among::new("ях", 2, -1, 1),
    Among::new("иях", 3, 26, 1),
    Among::new("ы", 1, -1, 1),
    Among::new("ь", 1, -1, 1),
    Among::new("ю", 1, -1, 1),
    Among::new("ию", 2, 30, 1),
    Among::new("ью", 2, 30, 1),
    Among::new("я", 1, -1, 1),
    Among::new("ия", 2, 33, 1),
    Among::new("ья", 2, 33, 1),
];

const A_6: &[Among] = &[Among::new("ост", 3, -1, 1), Among::new("ость", 4, -1, 1)];

const A_7: &[Among] = &[
    Among::new("ейше", 4, -1, 1),
    Among::new("н", 1, -1, 2),
    Among::new("ейш", 3, -1, 1),
    Among::new("ь", 1, -1, 3),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut I_pV: isize;
    let mut I_p2: isize;
    let mut v_4: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut among_var: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    v_1 = m.cursor;
    'lab0_1: {
        'repeat2: loop {
            v_2 = m.cursor;
            'lab1_3: {
                'repeat4: loop {
                    v_3 = m.cursor;
                    'lab2_5: {
                        m.bra = m.cursor;
                        if m.cursor == m.limit || m.char_at(m.cursor)? != 'ё' {
                            break 'lab2_5;
                        }
                        m.cursor += 1;
                        m.ket = m.cursor;
                        m.cursor = v_3;
                        break 'repeat4;
                    }
                    m.cursor = v_3;
                    if m.cursor >= m.limit {
                        break 'lab1_3;
                    }
                    m.cursor += 1;
                }
                m.slice_from("е")?;
                continue 'repeat2;
            }
            m.cursor = v_2;
            break 'repeat2;
        }
    }
    m.cursor = v_1;
    'lab0_6: {
        I_pV = m.limit;
        I_p2 = m.limit;
        v_4 = m.cursor;
        'lab1_7: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_7;
            }
            m.cursor += 1;
            I_pV = m.cursor;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_7;
            }
            m.cursor += 1;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_7;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_7;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_4;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    if m.cursor < I_pV {
        return Ok(false);
    }
    v_6 = m.limit_backward;
    m.limit_backward = I_pV;
    v_7 = m.limit - m.cursor;
    'lab0_8: {
        'repeat9: {
            v_8 = m.limit - m.cursor;
            'lab1_10: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_0)?;
                if among_var == 0 {
                    break 'lab1_10;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    'repeat11: {
                        'lab2_12: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'а' {
                                break 'lab2_12;
                            }
                            m.cursor -= 1;
                            break 'repeat11;
                        }
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'я' {
                            break 'lab1_10;
                        }
                        m.cursor -= 1;
                    }
                    m.slice_from("")?;
                } else {
                    m.slice_from("")?;
                }
                break 'repeat9;
            }
            m.cursor = m.limit - v_8;
            v_9 = m.limit - m.cursor;
            'lab1_13: {
                m.ket = m.cursor;
                if m.find_among_b(A_3)? == 0 {
                    m.cursor = m.limit - v_9;
                    break 'lab1_13;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
            }
            'repeat14: {
                v_10 = m.limit - m.cursor;
                'lab1_15: {
                    m.ket = m.cursor;
                    if m.find_among_b(A_1)? == 0 {
                        break 'lab1_15;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    v_11 = m.limit - m.cursor;
                    'lab2_16: {
                        m.ket = m.cursor;
                        among_var = m.find_among_b(A_2)?;
                        if among_var == 0 {
                            m.cursor = m.limit - v_11;
                            break 'lab2_16;
                        }
                        m.bra = m.cursor;
                        if among_var == 1 {
                            'repeat17: {
                                'lab3_18: {
                                    if m.cursor <= m.limit_backward
                                        || m.char_at(m.cursor - 1)? != 'а'
                                    {
                                        break 'lab3_18;
                                    }
                                    m.cursor -= 1;
                                    break 'repeat17;
                                }
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'я'
                                {
                                    m.cursor = m.limit - v_11;
                                    break 'lab2_16;
                                }
                                m.cursor -= 1;
                            }
                            m.slice_from("")?;
                        } else {
                            m.slice_from("")?;
                        }
                    }
                    break 'repeat14;
                }
                m.cursor = m.limit - v_10;
                'lab1_19: {
                    m.ket = m.cursor;
                    among_var = m.find_among_b(A_4)?;
                    if among_var == 0 {
                        break 'lab1_19;
                    }
                    m.bra = m.cursor;
                    if among_var == 1 {
                        'repeat20: {
                            'lab2_21: {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'а'
                                {
                                    break 'lab2_21;
                                }
                                m.cursor -= 1;
                                break 'repeat20;
                            }
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'я' {
                                break 'lab1_19;
                            }
                            m.cursor -= 1;
                        }
                        m.slice_from("")?;
                    } else {
                        m.slice_from("")?;
                    }
                    break 'repeat14;
                }
                m.cursor = m.limit - v_10;
                m.ket = m.cursor;
                if m.find_among_b(A_5)? == 0 {
                    break 'lab0_8;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_7;
    v_12 = m.limit - m.cursor;
    'lab0_22: {
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'и' {
            m.cursor = m.limit - v_12;
            break 'lab0_22;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    v_13 = m.limit - m.cursor;
    'lab0_23: {
        m.ket = m.cursor;
        if m.find_among_b(A_6)? == 0 {
            break 'lab0_23;
        }
        m.bra = m.cursor;
        if I_p2 > m.cursor {
            break 'lab0_23;
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_13;
    v_14 = m.limit - m.cursor;
    'lab0_24: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_7)?;
        if among_var == 0 {
            break 'lab0_24;
        }
        m.bra = m.cursor;
        match among_var {
            1 => {
                m.slice_from("")?;
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                    break 'lab0_24;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                    break 'lab0_24;
                }
                m.cursor -= 1;
                m.slice_from("")?;
            }
            2 => {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                    break 'lab0_24;
                }
                m.cursor -= 1;
                m.slice_from("")?;
            }
            _ => {
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_14;
    m.limit_backward = v_6;
    m.cursor = m.limit_backward;
    return Ok(true);
}
