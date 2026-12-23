//! Translated from `dutch_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_E: Grouping = Grouping::new(0x20000000000000000000000000, &['è', 'é', 'ê', 'ë']);

const G_AIOU: Grouping = Grouping::new(
    0x208202000000000000000000000000,
    &[
        'à', 'á', 'â', 'ä', 'ì', 'í', 'î', 'ï', 'ò', 'ó', 'ô', 'ö', 'ù', 'ú', 'û', 'ü',
    ],
);

const G_AEIOU: Grouping = Grouping::new(
    0x208222000000000000000000000000,
    &[
        'à', 'á', 'â', 'ä', 'è', 'é', 'ê', 'ë', 'ì', 'í', 'î', 'ï', 'ò', 'ó', 'ô', 'ö', 'ù', 'ú',
        'û', 'ü',
    ],
);

const G_V: Grouping = Grouping::new(
    0x2208222000000000000000000000000,
    &[
        'à', 'á', 'â', 'ä', 'è', 'é', 'ê', 'ë', 'ì', 'í', 'î', 'ï', 'ò', 'ó', 'ô', 'ö', 'ù', 'ú',
        'û', 'ü',
    ],
);

const G_V_WX: Grouping = Grouping::new(
    0x3a08222000000000000000000000000,
    &[
        'à', 'á', 'â', 'ä', 'è', 'é', 'ê', 'ë', 'ì', 'í', 'î', 'ï', 'ò', 'ó', 'ô', 'ö', 'ù', 'ú',
        'û', 'ü',
    ],
);

const A_0: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("e", 1, -1, 2),
    Among::new("o", 1, -1, 1),
    Among::new("u", 1, -1, 1),
    Among::new("à", 1, -1, 1),
    Among::new("á", 1, -1, 1),
    Among::new("â", 1, -1, 1),
    Among::new("ä", 1, -1, 1),
    Among::new("è", 1, -1, 2),
    Among::new("é", 1, -1, 2),
    Among::new("ê", 1, -1, 2),
    Among::new("eë", 2, -1, 3),
    Among::new("ië", 2, -1, 4),
    Among::new("ò", 1, -1, 1),
    Among::new("ó", 1, -1, 1),
    Among::new("ô", 1, -1, 1),
    Among::new("ö", 1, -1, 1),
    Among::new("ù", 1, -1, 1),
    Among::new("ú", 1, -1, 1),
    Among::new("û", 1, -1, 1),
    Among::new("ü", 1, -1, 1),
];

const A_1: &[Among] = &[
    Among::new("nde", 3, -1, 8),
    Among::new("en", 2, -1, 7),
    Among::new("s", 1, -1, 2),
    Among::new("'s", 2, 2, 1),
    Among::new("es", 2, 2, 4),
    Among::new("ies", 3, 4, 3),
    Among::new("aus", 3, 2, 6),
    Among::new("és", 2, 2, 5),
];

const A_2: &[Among] = &[
    Among::new("de", 2, -1, 5),
    Among::new("ge", 2, -1, 2),
    Among::new("ische", 5, -1, 4),
    Among::new("je", 2, -1, 1),
    Among::new("lijke", 5, -1, 3),
    Among::new("le", 2, -1, 9),
    Among::new("ene", 3, -1, 10),
    Among::new("re", 2, -1, 8),
    Among::new("se", 2, -1, 7),
    Among::new("te", 2, -1, 6),
    Among::new("ieve", 4, -1, 11),
];

const A_3: &[Among] = &[
    Among::new("heid", 4, -1, 3),
    Among::new("fie", 3, -1, 7),
    Among::new("gie", 3, -1, 8),
    Among::new("atie", 4, -1, 1),
    Among::new("isme", 4, -1, 5),
    Among::new("ing", 3, -1, 5),
    Among::new("arij", 4, -1, 6),
    Among::new("erij", 4, -1, 5),
    Among::new("sel", 3, -1, 3),
    Among::new("rder", 4, -1, 4),
    Among::new("ster", 4, -1, 3),
    Among::new("iteit", 5, -1, 2),
    Among::new("dst", 3, -1, 10),
    Among::new("tst", 3, -1, 9),
];

const A_4: &[Among] = &[
    Among::new("end", 3, -1, 9),
    Among::new("atief", 5, -1, 2),
    Among::new("erig", 4, -1, 9),
    Among::new("achtig", 6, -1, 3),
    Among::new("ioneel", 6, -1, 1),
    Among::new("baar", 4, -1, 3),
    Among::new("laar", 4, -1, 5),
    Among::new("naar", 4, -1, 4),
    Among::new("raar", 4, -1, 6),
    Among::new("eriger", 6, -1, 9),
    Among::new("achtiger", 8, -1, 3),
    Among::new("lijker", 6, -1, 8),
    Among::new("tant", 4, -1, 7),
    Among::new("erigst", 6, -1, 9),
    Among::new("achtigst", 8, -1, 3),
    Among::new("lijkst", 6, -1, 8),
];

