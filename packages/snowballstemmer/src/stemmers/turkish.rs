//! Translated from `turkish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_VOWEL: Grouping = Grouping::new(0x208222000000000000000000000000, &['ö', 'ü', 'ı']);

const G_U: Grouping = Grouping::new(0x200200000000000000000000000000, &['ü', 'ı']);

const G_VOWEL1: Grouping = Grouping::new(0x208002000000000000000000000000, &['ı']);

const G_VOWEL2: Grouping = Grouping::new(0x220000000000000000000000000, &['ö', 'ü']);

const G_VOWEL3: Grouping = Grouping::new(0x2000000000000000000000000, &['ı']);

const G_VOWEL4: Grouping = Grouping::new(0x220000000000000000000000000, &[]);

const G_VOWEL5: Grouping = Grouping::new(0x208000000000000000000000000000, &[]);

const G_VOWEL6: Grouping = Grouping::new(0x0, &['ö', 'ü']);

const A_0: &[Among] = &[
    Among::new("m", 1, -1, -1),
    Among::new("n", 1, -1, -1),
    Among::new("miz", 3, -1, -1),
    Among::new("niz", 3, -1, -1),
    Among::new("muz", 3, -1, -1),
    Among::new("nuz", 3, -1, -1),
    Among::new("müz", 3, -1, -1),
    Among::new("nüz", 3, -1, -1),
    Among::new("mız", 3, -1, -1),
    Among::new("nız", 3, -1, -1),
];

const A_1: &[Among] = &[Among::new("leri", 4, -1, -1), Among::new("ları", 4, -1, -1)];

const A_2: &[Among] = &[
    Among::new("ni", 2, -1, -1),
    Among::new("nu", 2, -1, -1),
    Among::new("nü", 2, -1, -1),
    Among::new("nı", 2, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("in", 2, -1, -1),
    Among::new("un", 2, -1, -1),
    Among::new("ün", 2, -1, -1),
    Among::new("ın", 2, -1, -1),
];

const A_4: &[Among] = &[Among::new("a", 1, -1, -1), Among::new("e", 1, -1, -1)];

const A_5: &[Among] = &[Among::new("na", 2, -1, -1), Among::new("ne", 2, -1, -1)];

const A_6: &[Among] = &[
    Among::new("da", 2, -1, -1),
    Among::new("ta", 2, -1, -1),
    Among::new("de", 2, -1, -1),
    Among::new("te", 2, -1, -1),
];

const A_7: &[Among] = &[Among::new("nda", 3, -1, -1), Among::new("nde", 3, -1, -1)];

const A_8: &[Among] = &[
    Among::new("dan", 3, -1, -1),
    Among::new("tan", 3, -1, -1),
    Among::new("den", 3, -1, -1),
    Among::new("ten", 3, -1, -1),
];

const A_9: &[Among] = &[Among::new("ndan", 4, -1, -1), Among::new("nden", 4, -1, -1)];

const A_10: &[Among] = &[Among::new("la", 2, -1, -1), Among::new("le", 2, -1, -1)];

const A_11: &[Among] = &[Among::new("ca", 2, -1, -1), Among::new("ce", 2, -1, -1)];

const A_12: &[Among] = &[
    Among::new("im", 2, -1, -1),
    Among::new("um", 2, -1, -1),
    Among::new("üm", 2, -1, -1),
    Among::new("ım", 2, -1, -1),
];

const A_13: &[Among] = &[
    Among::new("sin", 3, -1, -1),
    Among::new("sun", 3, -1, -1),
    Among::new("sün", 3, -1, -1),
    Among::new("sın", 3, -1, -1),
];

const A_14: &[Among] = &[
    Among::new("iz", 2, -1, -1),
    Among::new("uz", 2, -1, -1),
    Among::new("üz", 2, -1, -1),
    Among::new("ız", 2, -1, -1),
];

const A_15: &[Among] = &[
    Among::new("siniz", 5, -1, -1),
    Among::new("sunuz", 5, -1, -1),
    Among::new("sünüz", 5, -1, -1),
    Among::new("sınız", 5, -1, -1),
];

const A_16: &[Among] = &[Among::new("lar", 3, -1, -1), Among::new("ler", 3, -1, -1)];

const A_17: &[Among] = &[
    Among::new("niz", 3, -1, -1),
    Among::new("nuz", 3, -1, -1),
    Among::new("nüz", 3, -1, -1),
    Among::new("nız", 3, -1, -1),
];

const A_18: &[Among] = &[
    Among::new("dir", 3, -1, -1),
    Among::new("tir", 3, -1, -1),
    Among::new("dur", 3, -1, -1),
    Among::new("tur", 3, -1, -1),
    Among::new("dür", 3, -1, -1),
    Among::new("tür", 3, -1, -1),
    Among::new("dır", 3, -1, -1),
    Among::new("tır", 3, -1, -1),
];

const A_19: &[Among] = &[
    Among::new("casına", 6, -1, -1),
    Among::new("cesine", 6, -1, -1),
];

const A_20: &[Among] = &[
    Among::new("di", 2, -1, -1),
    Among::new("ti", 2, -1, -1),
    Among::new("dik", 3, -1, -1),
    Among::new("tik", 3, -1, -1),
    Among::new("duk", 3, -1, -1),
    Among::new("tuk", 3, -1, -1),
    Among::new("dük", 3, -1, -1),
    Among::new("tük", 3, -1, -1),
    Among::new("dık", 3, -1, -1),
    Among::new("tık", 3, -1, -1),
    Among::new("dim", 3, -1, -1),
    Among::new("tim", 3, -1, -1),
    Among::new("dum", 3, -1, -1),
    Among::new("tum", 3, -1, -1),
    Among::new("düm", 3, -1, -1),
    Among::new("tüm", 3, -1, -1),
    Among::new("dım", 3, -1, -1),
    Among::new("tım", 3, -1, -1),
    Among::new("din", 3, -1, -1),
    Among::new("tin", 3, -1, -1),
    Among::new("dun", 3, -1, -1),
    Among::new("tun", 3, -1, -1),
    Among::new("dün", 3, -1, -1),
    Among::new("tün", 3, -1, -1),
    Among::new("dın", 3, -1, -1),
    Among::new("tın", 3, -1, -1),
    Among::new("du", 2, -1, -1),
    Among::new("tu", 2, -1, -1),
    Among::new("dü", 2, -1, -1),
    Among::new("tü", 2, -1, -1),
    Among::new("dı", 2, -1, -1),
    Among::new("tı", 2, -1, -1),
];

const A_21: &[Among] = &[
    Among::new("sa", 2, -1, -1),
    Among::new("se", 2, -1, -1),
    Among::new("sak", 3, -1, -1),
    Among::new("sek", 3, -1, -1),
    Among::new("sam", 3, -1, -1),
    Among::new("sem", 3, -1, -1),
    Among::new("san", 3, -1, -1),
    Among::new("sen", 3, -1, -1),
];

const A_22: &[Among] = &[
    Among::new("miş", 3, -1, -1),
    Among::new("muş", 3, -1, -1),
    Among::new("müş", 3, -1, -1),
    Among::new("mış", 3, -1, -1),
];

const A_23: &[Among] = &[
    Among::new("b", 1, -1, 1),
    Among::new("c", 1, -1, 2),
    Among::new("d", 1, -1, 3),
    Among::new("ğ", 1, -1, 4),
];

const AS_23: &[&str] = &["p", "ç", "t", "k"];

fn r_check_vowel_harmony(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    v_1 = m.limit - m.cursor;
    if !m.go_out_grouping_b(&G_VOWEL)? {
        return Ok(false);
    }
    'repeat1: {
        v_2 = m.limit - m.cursor;
        'lab0_2: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'a' {
                break 'lab0_2;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL1)? {
                break 'lab0_2;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        'lab0_3: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                break 'lab0_3;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL2)? {
                break 'lab0_3;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        'lab0_4: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ı' {
                break 'lab0_4;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL3)? {
                break 'lab0_4;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        'lab0_5: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                break 'lab0_5;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL4)? {
                break 'lab0_5;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        'lab0_6: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'o' {
                break 'lab0_6;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL5)? {
                break 'lab0_6;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        'lab0_7: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ö' {
                break 'lab0_7;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL6)? {
                break 'lab0_7;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        'lab0_8: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                break 'lab0_8;
            }
            m.cursor -= 1;
            if !m.go_out_grouping_b(&G_VOWEL5)? {
                break 'lab0_8;
            }
            break 'repeat1;
        }
        m.cursor = m.limit - v_2;
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ü' {
            return Ok(false);
        }
        m.cursor -= 1;
        if !m.go_out_grouping_b(&G_VOWEL6)? {
            return Ok(false);
        }
    }
    m.cursor = m.limit - v_1;
    return Ok(true);
}

