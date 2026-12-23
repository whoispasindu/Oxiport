//! Translated from `finnish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_AEI: Grouping = Grouping::new(0x222000000000000000000000000, &['ä']);

const G_C: Grouping = Grouping::new(0x5df7ddc000000000000000000000000, &[]);

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &['ä', 'ö']);

const G_PARTICLE_END: Grouping = Grouping::new(0x230c222000000000000000000000000, &['ä', 'ö']);

const A_0: &[Among] = &[
    Among::new("pa", 2, -1, 1),
    Among::new("sti", 3, -1, 2),
    Among::new("kaan", 4, -1, 1),
    Among::new("han", 3, -1, 1),
    Among::new("kin", 3, -1, 1),
    Among::new("hän", 3, -1, 1),
    Among::new("kään", 4, -1, 1),
    Among::new("ko", 2, -1, 1),
    Among::new("pä", 2, -1, 1),
    Among::new("kö", 2, -1, 1),
];

const A_1: &[Among] = &[
    Among::new("lla", 3, -1, -1),
    Among::new("na", 2, -1, -1),
    Among::new("ssa", 3, -1, -1),
    Among::new("ta", 2, -1, -1),
    Among::new("lta", 3, 3, -1),
    Among::new("sta", 3, 3, -1),
];

const A_2: &[Among] = &[
    Among::new("llä", 3, -1, -1),
    Among::new("nä", 2, -1, -1),
    Among::new("ssä", 3, -1, -1),
    Among::new("tä", 2, -1, -1),
    Among::new("ltä", 3, 3, -1),
    Among::new("stä", 3, 3, -1),
];

const A_3: &[Among] = &[Among::new("lle", 3, -1, -1), Among::new("ine", 3, -1, -1)];

const A_4: &[Among] = &[
    Among::new("nsa", 3, -1, 3),
    Among::new("mme", 3, -1, 3),
    Among::new("nne", 3, -1, 3),
    Among::new("ni", 2, -1, 2),
    Among::new("si", 2, -1, 1),
    Among::new("an", 2, -1, 4),
    Among::new("en", 2, -1, 6),
    Among::new("än", 2, -1, 5),
    Among::new("nsä", 3, -1, 3),
];

const A_5: &[Among] = &[
    Among::new("aa", 2, -1, -1),
    Among::new("ee", 2, -1, -1),
    Among::new("ii", 2, -1, -1),
    Among::new("oo", 2, -1, -1),
    Among::new("uu", 2, -1, -1),
    Among::new("ää", 2, -1, -1),
    Among::new("öö", 2, -1, -1),
];

const A_6: &[Among] = &[
    Among::new("'", 1, -1, -1),
    Among::new("ai", 2, -1, -1),
    Among::new("ei", 2, -1, -1),
    Among::new("ii", 2, -1, -1),
    Among::new("oi", 2, -1, -1),
    Among::new("ui", 2, -1, -1),
    Among::new("äi", 2, -1, -1),
    Among::new("öi", 2, -1, -1),
];

const A_7: &[Among] = &[
    Among::new("a", 1, -1, 2),
    Among::new("lla", 3, 0, -1),
    Among::new("na", 2, 0, -1),
    Among::new("ssa", 3, 0, -1),
    Among::new("ta", 2, 0, -1),
    Among::new("lta", 3, 4, -1),
    Among::new("sta", 3, 4, -1),
    Among::new("tta", 3, 4, 3),
    Among::new("lle", 3, -1, -1),
    Among::new("ine", 3, -1, -1),
    Among::new("ksi", 3, -1, -1),
    Among::new("n", 1, -1, 1),
    Among::with("han", 3, 11, -1, r_A),
    Among::with("den", 3, 11, -1, r_VI),
    Among::with("seen", 4, 11, -1, r_LV),
    Among::with("hen", 3, 11, -1, r_E),
    Among::with("tten", 4, 11, -1, r_VI),
    Among::with("hin", 3, 11, -1, r_I),
    Among::with("siin", 4, 11, -1, r_VI),
    Among::with("hon", 3, 11, -1, r_O),
    Among::with("hun", 3, 11, -1, r_U),
    Among::with("hän", 3, 11, -1, r_A_),
    Among::with("hön", 3, 11, -1, r_O_),
    Among::new("ä", 1, -1, 2),
    Among::new("llä", 3, 23, -1),
    Among::new("nä", 2, 23, -1),
    Among::new("ssä", 3, 23, -1),
    Among::new("tä", 2, 23, -1),
    Among::new("ltä", 3, 27, -1),
    Among::new("stä", 3, 27, -1),
    Among::new("ttä", 3, 27, 3),
];