const A_5: &[Among] = &[
    Among::new("ig", 2, -1, 1),
    Among::new("iger", 4, -1, 1),
    Among::new("igst", 4, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ft", 2, -1, 2),
    Among::new("kt", 2, -1, 1),
    Among::new("pt", 2, -1, 3),
];

const AS_6: &[&str] = &["k", "f", "p"];

const A_7: &[Among] = &[
    Among::new("bb", 2, -1, 1),
    Among::new("cc", 2, -1, 2),
    Among::new("dd", 2, -1, 3),
    Among::new("ff", 2, -1, 4),
    Among::new("gg", 2, -1, 5),
    Among::new("hh", 2, -1, 6),
    Among::new("jj", 2, -1, 7),
    Among::new("kk", 2, -1, 8),
    Among::new("ll", 2, -1, 9),
    Among::new("mm", 2, -1, 10),
    Among::new("nn", 2, -1, 11),
    Among::new("pp", 2, -1, 12),
    Among::new("qq", 2, -1, 13),
    Among::new("rr", 2, -1, 14),
    Among::new("ss", 2, -1, 15),
    Among::new("tt", 2, -1, 16),
    Among::new("v", 1, -1, 4),
    Among::new("vv", 2, 16, 17),
    Among::new("ww", 2, -1, 18),
    Among::new("xx", 2, -1, 19),
    Among::new("z", 1, -1, 15),
    Among::new("zz", 2, 20, 20),
];

const A_8: &[Among] = &[Among::new("d", 1, -1, 1), Among::new("t", 1, -1, 2)];

const A_9: &[Among] = &[
    Among::new("", 0, -1, -1),
    Among::new("eft", 3, 0, 1),
    Among::new("vaa", 3, 0, 1),
    Among::new("val", 3, 0, 1),
    Among::new("vali", 4, 3, -1),
    Among::new("vare", 4, 0, 1),
];

const A_10: &[Among] = &[Among::new("ë", 1, -1, 1), Among::new("ï", 1, -1, 2)];

const AS_10: &[&str] = &["e", "i"];

const A_11: &[Among] = &[Among::new("ë", 1, -1, 1), Among::new("ï", 1, -1, 2)];

const AS_11: &[&str] = &["e", "i"];

fn r_V(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    v_1 = m.limit - m.cursor;
    'repeat1: {
        'lab0_2: {
            if !m.in_grouping_b(&G_V)? {
                break 'lab0_2;
            }
            break 'repeat1;
        }
        if !m.eq_s_b("ij")? {
            return Ok(false);
        }
    }
    m.cursor = m.limit - v_1;
    return Ok(true);
}

fn r_C(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    v_1 = m.limit - m.cursor;
    'lab0_3: {
        if !m.eq_s_b("ij")? {
            break 'lab0_3;
        }
        return Ok(false);
    }
    if !m.out_grouping_b(&G_V)? {
        return Ok(false);
    }
    m.cursor = m.limit - v_1;
    return Ok(true);
}