fn r_mark_suffix_with_optional_n_consonant(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    'repeat9: {
        v_1 = m.limit - m.cursor;
        'lab0_10: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                break 'lab0_10;
            }
            m.cursor -= 1;
            v_2 = m.limit - m.cursor;
            if !m.in_grouping_b(&G_VOWEL)? {
                break 'lab0_10;
            }
            m.cursor = m.limit - v_2;
            break 'repeat9;
        }
        m.cursor = m.limit - v_1;
        'lab0_11: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'n' {
                break 'lab0_11;
            }
            m.cursor -= 1;
            return Ok(false);
        }
        v_3 = m.limit - m.cursor;
        if m.cursor <= m.limit_backward {
            return Ok(false);
        }
        m.cursor -= 1;
        if !m.in_grouping_b(&G_VOWEL)? {
            return Ok(false);
        }
        m.cursor = m.limit - v_3;
    }
    return Ok(true);
}

fn r_mark_suffix_with_optional_y_consonant(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    'repeat12: {
        v_1 = m.limit - m.cursor;
        'lab0_13: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'y' {
                break 'lab0_13;
            }
            m.cursor -= 1;
            v_2 = m.limit - m.cursor;
            if !m.in_grouping_b(&G_VOWEL)? {
                break 'lab0_13;
            }
            m.cursor = m.limit - v_2;
            break 'repeat12;
        }
        m.cursor = m.limit - v_1;
        'lab0_14: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'y' {
                break 'lab0_14;
            }
            m.cursor -= 1;
            return Ok(false);
        }
        v_3 = m.limit - m.cursor;
        if m.cursor <= m.limit_backward {
            return Ok(false);
        }
        m.cursor -= 1;
        if !m.in_grouping_b(&G_VOWEL)? {
            return Ok(false);
        }
        m.cursor = m.limit - v_3;
    }
    return Ok(true);
}