const A_8: &[Among] = &[
    Among::new("eja", 3, -1, -1),
    Among::new("mma", 3, -1, 1),
    Among::new("imma", 4, 1, -1),
    Among::new("mpa", 3, -1, 1),
    Among::new("impa", 4, 3, -1),
    Among::new("mmi", 3, -1, 1),
    Among::new("immi", 4, 5, -1),
    Among::new("mpi", 3, -1, 1),
    Among::new("impi", 4, 7, -1),
    Among::new("ejä", 3, -1, -1),
    Among::new("mmä", 3, -1, 1),
    Among::new("immä", 4, 10, -1),
    Among::new("mpä", 3, -1, 1),
    Among::new("impä", 4, 12, -1),
];

const A_9: &[Among] = &[Among::new("i", 1, -1, -1), Among::new("j", 1, -1, -1)];

const A_10: &[Among] = &[Among::new("mma", 3, -1, 1), Among::new("imma", 4, 0, -1)];

fn r_LV(m: &mut Machine) -> Step<bool> {
    return Ok(m.find_among_b(A_5)? != 0);
}

fn r_VI(m: &mut Machine) -> Step<bool> {
    return Ok(m.find_among_b(A_6)? != 0);
}

fn r_A(m: &mut Machine) -> Step<bool> {
    'repeat1: {
        'lab0_2: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'a' {
                break 'lab0_2;
            }
            m.cursor -= 1;
            break 'repeat1;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

fn r_E(m: &mut Machine) -> Step<bool> {
    'repeat3: {
        'lab0_4: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                break 'lab0_4;
            }
            m.cursor -= 1;
            break 'repeat3;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

fn r_I(m: &mut Machine) -> Step<bool> {
    'repeat5: {
        'lab0_6: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                break 'lab0_6;
            }
            m.cursor -= 1;
            break 'repeat5;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

fn r_O(m: &mut Machine) -> Step<bool> {
    'repeat7: {
        'lab0_8: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'o' {
                break 'lab0_8;
            }
            m.cursor -= 1;
            break 'repeat7;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

fn r_U(m: &mut Machine) -> Step<bool> {
    'repeat9: {
        'lab0_10: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                break 'lab0_10;
            }
            m.cursor -= 1;
            break 'repeat9;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