fn r_lengthen_V(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut S_ch: String;
    let mut c: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    v_1 = m.limit - m.cursor;
    'lab0_4: {
        if !m.out_grouping_b(&G_V_WX)? {
            break 'lab0_4;
        }
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            break 'lab0_4;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            v_2 = m.limit - m.cursor;
            'repeat5: {
                'lab1_6: {
                    if !m.out_grouping_b(&G_AEIOU)? {
                        break 'lab1_6;
                    }
                    break 'repeat5;
                }
                if m.cursor > m.limit_backward {
                    break 'lab0_4;
                }
            }
            m.cursor = m.limit - v_2;
            S_ch = m.slice_to()?;
            c = m.cursor;
            m.insert(m.cursor, m.cursor, &S_ch)?;
            m.cursor = c;
        } else {
            if among_var == 2 {
                v_3 = m.limit - m.cursor;
                'repeat7: {
                    'lab1_8: {
                        if !m.out_grouping_b(&G_AEIOU)? {
                            break 'lab1_8;
                        }
                        break 'repeat7;
                    }
                    if m.cursor > m.limit_backward {
                        break 'lab0_4;
                    }
                }
                v_4 = m.limit - m.cursor;
                'lab1_9: {
                    'repeat10: {
                        'lab2_11: {
                            if !m.in_grouping_b(&G_AIOU)? {
                                break 'lab2_11;
                            }
                            break 'repeat10;
                        }
                        if !m.in_grouping_b(&G_E)? {
                            break 'lab1_9;
                        }
                        if m.cursor > m.limit_backward {
                            break 'lab1_9;
                        }
                    }
                    break 'lab0_4;
                }
                m.cursor = m.limit - v_4;
                v_5 = m.limit - m.cursor;
                'lab1_12: {
                    if m.cursor <= m.limit_backward {
                        break 'lab1_12;
                    }
                    m.cursor -= 1;
                    if !m.in_grouping_b(&G_AIOU)? {
                        break 'lab1_12;
                    }
                    if !m.out_grouping_b(&G_AEIOU)? {
                        break 'lab1_12;
                    }
                    break 'lab0_4;
                }
                m.cursor = m.limit - v_5;
                m.cursor = m.limit - v_3;
                S_ch = m.slice_to()?;
                c = m.cursor;
                m.insert(m.cursor, m.cursor, &S_ch)?;
                m.cursor = c;
            } else {
                if among_var == 3 {
                    m.slice_from("eëe")?;
                } else {
                    m.slice_from("iee")?;
                }
            }
        }
    }
    m.cursor = m.limit - v_1;
    return Ok(true);
}

fn r_Step_1c(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_8)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    if m.var(1) > m.cursor {
        return Ok(false);
    }
    if !r_C(m)? {
        return Ok(false);
    }
    if among_var == 1 {
        v_1 = m.limit - m.cursor;
        'lab0_13: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                break 'lab0_13;
            }
            m.cursor -= 1;
            if m.var(1) > m.cursor {
                break 'lab0_13;
            }
            return Ok(false);
        }
        m.cursor = m.limit - v_1;
        'repeat14: {
            v_2 = m.limit - m.cursor;
            'lab0_15: {
                if !m.eq_s_b("in")? {
                    break 'lab0_15;
                }
                if m.cursor > m.limit_backward {
                    break 'lab0_15;
                }
                m.slice_from("n")?;
                break 'repeat14;
            }
            m.cursor = m.limit - v_2;
            m.slice_from("")?;
        }
    } else {
        v_3 = m.limit - m.cursor;
        'lab0_16: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'h' {
                break 'lab0_16;
            }
            m.cursor -= 1;
            if m.var(1) > m.cursor {
                break 'lab0_16;
            }
            return Ok(false);
        }
        m.cursor = m.limit - v_3;
        v_4 = m.limit - m.cursor;
        'lab0_17: {
            if !m.eq_s_b("en")? {
                break 'lab0_17;
            }
            if m.cursor > m.limit_backward {
                break 'lab0_17;
            }
            return Ok(false);
        }
        m.cursor = m.limit - v_4;
        m.slice_from("")?;
    }
    return Ok(true);
}