fn r_mark_possessives(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    if m.find_among_b(A_0)? == 0 {
        return Ok(false);
    }
    'repeat15: {
        v_1 = m.limit - m.cursor;
        'lab0_16: {
            if !m.in_grouping_b(&G_U)? {
                break 'lab0_16;
            }
            v_2 = m.limit - m.cursor;
            if !m.out_grouping_b(&G_VOWEL)? {
                break 'lab0_16;
            }
            m.cursor = m.limit - v_2;
            break 'repeat15;
        }
        m.cursor = m.limit - v_1;
        'lab0_17: {
            if !m.in_grouping_b(&G_U)? {
                break 'lab0_17;
            }
            return Ok(false);
        }
        v_3 = m.limit - m.cursor;
        if m.cursor <= m.limit_backward {
            return Ok(false);
        }
        m.cursor -= 1;
        if !m.out_grouping_b(&G_VOWEL)? {
            return Ok(false);
        }
        m.cursor = m.limit - v_3;
    }
    return Ok(true);
}

fn r_mark_sU(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    if !m.in_grouping_b(&G_U)? {
        return Ok(false);
    }
    'repeat18: {
        v_1 = m.limit - m.cursor;
        'lab0_19: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                break 'lab0_19;
            }
            m.cursor -= 1;
            v_2 = m.limit - m.cursor;
            if !m.in_grouping_b(&G_VOWEL)? {
                break 'lab0_19;
            }
            m.cursor = m.limit - v_2;
            break 'repeat18;
        }
        m.cursor = m.limit - v_1;
        'lab0_20: {
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 's' {
                break 'lab0_20;
            }
            m.cursor -= 1;
            return Ok(false);
        }
        v_3 = m.limit - m.cursor;
        if m.cursor <= m.limit_backward {
            return Ok(false);
        }
        m.cursor -= 1;
        if !m.in_grouping_b(&G_VOWEL)? {
            return Ok(false);
        }
        m.cursor = m.limit - v_3;
    }
    return Ok(true);
}

fn r_mark_lArI(m: &mut Machine) -> Step<bool> {
    return Ok(m.find_among_b(A_1)? != 0);
}

fn r_mark_nUn(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    if m.find_among_b(A_3)? == 0 {
        return Ok(false);
    }
    return Ok(r_mark_suffix_with_optional_n_consonant(m)?);
}

fn r_mark_DA(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    return Ok(m.find_among_b(A_6)? != 0);
}

fn r_mark_ndA(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    return Ok(m.find_among_b(A_7)? != 0);
}

fn r_mark_yUm(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    if m.find_among_b(A_12)? == 0 {
        return Ok(false);
    }
    return Ok(r_mark_suffix_with_optional_y_consonant(m)?);
}

fn r_mark_sUn(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    return Ok(m.find_among_b(A_13)? != 0);
}

fn r_mark_yUz(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    if m.find_among_b(A_14)? == 0 {
        return Ok(false);
    }
    return Ok(r_mark_suffix_with_optional_y_consonant(m)?);
}

fn r_mark_sUnUz(m: &mut Machine) -> Step<bool> {
    return Ok(m.find_among_b(A_15)? != 0);
}

fn r_mark_lAr(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    return Ok(m.find_among_b(A_16)? != 0);
}

fn r_mark_DUr(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    return Ok(m.find_among_b(A_18)? != 0);
}

fn r_mark_yDU(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    if m.find_among_b(A_20)? == 0 {
        return Ok(false);
    }
    return Ok(r_mark_suffix_with_optional_y_consonant(m)?);
}

fn r_mark_ysA(m: &mut Machine) -> Step<bool> {
    if m.find_among_b(A_21)? == 0 {
        return Ok(false);
    }
    return Ok(r_mark_suffix_with_optional_y_consonant(m)?);
}

fn r_mark_ymUs_(m: &mut Machine) -> Step<bool> {
    if !r_check_vowel_harmony(m)? {
        return Ok(false);
    }
    if m.find_among_b(A_22)? == 0 {
        return Ok(false);
    }
    return Ok(r_mark_suffix_with_optional_y_consonant(m)?);
}