fn r_A_(m: &mut Machine) -> Step<bool> {
    'repeat11: {
        'lab0_12: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ä' {
                break 'lab0_12;
            }
            m.cursor -= 1;
            break 'repeat11;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

fn r_O_(m: &mut Machine) -> Step<bool> {
    'repeat13: {
        'lab0_14: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ö' {
                break 'lab0_14;
            }
            m.cursor -= 1;
            break 'repeat13;
        }
        'lab0_15: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ø' {
                break 'lab0_15;
            }
            m.cursor -= 1;
            break 'repeat13;
        }
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            return Ok(false);
        }
        m.cursor -= 1;
    }
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut B_ending_removed: bool;
    let mut v_2: isize;
    let mut v_4: isize;
    let mut among_var: isize;
    let mut v_5: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_25: isize;
    let mut v_26: isize;
    let mut v_28: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_31: isize;
    let mut v_32: isize;
    let mut v_33: isize;
    let mut v_34: isize;
    let mut S_x: String;
    v_1 = m.cursor;
    'lab0_16: {
        I_p1 = m.limit;
        I_p2 = m.limit;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_16;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_16;
        }
        m.cursor += 1;
        I_p1 = m.cursor;
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_16;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_16;
        }
        m.cursor += 1;
        I_p2 = m.cursor;
    }
    m.cursor = v_1;
    B_ending_removed = false;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_2 = m.limit - m.cursor;
    'lab0_17: {
        if m.cursor < I_p1 {
            break 'lab0_17;
        }
        v_4 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            m.limit_backward = v_4;
            break 'lab0_17;
        }
        m.bra = m.cursor;
        m.limit_backward = v_4;
        if among_var == 1 {
            if !m.in_grouping_b(&G_PARTICLE_END)? {
                break 'lab0_17;
            }
        } else {
            if I_p2 > m.cursor {
                break 'lab0_17;
            }
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_2;
    v_5 = m.limit - m.cursor;
    'lab0_18: {
        if m.cursor < I_p1 {
            break 'lab0_18;
        }
        v_7 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_4)?;
        if among_var == 0 {
            m.limit_backward = v_7;
            break 'lab0_18;
        }
        m.bra = m.cursor;
        m.limit_backward = v_7;
        if among_var == 1 {
            'lab1_19: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'k' {
                    break 'lab1_19;
                }
                m.cursor -= 1;
                break 'lab0_18;
            }
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                m.slice_from("")?;
                m.ket = m.cursor;
                if !m.eq_s_b("kse")? {
                    break 'lab0_18;
                }
                m.bra = m.cursor;
                m.slice_from("ksi")?;
            } else {
                if among_var == 3 {
                    m.slice_from("")?;
                } else {
                    if among_var == 4 {
                        if m.find_among_b(A_1)? == 0 {
                            break 'lab0_18;
                        }
                        m.slice_from("")?;
                    } else {
                        if among_var == 5 {
                            if m.find_among_b(A_2)? == 0 {
                                break 'lab0_18;
                            }
                            m.slice_from("")?;
                        } else {
                            if m.find_among_b(A_3)? == 0 {
                                break 'lab0_18;
                            }
                            m.slice_from("")?;
                        }
                    }
                }
            }
        }
    }
    m.cursor = m.limit - v_5;
    v_8 = m.limit - m.cursor;
    'lab0_20: {
        if m.cursor < I_p1 {
            break 'lab0_20;
        }
        v_10 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_7)?;
        if among_var == 0 {
            m.limit_backward = v_10;
            break 'lab0_20;
        }
        m.bra = m.cursor;
        m.limit_backward = v_10;
        if among_var == 1 {
            v_11 = m.limit - m.cursor;
            'lab1_21: {
                v_12 = m.limit - m.cursor;
                'repeat22: {
                    v_13 = m.limit - m.cursor;
                    'lab2_23: {
                        if !r_LV(m)? {
                            break 'lab2_23;
                        }
                        break 'repeat22;
                    }
                    m.cursor = m.limit - v_13;
                    if !m.eq_s_b("ie")? {
                        m.cursor = m.limit - v_11;
                        break 'lab1_21;
                    }
                }
                m.cursor = m.limit - v_12;
                if m.cursor <= m.limit_backward {
                    m.cursor = m.limit - v_11;
                    break 'lab1_21;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
            }
        } else {
            if among_var == 2 {
                if !m.in_grouping_b(&G_V)? {
                    break 'lab0_20;
                }
                if !m.in_grouping_b(&G_C)? {
                    break 'lab0_20;
                }
            } else {
                if among_var == 3 {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                        break 'lab0_20;
                    }
                    m.cursor -= 1;
                }
            }
        }
        m.slice_from("")?;
        B_ending_removed = true;
    }
    m.cursor = m.limit - v_8;
    v_14 = m.limit - m.cursor;
    'lab0_24: {
        if m.cursor < I_p2 {
            break 'lab0_24;
        }
        v_16 = m.limit_backward;
        m.limit_backward = I_p2;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_8)?;
        if among_var == 0 {
            m.limit_backward = v_16;
            break 'lab0_24;
        }
        m.bra = m.cursor;
        m.limit_backward = v_16;
        if among_var == 1 {
            'lab1_25: {
                if !m.eq_s_b("po")? {
                    break 'lab1_25;
                }
                break 'lab0_24;
            }
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_14;
    'repeat26: {
        'lab0_27: {
            if !B_ending_removed {
                break 'lab0_27;
            }
            v_17 = m.limit - m.cursor;
            'lab1_28: {
                if m.cursor < I_p1 {
                    break 'lab1_28;
                }
                v_19 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                if m.find_among_b(A_9)? == 0 {
                    m.limit_backward = v_19;
                    break 'lab1_28;
                }
                m.bra = m.cursor;
                m.limit_backward = v_19;
                m.slice_from("")?;
            }
            m.cursor = m.limit - v_17;
            break 'repeat26;
        }
        v_20 = m.limit - m.cursor;
        'lab0_29: {
            if m.cursor < I_p1 {
                break 'lab0_29;
            }
            v_22 = m.limit_backward;
            m.limit_backward = I_p1;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 't' {
                m.limit_backward = v_22;
                break 'lab0_29;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            v_23 = m.limit - m.cursor;
            if !m.in_grouping_b(&G_V)? {
                m.limit_backward = v_22;
                break 'lab0_29;
            }
            m.cursor = m.limit - v_23;
            m.slice_from("")?;
            m.limit_backward = v_22;
            if m.cursor < I_p2 {
                break 'lab0_29;
            }
            v_25 = m.limit_backward;
            m.limit_backward = I_p2;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_10)?;
            if among_var == 0 {
                m.limit_backward = v_25;
                break 'lab0_29;
            }
            m.bra = m.cursor;
            m.limit_backward = v_25;
            if among_var == 1 {
                'lab1_30: {
                    if !m.eq_s_b("po")? {
                        break 'lab1_30;
                    }
                    break 'lab0_29;
                }
            }
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_20;
    }
    v_26 = m.limit - m.cursor;
    'lab0_31: {
        if m.cursor < I_p1 {
            break 'lab0_31;
        }
        v_28 = m.limit_backward;
        m.limit_backward = I_p1;
        v_29 = m.limit - m.cursor;
        'lab1_32: {
            v_30 = m.limit - m.cursor;
            if !r_LV(m)? {
                break 'lab1_32;
            }
            m.cursor = m.limit - v_30;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward {
                break 'lab1_32;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_29;
        v_31 = m.limit - m.cursor;
        'lab1_33: {
            m.ket = m.cursor;
            if !m.in_grouping_b(&G_AEI)? {
                break 'lab1_33;
            }
            m.bra = m.cursor;
            if !m.in_grouping_b(&G_C)? {
                break 'lab1_33;
            }
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_31;
        v_32 = m.limit - m.cursor;
        'lab1_34: {
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'j' {
                break 'lab1_34;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            'repeat35: {
                'lab2_36: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'o' {
                        break 'lab2_36;
                    }
                    m.cursor -= 1;
                    break 'repeat35;
                }
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                    break 'lab1_34;
                }
                m.cursor -= 1;
            }
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_32;
        v_33 = m.limit - m.cursor;
        'lab1_37: {
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'o' {
                break 'lab1_37;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'j' {
                break 'lab1_37;
            }
            m.cursor -= 1;
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_33;
        m.limit_backward = v_28;
        v_34 = m.limit - m.cursor;
        'lab1_38: {
            if !m.go_in_grouping_b(&G_V)? {
                break 'lab1_38;
            }
            m.ket = m.cursor;
            if !m.in_grouping_b(&G_C)? {
                break 'lab1_38;
            }
            m.bra = m.cursor;
            S_x = m.slice_to()?;
            if !m.eq_s_b(&S_x)? {
                break 'lab1_38;
            }
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_34;
        m.ket = m.cursor;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
            break 'lab0_31;
        }
        m.cursor -= 1;
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_26;
    m.cursor = m.limit_backward;
    return Ok(true);
}