fn r_measure(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    m.set_var(1, m.limit);
    m.set_var(0, m.limit);
    v_1 = m.cursor;
    'lab0_18: {
        'repeat19: loop {
            'lab1_20: {
                if !m.out_grouping(&G_V)? {
                    break 'lab1_20;
                }
                continue 'repeat19;
            }
            break 'repeat19;
        }
        v_2 = 1;
        'repeat21: loop {
            v_3 = m.cursor;
            'lab1_22: {
                'repeat23: {
                    'lab2_24: {
                        if !m.eq_s("ij")? {
                            break 'lab2_24;
                        }
                        break 'repeat23;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_22;
                    }
                }
                v_2 -= 1;
                continue 'repeat21;
            }
            m.cursor = v_3;
            break 'repeat21;
        }
        if v_2 > 0 {
            break 'lab0_18;
        }
        if !m.out_grouping(&G_V)? {
            break 'lab0_18;
        }
        m.set_var(1, m.cursor);
        'repeat25: loop {
            'lab1_26: {
                if !m.out_grouping(&G_V)? {
                    break 'lab1_26;
                }
                continue 'repeat25;
            }
            break 'repeat25;
        }
        v_4 = 1;
        'repeat27: loop {
            v_5 = m.cursor;
            'lab1_28: {
                'repeat29: {
                    'lab2_30: {
                        if !m.eq_s("ij")? {
                            break 'lab2_30;
                        }
                        break 'repeat29;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_28;
                    }
                }
                v_4 -= 1;
                continue 'repeat27;
            }
            m.cursor = v_5;
            break 'repeat27;
        }
        if v_4 > 0 {
            break 'lab0_18;
        }
        if !m.out_grouping(&G_V)? {
            break 'lab0_18;
        }
        m.set_var(0, m.cursor);
    }
    m.cursor = v_1;
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut B_stemmed: bool;
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut B_GE_removed: bool;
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
    let mut v_26: isize;
    let mut v_27: isize;
    let mut v_28: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_31: isize;
    let mut v_32: isize;
    let mut v_33: isize;
    B_stemmed = false;
    r_measure(m)?;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_1 = m.limit - m.cursor;
    'lab0_31: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_1)?;
        if among_var == 0 {
            break 'lab0_31;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                if m.var(1) > m.cursor {
                    break 'lab0_31;
                }
                v_2 = m.limit - m.cursor;
                'lab1_32: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 't' {
                        break 'lab1_32;
                    }
                    m.cursor -= 1;
                    if m.var(1) > m.cursor {
                        break 'lab1_32;
                    }
                    break 'lab0_31;
                }
                m.cursor = m.limit - v_2;
                if !r_C(m)? {
                    break 'lab0_31;
                }
                m.slice_from("")?;
            } else {
                if among_var == 3 {
                    if m.var(1) > m.cursor {
                        break 'lab0_31;
                    }
                    m.slice_from("ie")?;
                } else {
                    if among_var == 4 {
                        'repeat33: {
                            v_3 = m.limit - m.cursor;
                            'lab1_34: {
                                v_4 = m.limit - m.cursor;
                                if !m.eq_s_b("ar")? {
                                    break 'lab1_34;
                                }
                                if m.var(1) > m.cursor {
                                    break 'lab1_34;
                                }
                                if !r_C(m)? {
                                    break 'lab1_34;
                                }
                                m.cursor = m.limit - v_4;
                                m.slice_from("")?;
                                r_lengthen_V(m)?;
                                break 'repeat33;
                            }
                            m.cursor = m.limit - v_3;
                            'lab1_35: {
                                v_5 = m.limit - m.cursor;
                                if !m.eq_s_b("er")? {
                                    break 'lab1_35;
                                }
                                if m.var(1) > m.cursor {
                                    break 'lab1_35;
                                }
                                if !r_C(m)? {
                                    break 'lab1_35;
                                }
                                m.cursor = m.limit - v_5;
                                m.slice_from("")?;
                                break 'repeat33;
                            }
                            m.cursor = m.limit - v_3;
                            if m.var(1) > m.cursor {
                                break 'lab0_31;
                            }
                            if !r_C(m)? {
                                break 'lab0_31;
                            }
                            m.slice_from("e")?;
                        }
                    } else {
                        if among_var == 5 {
                            if m.var(1) > m.cursor {
                                break 'lab0_31;
                            }
                            m.slice_from("é")?;
                        } else {
                            if among_var == 6 {
                                if m.var(1) > m.cursor {
                                    break 'lab0_31;
                                }
                                if !r_V(m)? {
                                    break 'lab0_31;
                                }
                                m.slice_from("au")?;
                            } else {
                                if among_var == 7 {
                                    'repeat36: {
                                        v_6 = m.limit - m.cursor;
                                        'lab1_37: {
                                            if !m.eq_s_b("hed")? {
                                                break 'lab1_37;
                                            }
                                            if m.var(1) > m.cursor {
                                                break 'lab1_37;
                                            }
                                            m.bra = m.cursor;
                                            m.slice_from("heid")?;
                                            break 'repeat36;
                                        }
                                        m.cursor = m.limit - v_6;
                                        'lab1_38: {
                                            if !m.eq_s_b("nd")? {
                                                break 'lab1_38;
                                            }
                                            m.slice_from("")?;
                                            break 'repeat36;
                                        }
                                        m.cursor = m.limit - v_6;
                                        'lab1_39: {
                                            if m.cursor <= m.limit_backward
                                                || m.char_at(m.cursor - 1)? != 'd'
                                            {
                                                break 'lab1_39;
                                            }
                                            m.cursor -= 1;
                                            if m.var(1) > m.cursor {
                                                break 'lab1_39;
                                            }
                                            if !r_C(m)? {
                                                break 'lab1_39;
                                            }
                                            m.bra = m.cursor;
                                            m.slice_from("")?;
                                            break 'repeat36;
                                        }
                                        m.cursor = m.limit - v_6;
                                        'lab1_40: {
                                            'repeat41: {
                                                'lab2_42: {
                                                    if m.cursor <= m.limit_backward
                                                        || m.char_at(m.cursor - 1)? != 'i'
                                                    {
                                                        break 'lab2_42;
                                                    }
                                                    m.cursor -= 1;
                                                    break 'repeat41;
                                                }
                                                if m.cursor <= m.limit_backward
                                                    || m.char_at(m.cursor - 1)? != 'j'
                                                {
                                                    break 'lab1_40;
                                                }
                                                m.cursor -= 1;
                                            }
                                            if !r_V(m)? {
                                                break 'lab1_40;
                                            }
                                            m.slice_from("")?;
                                            break 'repeat36;
                                        }
                                        m.cursor = m.limit - v_6;
                                        if m.var(1) > m.cursor {
                                            break 'lab0_31;
                                        }
                                        if !r_C(m)? {
                                            break 'lab0_31;
                                        }
                                        m.slice_from("")?;
                                        r_lengthen_V(m)?;
                                    }
                                } else {
                                    m.slice_from("nd")?;
                                }
                            }
                        }
                    }
                }
            }
        }
        B_stemmed = true;
    }
    m.cursor = m.limit - v_1;
    v_7 = m.limit - m.cursor;
    'lab0_43: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_43;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            'repeat44: {
                v_8 = m.limit - m.cursor;
                'lab1_45: {
                    if !m.eq_s_b("'t")? {
                        break 'lab1_45;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                'lab1_46: {
                    if !m.eq_s_b("et")? {
                        break 'lab1_46;
                    }
                    m.bra = m.cursor;
                    if m.var(1) > m.cursor {
                        break 'lab1_46;
                    }
                    if !r_C(m)? {
                        break 'lab1_46;
                    }
                    m.slice_from("")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                'lab1_47: {
                    if !m.eq_s_b("rnt")? {
                        break 'lab1_47;
                    }
                    m.bra = m.cursor;
                    m.slice_from("rn")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                'lab1_48: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 't' {
                        break 'lab1_48;
                    }
                    m.cursor -= 1;
                    m.bra = m.cursor;
                    if m.var(1) > m.cursor {
                        break 'lab1_48;
                    }
                    v_9 = m.limit - m.cursor;
                    if m.cursor <= m.limit_backward {
                        break 'lab1_48;
                    }
                    m.cursor -= 1;
                    'repeat49: {
                        'lab2_50: {
                            if !m.in_grouping_b(&G_V)? {
                                break 'lab2_50;
                            }
                            break 'repeat49;
                        }
                        if !m.eq_s_b("ij")? {
                            break 'lab1_48;
                        }
                    }
                    m.cursor = m.limit - v_9;
                    m.slice_from("")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                'lab1_51: {
                    if !m.eq_s_b("ink")? {
                        break 'lab1_51;
                    }
                    m.bra = m.cursor;
                    m.slice_from("ing")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                'lab1_52: {
                    if !m.eq_s_b("mp")? {
                        break 'lab1_52;
                    }
                    m.bra = m.cursor;
                    m.slice_from("m")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                'lab1_53: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
                        break 'lab1_53;
                    }
                    m.cursor -= 1;
                    m.bra = m.cursor;
                    if m.var(1) > m.cursor {
                        break 'lab1_53;
                    }
                    m.slice_from("")?;
                    break 'repeat44;
                }
                m.cursor = m.limit - v_8;
                m.bra = m.cursor;
                if m.var(1) > m.cursor {
                    break 'lab0_43;
                }
                if !r_C(m)? {
                    break 'lab0_43;
                }
                m.slice_from("")?;
            }
        } else {
            if among_var == 2 {
                if m.var(1) > m.cursor {
                    break 'lab0_43;
                }
                m.slice_from("g")?;
            } else {
                if among_var == 3 {
                    if m.var(1) > m.cursor {
                        break 'lab0_43;
                    }
                    m.slice_from("lijk")?;
                } else {
                    if among_var == 4 {
                        if m.var(1) > m.cursor {
                            break 'lab0_43;
                        }
                        m.slice_from("isch")?;
                    } else {
                        if among_var == 5 {
                            if m.var(1) > m.cursor {
                                break 'lab0_43;
                            }
                            if !r_C(m)? {
                                break 'lab0_43;
                            }
                            m.slice_from("")?;
                        } else {
                            if among_var == 6 {
                                if m.var(1) > m.cursor {
                                    break 'lab0_43;
                                }
                                m.slice_from("t")?;
                            } else {
                                if among_var == 7 {
                                    if m.var(1) > m.cursor {
                                        break 'lab0_43;
                                    }
                                    m.slice_from("s")?;
                                } else {
                                    if among_var == 8 {
                                        if m.var(1) > m.cursor {
                                            break 'lab0_43;
                                        }
                                        m.slice_from("r")?;
                                    } else {
                                        if among_var == 9 {
                                            if m.var(1) > m.cursor {
                                                break 'lab0_43;
                                            }
                                            m.slice_from("")?;
                                            m.insert(m.cursor, m.cursor, "l")?;
                                            r_lengthen_V(m)?;
                                        } else {
                                            if among_var == 10 {
                                                if m.var(1) > m.cursor {
                                                    break 'lab0_43;
                                                }
                                                if !r_C(m)? {
                                                    break 'lab0_43;
                                                }
                                                m.slice_from("")?;
                                                m.insert(m.cursor, m.cursor, "en")?;
                                                r_lengthen_V(m)?;
                                            } else {
                                                if m.var(1) > m.cursor {
                                                    break 'lab0_43;
                                                }
                                                if !r_C(m)? {
                                                    break 'lab0_43;
                                                }
                                                m.slice_from("ief")?;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        B_stemmed = true;
    }
    m.cursor = m.limit - v_7;
    v_10 = m.limit - m.cursor;
    'lab0_54: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_3)?;
        if among_var == 0 {
            break 'lab0_54;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if m.var(1) > m.cursor {
                break 'lab0_54;
            }
            m.slice_from("eer")?;
        } else {
            if among_var == 2 {
                if m.var(1) > m.cursor {
                    break 'lab0_54;
                }
                m.slice_from("")?;
                r_lengthen_V(m)?;
            } else {
                if among_var == 3 {
                    if m.var(1) > m.cursor {
                        break 'lab0_54;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 4 {
                        m.slice_from("r")?;
                    } else {
                        if among_var == 5 {
                            'repeat55: {
                                v_11 = m.limit - m.cursor;
                                'lab1_56: {
                                    if !m.eq_s_b("ild")? {
                                        break 'lab1_56;
                                    }
                                    m.slice_from("er")?;
                                    break 'repeat55;
                                }
                                m.cursor = m.limit - v_11;
                                if m.var(1) > m.cursor {
                                    break 'lab0_54;
                                }
                                m.slice_from("")?;
                                r_lengthen_V(m)?;
                            }
                        } else {
                            if among_var == 6 {
                                if m.var(1) > m.cursor {
                                    break 'lab0_54;
                                }
                                if !r_C(m)? {
                                    break 'lab0_54;
                                }
                                m.slice_from("aar")?;
                            } else {
                                if among_var == 7 {
                                    if m.var(0) > m.cursor {
                                        break 'lab0_54;
                                    }
                                    m.slice_from("")?;
                                    m.insert(m.cursor, m.cursor, "f")?;
                                    r_lengthen_V(m)?;
                                } else {
                                    if among_var == 8 {
                                        if m.var(0) > m.cursor {
                                            break 'lab0_54;
                                        }
                                        m.slice_from("")?;
                                        m.insert(m.cursor, m.cursor, "g")?;
                                        r_lengthen_V(m)?;
                                    } else {
                                        if among_var == 9 {
                                            if m.var(1) > m.cursor {
                                                break 'lab0_54;
                                            }
                                            if !r_C(m)? {
                                                break 'lab0_54;
                                            }
                                            m.slice_from("t")?;
                                        } else {
                                            if m.var(1) > m.cursor {
                                                break 'lab0_54;
                                            }
                                            if !r_C(m)? {
                                                break 'lab0_54;
                                            }
                                            m.slice_from("d")?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        B_stemmed = true;
    }
    m.cursor = m.limit - v_10;
    v_12 = m.limit - m.cursor;
    'lab0_57: {
        'repeat58: {
            v_13 = m.limit - m.cursor;
            'lab1_59: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_4)?;
                if among_var == 0 {
                    break 'lab1_59;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    if m.var(1) > m.cursor {
                        break 'lab1_59;
                    }
                    m.slice_from("ie")?;
                } else {
                    if among_var == 2 {
                        if m.var(1) > m.cursor {
                            break 'lab1_59;
                        }
                        m.slice_from("eer")?;
                    } else {
                        if among_var == 3 {
                            if m.var(1) > m.cursor {
                                break 'lab1_59;
                            }
                            m.slice_from("")?;
                        } else {
                            if among_var == 4 {
                                if m.var(1) > m.cursor {
                                    break 'lab1_59;
                                }
                                if !r_V(m)? {
                                    break 'lab1_59;
                                }
                                m.slice_from("n")?;
                            } else {
                                if among_var == 5 {
                                    if m.var(1) > m.cursor {
                                        break 'lab1_59;
                                    }
                                    if !r_V(m)? {
                                        break 'lab1_59;
                                    }
                                    m.slice_from("l")?;
                                } else {
                                    if among_var == 6 {
                                        if m.var(1) > m.cursor {
                                            break 'lab1_59;
                                        }
                                        if !r_V(m)? {
                                            break 'lab1_59;
                                        }
                                        m.slice_from("r")?;
                                    } else {
                                        if among_var == 7 {
                                            if m.var(1) > m.cursor {
                                                break 'lab1_59;
                                            }
                                            m.slice_from("teer")?;
                                        } else {
                                            if among_var == 8 {
                                                if m.var(1) > m.cursor {
                                                    break 'lab1_59;
                                                }
                                                m.slice_from("lijk")?;
                                            } else {
                                                if m.var(1) > m.cursor {
                                                    break 'lab1_59;
                                                }
                                                if !r_C(m)? {
                                                    break 'lab1_59;
                                                }
                                                m.slice_from("")?;
                                                r_lengthen_V(m)?;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                break 'repeat58;
            }
            m.cursor = m.limit - v_13;
            m.ket = m.cursor;
            if m.find_among_b(A_5)? == 0 {
                break 'lab0_57;
            }
            m.bra = m.cursor;
            if m.var(1) > m.cursor {
                break 'lab0_57;
            }
            v_14 = m.limit - m.cursor;
            'lab1_60: {
                if !m.eq_s_b("inn")? {
                    break 'lab1_60;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_60;
                }
                break 'lab0_57;
            }
            m.cursor = m.limit - v_14;
            if !r_C(m)? {
                break 'lab0_57;
            }
            m.slice_from("")?;
            r_lengthen_V(m)?;
        }
        B_stemmed = true;
    }
    m.cursor = m.limit - v_12;
    m.cursor = m.limit_backward;
    B_GE_removed = false;
    v_15 = m.cursor;
    'lab0_61: {
        v_16 = m.cursor;
        m.bra = m.cursor;
        if !m.eq_s("ge")? {
            break 'lab0_61;
        }
        m.ket = m.cursor;
        v_17 = m.cursor;
        if m.cursor + 3 > m.limit {
            break 'lab0_61;
        }
        m.cursor += 3;
        m.cursor = v_17;
        v_18 = m.cursor;
        'repeat62: loop {
            v_19 = m.cursor;
            'lab1_63: {
                'repeat64: {
                    'lab2_65: {
                        if !m.eq_s("ij")? {
                            break 'lab2_65;
                        }
                        break 'repeat64;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_63;
                    }
                }
                break 'repeat62;
            }
            m.cursor = v_19;
            if m.cursor >= m.limit {
                break 'lab0_61;
            }
            m.cursor += 1;
        }
        'repeat66: loop {
            v_20 = m.cursor;
            'lab1_67: {
                'repeat68: {
                    'lab2_69: {
                        if !m.eq_s("ij")? {
                            break 'lab2_69;
                        }
                        break 'repeat68;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_67;
                    }
                }
                continue 'repeat66;
            }
            m.cursor = v_20;
            break 'repeat66;
        }
        if m.cursor >= m.limit {
            break 'lab0_61;
        }
        m.cursor = v_18;
        among_var = m.find_among(A_9)?;
        if among_var == 1 {
            break 'lab0_61;
        }
        B_GE_removed = true;
        m.slice_from("")?;
        v_21 = m.cursor;
        'lab1_70: {
            m.bra = m.cursor;
            among_var = m.find_among(A_10)?;
            if among_var == 0 {
                break 'lab1_70;
            }
            m.ket = m.cursor;
            m.slice_from(pick(AS_10, among_var - 1)?)?;
        }
        m.cursor = v_21;
        m.cursor = v_16;
        r_measure(m)?;
    }
    m.cursor = v_15;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_22 = m.limit - m.cursor;
    'lab0_71: {
        if !B_GE_removed {
            break 'lab0_71;
        }
        B_stemmed = true;
        if !r_Step_1c(m)? {
            break 'lab0_71;
        }
    }
    m.cursor = m.limit - v_22;
    m.cursor = m.limit_backward;
    B_GE_removed = false;
    v_23 = m.cursor;
    'lab0_72: {
        v_24 = m.cursor;
        if m.cursor >= m.limit {
            break 'lab0_72;
        }
        m.cursor += 1;
        'repeat73: loop {
            'lab1_74: {
                m.bra = m.cursor;
                if !m.eq_s("ge")? {
                    break 'lab1_74;
                }
                m.ket = m.cursor;
                break 'repeat73;
            }
            if m.cursor >= m.limit {
                break 'lab0_72;
            }
            m.cursor += 1;
        }
        v_25 = m.cursor;
        if m.cursor + 3 > m.limit {
            break 'lab0_72;
        }
        m.cursor += 3;
        m.cursor = v_25;
        v_26 = m.cursor;
        'repeat75: loop {
            v_27 = m.cursor;
            'lab1_76: {
                'repeat77: {
                    'lab2_78: {
                        if !m.eq_s("ij")? {
                            break 'lab2_78;
                        }
                        break 'repeat77;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_76;
                    }
                }
                break 'repeat75;
            }
            m.cursor = v_27;
            if m.cursor >= m.limit {
                break 'lab0_72;
            }
            m.cursor += 1;
        }
        'repeat79: loop {
            v_28 = m.cursor;
            'lab1_80: {
                'repeat81: {
                    'lab2_82: {
                        if !m.eq_s("ij")? {
                            break 'lab2_82;
                        }
                        break 'repeat81;
                    }
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_80;
                    }
                }
                continue 'repeat79;
            }
            m.cursor = v_28;
            break 'repeat79;
        }
        if m.cursor >= m.limit {
            break 'lab0_72;
        }
        m.cursor = v_26;
        B_GE_removed = true;
        m.slice_from("")?;
        v_29 = m.cursor;
        'lab1_83: {
            m.bra = m.cursor;
            among_var = m.find_among(A_11)?;
            if among_var == 0 {
                break 'lab1_83;
            }
            m.ket = m.cursor;
            m.slice_from(pick(AS_11, among_var - 1)?)?;
        }
        m.cursor = v_29;
        m.cursor = v_24;
        r_measure(m)?;
    }
    m.cursor = v_23;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_30 = m.limit - m.cursor;
    'lab0_84: {
        if !B_GE_removed {
            break 'lab0_84;
        }
        B_stemmed = true;
        if !r_Step_1c(m)? {
            break 'lab0_84;
        }
    }
    m.cursor = m.limit - v_30;
    m.cursor = m.limit_backward;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_31 = m.limit - m.cursor;
    'lab0_85: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_6)?;
        if among_var == 0 {
            break 'lab0_85;
        }
        m.bra = m.cursor;
        m.slice_from(pick(AS_6, among_var - 1)?)?;
        B_stemmed = true;
    }
    m.cursor = m.limit - v_31;
    v_32 = m.limit - m.cursor;
    'lab0_86: {
        if !B_stemmed {
            break 'lab0_86;
        }
        m.ket = m.cursor;
        among_var = m.find_among_b(A_7)?;
        if among_var == 0 {
            break 'lab0_86;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            m.slice_from("b")?;
        } else {
            if among_var == 2 {
                m.slice_from("c")?;
            } else {
                if among_var == 3 {
                    m.slice_from("d")?;
                } else {
                    if among_var == 4 {
                        m.slice_from("f")?;
                    } else {
                        if among_var == 5 {
                            m.slice_from("g")?;
                        } else {
                            if among_var == 6 {
                                m.slice_from("h")?;
                            } else {
                                if among_var == 7 {
                                    m.slice_from("j")?;
                                } else {
                                    if among_var == 8 {
                                        m.slice_from("k")?;
                                    } else {
                                        if among_var == 9 {
                                            m.slice_from("l")?;
                                        } else {
                                            if among_var == 10 {
                                                m.slice_from("m")?;
                                            } else {
                                                if among_var == 11 {
                                                    v_33 = m.limit - m.cursor;
                                                    'lab1_87: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'i'
                                                        {
                                                            break 'lab1_87;
                                                        }
                                                        m.cursor -= 1;
                                                        if m.cursor > m.limit_backward {
                                                            break 'lab1_87;
                                                        }
                                                        break 'lab0_86;
                                                    }
                                                    m.cursor = m.limit - v_33;
                                                    m.slice_from("n")?;
                                                } else {
                                                    if among_var == 12 {
                                                        m.slice_from("p")?;
                                                    } else {
                                                        if among_var == 13 {
                                                            m.slice_from("q")?;
                                                        } else {
                                                            if among_var == 14 {
                                                                m.slice_from("r")?;
                                                            } else {
                                                                if among_var == 15 {
                                                                    m.slice_from("s")?;
                                                                } else {
                                                                    if among_var == 16 {
                                                                        m.slice_from("t")?;
                                                                    } else {
                                                                        if among_var == 17 {
                                                                            m.slice_from("v")?;
                                                                        } else {
                                                                            if among_var == 18 {
                                                                                m.slice_from("w")?;
                                                                            } else {
                                                                                if among_var == 19 {
                                                                                    m.slice_from(
                                                                                        "x",
                                                                                    )?;
                                                                                } else {
                                                                                    m.slice_from(
                                                                                        "z",
                                                                                    )?;
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    m.cursor = m.limit - v_32;
    m.cursor = m.limit_backward;
    return Ok(true);
}