fn r_stem_suffix_chain_before_ki(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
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
    m.ket = m.cursor;
    if !m.eq_s_b("ki")? {
        return Ok(false);
    }
    'repeat21: {
        v_1 = m.limit - m.cursor;
        'lab0_22: {
            if !r_mark_DA(m)? {
                break 'lab0_22;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            v_2 = m.limit - m.cursor;
            'lab1_23: {
                m.ket = m.cursor;
                'repeat24: {
                    v_3 = m.limit - m.cursor;
                    'lab2_25: {
                        if !r_mark_lAr(m)? {
                            break 'lab2_25;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        v_4 = m.limit - m.cursor;
                        'lab3_26: {
                            if !m.again(r_stem_suffix_chain_before_ki)? {
                                m.cursor = m.limit - v_4;
                                break 'lab3_26;
                            }
                        }
                        break 'repeat24;
                    }
                    m.cursor = m.limit - v_3;
                    if !r_mark_possessives(m)? {
                        m.cursor = m.limit - v_2;
                        break 'lab1_23;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    v_5 = m.limit - m.cursor;
                    'lab2_27: {
                        m.ket = m.cursor;
                        if !r_mark_lAr(m)? {
                            m.cursor = m.limit - v_5;
                            break 'lab2_27;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        if !m.again(r_stem_suffix_chain_before_ki)? {
                            m.cursor = m.limit - v_5;
                            break 'lab2_27;
                        }
                    }
                }
            }
            break 'repeat21;
        }
        m.cursor = m.limit - v_1;
        'lab0_28: {
            if !r_mark_nUn(m)? {
                break 'lab0_28;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            v_6 = m.limit - m.cursor;
            'lab1_29: {
                m.ket = m.cursor;
                'repeat30: {
                    v_7 = m.limit - m.cursor;
                    'lab2_31: {
                        if !r_mark_lArI(m)? {
                            break 'lab2_31;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        break 'repeat30;
                    }
                    m.cursor = m.limit - v_7;
                    'lab2_32: {
                        m.ket = m.cursor;
                        'repeat33: {
                            v_8 = m.limit - m.cursor;
                            'lab3_34: {
                                if !r_mark_possessives(m)? {
                                    break 'lab3_34;
                                }
                                break 'repeat33;
                            }
                            m.cursor = m.limit - v_8;
                            if !r_mark_sU(m)? {
                                break 'lab2_32;
                            }
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        v_9 = m.limit - m.cursor;
                        'lab3_35: {
                            m.ket = m.cursor;
                            if !r_mark_lAr(m)? {
                                m.cursor = m.limit - v_9;
                                break 'lab3_35;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            if !m.again(r_stem_suffix_chain_before_ki)? {
                                m.cursor = m.limit - v_9;
                                break 'lab3_35;
                            }
                        }
                        break 'repeat30;
                    }
                    m.cursor = m.limit - v_7;
                    if !m.again(r_stem_suffix_chain_before_ki)? {
                        m.cursor = m.limit - v_6;
                        break 'lab1_29;
                    }
                }
            }
            break 'repeat21;
        }
        m.cursor = m.limit - v_1;
        if !r_mark_ndA(m)? {
            return Ok(false);
        }
        'repeat36: {
            v_10 = m.limit - m.cursor;
            'lab0_37: {
                if !r_mark_lArI(m)? {
                    break 'lab0_37;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                break 'repeat36;
            }
            m.cursor = m.limit - v_10;
            'lab0_38: {
                if !r_mark_sU(m)? {
                    break 'lab0_38;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_11 = m.limit - m.cursor;
                'lab1_39: {
                    m.ket = m.cursor;
                    if !r_mark_lAr(m)? {
                        m.cursor = m.limit - v_11;
                        break 'lab1_39;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    if !m.again(r_stem_suffix_chain_before_ki)? {
                        m.cursor = m.limit - v_11;
                        break 'lab1_39;
                    }
                }
                break 'repeat36;
            }
            m.cursor = m.limit - v_10;
            if !m.again(r_stem_suffix_chain_before_ki)? {
                return Ok(false);
            }
        }
    }
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut B_continue_stemming_noun_suffixes: bool;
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
    let mut v_34: isize;
    let mut v_35: isize;
    let mut v_36: isize;
    let mut v_37: isize;
    let mut v_38: isize;
    let mut v_39: isize;
    let mut v_40: isize;
    let mut v_41: isize;
    let mut v_42: isize;
    let mut v_43: isize;
    let mut v_44: isize;
    let mut v_45: isize;
    let mut v_46: isize;
    let mut v_47: isize;
    let mut v_48: isize;
    let mut v_49: isize;
    let mut among_var: isize;
    'lab0_40: {
        v_1 = m.cursor;
        'lab1_41: {
            m.bra = m.cursor;
            'repeat42: loop {
                v_2 = m.cursor;
                'lab2_43: {
                    'lab3_44: {
                        if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
                            break 'lab3_44;
                        }
                        m.cursor += 1;
                        break 'lab2_43;
                    }
                    m.cursor = v_2;
                    break 'repeat42;
                }
                m.cursor = v_2;
                if m.cursor >= m.limit {
                    break 'lab1_41;
                }
                m.cursor += 1;
            }
            m.ket = m.cursor;
            m.slice_from("")?;
        }
        m.cursor = v_1;
        v_3 = m.cursor;
        'lab1_45: {
            if m.cursor + 2 > m.limit {
                break 'lab1_45;
            }
            m.cursor += 2;
            'repeat46: loop {
                v_4 = m.cursor;
                'lab2_47: {
                    if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
                        break 'lab2_47;
                    }
                    m.cursor += 1;
                    m.cursor = v_4;
                    break 'repeat46;
                }
                m.cursor = v_4;
                if m.cursor >= m.limit {
                    break 'lab1_45;
                }
                m.cursor += 1;
            }
            m.bra = m.cursor;
            m.cursor = m.limit;
            m.ket = m.cursor;
            m.slice_from("")?;
        }
        m.cursor = v_3;
    }
    v_5 = m.cursor;
    'repeat48: for _ in 0..2 {
        if !m.go_out_grouping(&G_VOWEL)? {
            return Ok(false);
        }
        m.cursor += 1;
    }
    m.cursor = v_5;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_6 = m.limit - m.cursor;
    'lab0_49: {
        m.ket = m.cursor;
        B_continue_stemming_noun_suffixes = true;
        'repeat50: {
            v_7 = m.limit - m.cursor;
            'lab1_51: {
                'repeat52: {
                    v_8 = m.limit - m.cursor;
                    'lab2_53: {
                        if !r_mark_ymUs_(m)? {
                            break 'lab2_53;
                        }
                        break 'repeat52;
                    }
                    m.cursor = m.limit - v_8;
                    'lab2_54: {
                        if !r_mark_yDU(m)? {
                            break 'lab2_54;
                        }
                        break 'repeat52;
                    }
                    m.cursor = m.limit - v_8;
                    'lab2_55: {
                        if !r_mark_ysA(m)? {
                            break 'lab2_55;
                        }
                        break 'repeat52;
                    }
                    m.cursor = m.limit - v_8;
                    if !m.eq_s_b("ken")? {
                        break 'lab1_51;
                    }
                    if !r_mark_suffix_with_optional_y_consonant(m)? {
                        break 'lab1_51;
                    }
                }
                break 'repeat50;
            }
            m.cursor = m.limit - v_7;
            'lab1_56: {
                if m.find_among_b(A_19)? == 0 {
                    break 'lab1_56;
                }
                'repeat57: {
                    v_9 = m.limit - m.cursor;
                    'lab2_58: {
                        if !r_mark_sUnUz(m)? {
                            break 'lab2_58;
                        }
                        break 'repeat57;
                    }
                    m.cursor = m.limit - v_9;
                    'lab2_59: {
                        if !r_mark_lAr(m)? {
                            break 'lab2_59;
                        }
                        break 'repeat57;
                    }
                    m.cursor = m.limit - v_9;
                    'lab2_60: {
                        if !r_mark_yUm(m)? {
                            break 'lab2_60;
                        }
                        break 'repeat57;
                    }
                    m.cursor = m.limit - v_9;
                    'lab2_61: {
                        if !r_mark_sUn(m)? {
                            break 'lab2_61;
                        }
                        break 'repeat57;
                    }
                    m.cursor = m.limit - v_9;
                    'lab2_62: {
                        if !r_mark_yUz(m)? {
                            break 'lab2_62;
                        }
                        break 'repeat57;
                    }
                    m.cursor = m.limit - v_9;
                }
                if !r_mark_ymUs_(m)? {
                    break 'lab1_56;
                }
                break 'repeat50;
            }
            m.cursor = m.limit - v_7;
            'lab1_63: {
                if !r_mark_lAr(m)? {
                    break 'lab1_63;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_10 = m.limit - m.cursor;
                'lab2_64: {
                    m.ket = m.cursor;
                    'repeat65: {
                        v_11 = m.limit - m.cursor;
                        'lab3_66: {
                            if !r_mark_DUr(m)? {
                                break 'lab3_66;
                            }
                            break 'repeat65;
                        }
                        m.cursor = m.limit - v_11;
                        'lab3_67: {
                            if !r_mark_yDU(m)? {
                                break 'lab3_67;
                            }
                            break 'repeat65;
                        }
                        m.cursor = m.limit - v_11;
                        'lab3_68: {
                            if !r_mark_ysA(m)? {
                                break 'lab3_68;
                            }
                            break 'repeat65;
                        }
                        m.cursor = m.limit - v_11;
                        if !r_mark_ymUs_(m)? {
                            m.cursor = m.limit - v_10;
                            break 'lab2_64;
                        }
                    }
                }
                B_continue_stemming_noun_suffixes = false;
                break 'repeat50;
            }
            m.cursor = m.limit - v_7;
            'lab1_69: {
                if !r_check_vowel_harmony(m)? {
                    break 'lab1_69;
                }
                if m.find_among_b(A_17)? == 0 {
                    break 'lab1_69;
                }
                'repeat70: {
                    v_12 = m.limit - m.cursor;
                    'lab2_71: {
                        if !r_mark_yDU(m)? {
                            break 'lab2_71;
                        }
                        break 'repeat70;
                    }
                    m.cursor = m.limit - v_12;
                    if !r_mark_ysA(m)? {
                        break 'lab1_69;
                    }
                }
                break 'repeat50;
            }
            m.cursor = m.limit - v_7;
            'lab1_72: {
                'repeat73: {
                    v_13 = m.limit - m.cursor;
                    'lab2_74: {
                        if !r_mark_sUnUz(m)? {
                            break 'lab2_74;
                        }
                        break 'repeat73;
                    }
                    m.cursor = m.limit - v_13;
                    'lab2_75: {
                        if !r_mark_yUz(m)? {
                            break 'lab2_75;
                        }
                        break 'repeat73;
                    }
                    m.cursor = m.limit - v_13;
                    'lab2_76: {
                        if !r_mark_sUn(m)? {
                            break 'lab2_76;
                        }
                        break 'repeat73;
                    }
                    m.cursor = m.limit - v_13;
                    if !r_mark_yUm(m)? {
                        break 'lab1_72;
                    }
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_14 = m.limit - m.cursor;
                'lab2_77: {
                    m.ket = m.cursor;
                    if !r_mark_ymUs_(m)? {
                        m.cursor = m.limit - v_14;
                        break 'lab2_77;
                    }
                }
                break 'repeat50;
            }
            m.cursor = m.limit - v_7;
            if !r_mark_DUr(m)? {
                break 'lab0_49;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            v_15 = m.limit - m.cursor;
            'lab1_78: {
                m.ket = m.cursor;
                'repeat79: {
                    v_16 = m.limit - m.cursor;
                    'lab2_80: {
                        if !r_mark_sUnUz(m)? {
                            break 'lab2_80;
                        }
                        break 'repeat79;
                    }
                    m.cursor = m.limit - v_16;
                    'lab2_81: {
                        if !r_mark_lAr(m)? {
                            break 'lab2_81;
                        }
                        break 'repeat79;
                    }
                    m.cursor = m.limit - v_16;
                    'lab2_82: {
                        if !r_mark_yUm(m)? {
                            break 'lab2_82;
                        }
                        break 'repeat79;
                    }
                    m.cursor = m.limit - v_16;
                    'lab2_83: {
                        if !r_mark_sUn(m)? {
                            break 'lab2_83;
                        }
                        break 'repeat79;
                    }
                    m.cursor = m.limit - v_16;
                    'lab2_84: {
                        if !r_mark_yUz(m)? {
                            break 'lab2_84;
                        }
                        break 'repeat79;
                    }
                    m.cursor = m.limit - v_16;
                }
                if !r_mark_ymUs_(m)? {
                    m.cursor = m.limit - v_15;
                    break 'lab1_78;
                }
            }
        }
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_6;
    if !B_continue_stemming_noun_suffixes {
        return Ok(false);
    }
    v_17 = m.limit - m.cursor;
    'lab0_85: {
        'repeat86: {
            v_18 = m.limit - m.cursor;
            'lab1_87: {
                m.ket = m.cursor;
                if !r_mark_lAr(m)? {
                    break 'lab1_87;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_19 = m.limit - m.cursor;
                'lab2_88: {
                    if !r_stem_suffix_chain_before_ki(m)? {
                        m.cursor = m.limit - v_19;
                        break 'lab2_88;
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_89: {
                m.ket = m.cursor;
                if !r_check_vowel_harmony(m)? {
                    break 'lab1_89;
                }
                if m.find_among_b(A_11)? == 0 {
                    break 'lab1_89;
                }
                if !r_mark_suffix_with_optional_n_consonant(m)? {
                    break 'lab1_89;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_20 = m.limit - m.cursor;
                'lab2_90: {
                    'repeat91: {
                        v_21 = m.limit - m.cursor;
                        'lab3_92: {
                            m.ket = m.cursor;
                            if !r_mark_lArI(m)? {
                                break 'lab3_92;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            break 'repeat91;
                        }
                        m.cursor = m.limit - v_21;
                        'lab3_93: {
                            m.ket = m.cursor;
                            'repeat94: {
                                v_22 = m.limit - m.cursor;
                                'lab4_95: {
                                    if !r_mark_possessives(m)? {
                                        break 'lab4_95;
                                    }
                                    break 'repeat94;
                                }
                                m.cursor = m.limit - v_22;
                                if !r_mark_sU(m)? {
                                    break 'lab3_93;
                                }
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            v_23 = m.limit - m.cursor;
                            'lab4_96: {
                                m.ket = m.cursor;
                                if !r_mark_lAr(m)? {
                                    m.cursor = m.limit - v_23;
                                    break 'lab4_96;
                                }
                                m.bra = m.cursor;
                                m.slice_from("")?;
                                if !r_stem_suffix_chain_before_ki(m)? {
                                    m.cursor = m.limit - v_23;
                                    break 'lab4_96;
                                }
                            }
                            break 'repeat91;
                        }
                        m.cursor = m.limit - v_21;
                        m.ket = m.cursor;
                        if !r_mark_lAr(m)? {
                            m.cursor = m.limit - v_20;
                            break 'lab2_90;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        if !r_stem_suffix_chain_before_ki(m)? {
                            m.cursor = m.limit - v_20;
                            break 'lab2_90;
                        }
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_97: {
                m.ket = m.cursor;
                'repeat98: {
                    v_24 = m.limit - m.cursor;
                    'lab2_99: {
                        if !r_mark_ndA(m)? {
                            break 'lab2_99;
                        }
                        break 'repeat98;
                    }
                    m.cursor = m.limit - v_24;
                    if !r_check_vowel_harmony(m)? {
                        break 'lab1_97;
                    }
                    if m.find_among_b(A_5)? == 0 {
                        break 'lab1_97;
                    }
                }
                'repeat100: {
                    v_25 = m.limit - m.cursor;
                    'lab2_101: {
                        if !r_mark_lArI(m)? {
                            break 'lab2_101;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        break 'repeat100;
                    }
                    m.cursor = m.limit - v_25;
                    'lab2_102: {
                        if !r_mark_sU(m)? {
                            break 'lab2_102;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        v_26 = m.limit - m.cursor;
                        'lab3_103: {
                            m.ket = m.cursor;
                            if !r_mark_lAr(m)? {
                                m.cursor = m.limit - v_26;
                                break 'lab3_103;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            if !r_stem_suffix_chain_before_ki(m)? {
                                m.cursor = m.limit - v_26;
                                break 'lab3_103;
                            }
                        }
                        break 'repeat100;
                    }
                    m.cursor = m.limit - v_25;
                    if !r_stem_suffix_chain_before_ki(m)? {
                        break 'lab1_97;
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_104: {
                m.ket = m.cursor;
                'repeat105: {
                    v_27 = m.limit - m.cursor;
                    'lab2_106: {
                        if !r_check_vowel_harmony(m)? {
                            break 'lab2_106;
                        }
                        if m.find_among_b(A_9)? == 0 {
                            break 'lab2_106;
                        }
                        break 'repeat105;
                    }
                    m.cursor = m.limit - v_27;
                    if !r_check_vowel_harmony(m)? {
                        break 'lab1_104;
                    }
                    if m.find_among_b(A_2)? == 0 {
                        break 'lab1_104;
                    }
                }
                'repeat107: {
                    v_28 = m.limit - m.cursor;
                    'lab2_108: {
                        if !r_mark_sU(m)? {
                            break 'lab2_108;
                        }
                        m.bra = m.cursor;
                        m.slice_from("")?;
                        v_29 = m.limit - m.cursor;
                        'lab3_109: {
                            m.ket = m.cursor;
                            if !r_mark_lAr(m)? {
                                m.cursor = m.limit - v_29;
                                break 'lab3_109;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            if !r_stem_suffix_chain_before_ki(m)? {
                                m.cursor = m.limit - v_29;
                                break 'lab3_109;
                            }
                        }
                        break 'repeat107;
                    }
                    m.cursor = m.limit - v_28;
                    if !r_mark_lArI(m)? {
                        break 'lab1_104;
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_110: {
                m.ket = m.cursor;
                if !r_check_vowel_harmony(m)? {
                    break 'lab1_110;
                }
                if m.find_among_b(A_8)? == 0 {
                    break 'lab1_110;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_30 = m.limit - m.cursor;
                'lab2_111: {
                    m.ket = m.cursor;
                    'repeat112: {
                        v_31 = m.limit - m.cursor;
                        'lab3_113: {
                            if !r_mark_possessives(m)? {
                                break 'lab3_113;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            v_32 = m.limit - m.cursor;
                            'lab4_114: {
                                m.ket = m.cursor;
                                if !r_mark_lAr(m)? {
                                    m.cursor = m.limit - v_32;
                                    break 'lab4_114;
                                }
                                m.bra = m.cursor;
                                m.slice_from("")?;
                                if !r_stem_suffix_chain_before_ki(m)? {
                                    m.cursor = m.limit - v_32;
                                    break 'lab4_114;
                                }
                            }
                            break 'repeat112;
                        }
                        m.cursor = m.limit - v_31;
                        'lab3_115: {
                            if !r_mark_lAr(m)? {
                                break 'lab3_115;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            v_33 = m.limit - m.cursor;
                            'lab4_116: {
                                if !r_stem_suffix_chain_before_ki(m)? {
                                    m.cursor = m.limit - v_33;
                                    break 'lab4_116;
                                }
                            }
                            break 'repeat112;
                        }
                        m.cursor = m.limit - v_31;
                        if !r_stem_suffix_chain_before_ki(m)? {
                            m.cursor = m.limit - v_30;
                            break 'lab2_111;
                        }
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_117: {
                m.ket = m.cursor;
                'repeat118: {
                    v_34 = m.limit - m.cursor;
                    'lab2_119: {
                        if !r_mark_nUn(m)? {
                            break 'lab2_119;
                        }
                        break 'repeat118;
                    }
                    m.cursor = m.limit - v_34;
                    if !r_check_vowel_harmony(m)? {
                        break 'lab1_117;
                    }
                    if m.find_among_b(A_10)? == 0 {
                        break 'lab1_117;
                    }
                    if !r_mark_suffix_with_optional_y_consonant(m)? {
                        break 'lab1_117;
                    }
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_35 = m.limit - m.cursor;
                'lab2_120: {
                    'repeat121: {
                        v_36 = m.limit - m.cursor;
                        'lab3_122: {
                            m.ket = m.cursor;
                            if !r_mark_lAr(m)? {
                                break 'lab3_122;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            if !r_stem_suffix_chain_before_ki(m)? {
                                break 'lab3_122;
                            }
                            break 'repeat121;
                        }
                        m.cursor = m.limit - v_36;
                        'lab3_123: {
                            m.ket = m.cursor;
                            'repeat124: {
                                v_37 = m.limit - m.cursor;
                                'lab4_125: {
                                    if !r_mark_possessives(m)? {
                                        break 'lab4_125;
                                    }
                                    break 'repeat124;
                                }
                                m.cursor = m.limit - v_37;
                                if !r_mark_sU(m)? {
                                    break 'lab3_123;
                                }
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            v_38 = m.limit - m.cursor;
                            'lab4_126: {
                                m.ket = m.cursor;
                                if !r_mark_lAr(m)? {
                                    m.cursor = m.limit - v_38;
                                    break 'lab4_126;
                                }
                                m.bra = m.cursor;
                                m.slice_from("")?;
                                if !r_stem_suffix_chain_before_ki(m)? {
                                    m.cursor = m.limit - v_38;
                                    break 'lab4_126;
                                }
                            }
                            break 'repeat121;
                        }
                        m.cursor = m.limit - v_36;
                        if !r_stem_suffix_chain_before_ki(m)? {
                            m.cursor = m.limit - v_35;
                            break 'lab2_120;
                        }
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_127: {
                m.ket = m.cursor;
                if !r_mark_lArI(m)? {
                    break 'lab1_127;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_128: {
                if !r_stem_suffix_chain_before_ki(m)? {
                    break 'lab1_128;
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            'lab1_129: {
                m.ket = m.cursor;
                'repeat130: {
                    v_39 = m.limit - m.cursor;
                    'lab2_131: {
                        if !r_mark_DA(m)? {
                            break 'lab2_131;
                        }
                        break 'repeat130;
                    }
                    m.cursor = m.limit - v_39;
                    'lab2_132: {
                        if !r_check_vowel_harmony(m)? {
                            break 'lab2_132;
                        }
                        if !m.in_grouping_b(&G_U)? {
                            break 'lab2_132;
                        }
                        if !r_mark_suffix_with_optional_y_consonant(m)? {
                            break 'lab2_132;
                        }
                        break 'repeat130;
                    }
                    m.cursor = m.limit - v_39;
                    if !r_check_vowel_harmony(m)? {
                        break 'lab1_129;
                    }
                    if m.find_among_b(A_4)? == 0 {
                        break 'lab1_129;
                    }
                    if !r_mark_suffix_with_optional_y_consonant(m)? {
                        break 'lab1_129;
                    }
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                v_40 = m.limit - m.cursor;
                'lab2_133: {
                    m.ket = m.cursor;
                    'repeat134: {
                        v_41 = m.limit - m.cursor;
                        'lab3_135: {
                            if !r_mark_possessives(m)? {
                                break 'lab3_135;
                            }
                            m.bra = m.cursor;
                            m.slice_from("")?;
                            v_42 = m.limit - m.cursor;
                            'lab4_136: {
                                m.ket = m.cursor;
                                if !r_mark_lAr(m)? {
                                    m.cursor = m.limit - v_42;
                                    break 'lab4_136;
                                }
                            }
                            break 'repeat134;
                        }
                        m.cursor = m.limit - v_41;
                        if !r_mark_lAr(m)? {
                            m.cursor = m.limit - v_40;
                            break 'lab2_133;
                        }
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    m.ket = m.cursor;
                    if !r_stem_suffix_chain_before_ki(m)? {
                        m.cursor = m.limit - v_40;
                        break 'lab2_133;
                    }
                }
                break 'repeat86;
            }
            m.cursor = m.limit - v_18;
            m.ket = m.cursor;
            'repeat137: {
                v_43 = m.limit - m.cursor;
                'lab1_138: {
                    if !r_mark_possessives(m)? {
                        break 'lab1_138;
                    }
                    break 'repeat137;
                }
                m.cursor = m.limit - v_43;
                if !r_mark_sU(m)? {
                    break 'lab0_85;
                }
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            v_44 = m.limit - m.cursor;
            'lab1_139: {
                m.ket = m.cursor;
                if !r_mark_lAr(m)? {
                    m.cursor = m.limit - v_44;
                    break 'lab1_139;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
                if !r_stem_suffix_chain_before_ki(m)? {
                    m.cursor = m.limit - v_44;
                    break 'lab1_139;
                }
            }
        }
    }
    m.cursor = m.limit - v_17;
    m.cursor = m.limit_backward;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_45 = m.limit - m.cursor;
    'lab0_140: {
        if !m.eq_s_b("ad")? {
            break 'lab0_140;
        }
        v_46 = m.limit - m.cursor;
        'lab1_141: {
            if !m.eq_s_b("soy")? {
                m.cursor = m.limit - v_46;
                break 'lab1_141;
            }
        }
        if m.cursor > m.limit_backward {
            break 'lab0_140;
        }
        return Ok(false);
    }
    m.cursor = m.limit - v_45;
    v_47 = m.limit - m.cursor;
    'lab0_142: {
        m.ket = m.cursor;
        m.bra = m.cursor;
        'repeat143: {
            'lab1_144: {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'd' {
                    break 'lab1_144;
                }
                m.cursor -= 1;
                break 'repeat143;
            }
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'g' {
                break 'lab0_142;
            }
            m.cursor -= 1;
        }
        if !m.go_out_grouping_b(&G_VOWEL)? {
            break 'lab0_142;
        }
        'repeat145: {
            v_48 = m.limit - m.cursor;
            'lab1_146: {
                'repeat147: {
                    'lab2_148: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'a' {
                            break 'lab2_148;
                        }
                        m.cursor -= 1;
                        break 'repeat147;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ı' {
                        break 'lab1_146;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("ı")?;
                break 'repeat145;
            }
            m.cursor = m.limit - v_48;
            'lab1_149: {
                'repeat150: {
                    'lab2_151: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'e' {
                            break 'lab2_151;
                        }
                        m.cursor -= 1;
                        break 'repeat150;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                        break 'lab1_149;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("i")?;
                break 'repeat145;
            }
            m.cursor = m.limit - v_48;
            'lab1_152: {
                'repeat153: {
                    'lab2_154: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'o' {
                            break 'lab2_154;
                        }
                        m.cursor -= 1;
                        break 'repeat153;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                        break 'lab1_152;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("u")?;
                break 'repeat145;
            }
            m.cursor = m.limit - v_48;
            'repeat155: {
                'lab1_156: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ö' {
                        break 'lab1_156;
                    }
                    m.cursor -= 1;
                    break 'repeat155;
                }
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ü' {
                    break 'lab0_142;
                }
                m.cursor -= 1;
            }
            m.slice_from("ü")?;
        }
    }
    m.cursor = m.limit - v_47;
    v_49 = m.limit - m.cursor;
    'lab0_157: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_23)?;
        if among_var == 0 {
            break 'lab0_157;
        }
        m.bra = m.cursor;
        m.slice_from(pick(AS_23, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_49;
    m.cursor = m.limit_backward;
    return Ok(true);
}
