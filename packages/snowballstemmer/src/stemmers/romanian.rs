//! Translated from `romanian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x208222000000000000000000000000, &['â', 'î', 'ă']);

const A_0: &[Among] = &[Among::new("ş", 1, -1, 1), Among::new("ţ", 1, -1, 2)];

const AS_0: &[&str] = &["ș", "ț"];

const A_1: &[Among] = &[
    Among::new("", 0, -1, 3),
    Among::new("I", 1, 0, 1),
    Among::new("U", 1, 0, 2),
];

const A_2: &[Among] = &[
    Among::new("ea", 2, -1, 3),
    Among::new("ația", 4, -1, 7),
    Among::new("aua", 3, -1, 2),
    Among::new("iua", 3, -1, 4),
    Among::new("ație", 4, -1, 7),
    Among::new("ele", 3, -1, 3),
    Among::new("ile", 3, -1, 5),
    Among::new("iile", 4, 6, 4),
    Among::new("iei", 3, -1, 4),
    Among::new("atei", 4, -1, 6),
    Among::new("ii", 2, -1, 4),
    Among::new("ului", 4, -1, 1),
    Among::new("ul", 2, -1, 1),
    Among::new("elor", 4, -1, 3),
    Among::new("ilor", 4, -1, 4),
    Among::new("iilor", 5, 14, 4),
];

const A_3: &[Among] = &[
    Among::new("icala", 5, -1, 4),
    Among::new("iciva", 5, -1, 4),
    Among::new("ativa", 5, -1, 5),
    Among::new("itiva", 5, -1, 6),
    Among::new("icale", 5, -1, 4),
    Among::new("ațiune", 6, -1, 5),
    Among::new("ițiune", 6, -1, 6),
    Among::new("atoare", 6, -1, 5),
    Among::new("itoare", 6, -1, 6),
    Among::new("ătoare", 6, -1, 5),
    Among::new("icitate", 7, -1, 4),
    Among::new("abilitate", 9, -1, 1),
    Among::new("ibilitate", 9, -1, 2),
    Among::new("ivitate", 7, -1, 3),
    Among::new("icive", 5, -1, 4),
    Among::new("ative", 5, -1, 5),
    Among::new("itive", 5, -1, 6),
    Among::new("icali", 5, -1, 4),
    Among::new("atori", 5, -1, 5),
    Among::new("icatori", 7, 18, 4),
    Among::new("itori", 5, -1, 6),
    Among::new("ători", 5, -1, 5),
    Among::new("icitati", 7, -1, 4),
    Among::new("abilitati", 9, -1, 1),
    Among::new("ivitati", 7, -1, 3),
    Among::new("icivi", 5, -1, 4),
    Among::new("ativi", 5, -1, 5),
    Among::new("itivi", 5, -1, 6),
    Among::new("icităi", 6, -1, 4),
    Among::new("abilităi", 8, -1, 1),
    Among::new("ivităi", 6, -1, 3),
    Among::new("icități", 7, -1, 4),
    Among::new("abilități", 9, -1, 1),
    Among::new("ivități", 7, -1, 3),
    Among::new("ical", 4, -1, 4),
    Among::new("ator", 4, -1, 5),
    Among::new("icator", 6, 35, 4),
    Among::new("itor", 4, -1, 6),
    Among::new("ător", 4, -1, 5),
    Among::new("iciv", 4, -1, 4),
    Among::new("ativ", 4, -1, 5),
    Among::new("itiv", 4, -1, 6),
    Among::new("icală", 5, -1, 4),
    Among::new("icivă", 5, -1, 4),
    Among::new("ativă", 5, -1, 5),
    Among::new("itivă", 5, -1, 6),
];

const AS_3: &[&str] = &["abil", "ibil", "iv", "ic", "at", "it"];

const A_4: &[Among] = &[
    Among::new("ica", 3, -1, 1),
    Among::new("abila", 5, -1, 1),
    Among::new("ibila", 5, -1, 1),
    Among::new("oasa", 4, -1, 1),
    Among::new("ata", 3, -1, 1),
    Among::new("ita", 3, -1, 1),
    Among::new("anta", 4, -1, 1),
    Among::new("ista", 4, -1, 3),
    Among::new("uta", 3, -1, 1),
    Among::new("iva", 3, -1, 1),
    Among::new("ic", 2, -1, 1),
    Among::new("ice", 3, -1, 1),
    Among::new("abile", 5, -1, 1),
    Among::new("ibile", 5, -1, 1),
    Among::new("isme", 4, -1, 3),
    Among::new("iune", 4, -1, 2),
    Among::new("oase", 4, -1, 1),
    Among::new("ate", 3, -1, 1),
    Among::new("itate", 5, 17, 1),
    Among::new("ite", 3, -1, 1),
    Among::new("ante", 4, -1, 1),
    Among::new("iste", 4, -1, 3),
    Among::new("ute", 3, -1, 1),
    Among::new("ive", 3, -1, 1),
    Among::new("ici", 3, -1, 1),
    Among::new("abili", 5, -1, 1),
    Among::new("ibili", 5, -1, 1),
    Among::new("iuni", 4, -1, 2),
    Among::new("atori", 5, -1, 1),
    Among::new("osi", 3, -1, 1),
    Among::new("ati", 3, -1, 1),
    Among::new("itati", 5, 30, 1),
    Among::new("iti", 3, -1, 1),
    Among::new("anti", 4, -1, 1),
    Among::new("isti", 4, -1, 3),
    Among::new("uti", 3, -1, 1),
    Among::new("iști", 4, -1, 3),
    Among::new("ivi", 3, -1, 1),
    Among::new("ităi", 4, -1, 1),
    Among::new("oși", 3, -1, 1),
    Among::new("ități", 5, -1, 1),
    Among::new("abil", 4, -1, 1),
    Among::new("ibil", 4, -1, 1),
    Among::new("ism", 3, -1, 3),
    Among::new("ator", 4, -1, 1),
    Among::new("os", 2, -1, 1),
    Among::new("at", 2, -1, 1),
    Among::new("it", 2, -1, 1),
    Among::new("ant", 3, -1, 1),
    Among::new("ist", 3, -1, 3),
    Among::new("ut", 2, -1, 1),
    Among::new("iv", 2, -1, 1),
    Among::new("ică", 3, -1, 1),
    Among::new("abilă", 5, -1, 1),
    Among::new("ibilă", 5, -1, 1),
    Among::new("oasă", 4, -1, 1),
    Among::new("ată", 3, -1, 1),
    Among::new("ită", 3, -1, 1),
    Among::new("antă", 4, -1, 1),
    Among::new("istă", 4, -1, 3),
    Among::new("ută", 3, -1, 1),
    Among::new("ivă", 3, -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ea", 2, -1, 1),
    Among::new("ia", 2, -1, 1),
    Among::new("esc", 3, -1, 1),
    Among::new("ăsc", 3, -1, 1),
    Among::new("ind", 3, -1, 1),
    Among::new("ând", 3, -1, 1),
    Among::new("are", 3, -1, 1),
    Among::new("ere", 3, -1, 1),
    Among::new("ire", 3, -1, 1),
    Among::new("âre", 3, -1, 1),
    Among::new("se", 2, -1, 2),
    Among::new("ase", 3, 10, 1),
    Among::new("sese", 4, 10, 2),
    Among::new("ise", 3, 10, 1),
    Among::new("use", 3, 10, 1),
    Among::new("âse", 3, 10, 1),
    Among::new("ește", 4, -1, 1),
    Among::new("ăște", 4, -1, 1),
    Among::new("eze", 3, -1, 1),
    Among::new("ai", 2, -1, 1),
    Among::new("eai", 3, 19, 1),
    Among::new("iai", 3, 19, 1),
    Among::new("sei", 3, -1, 2),
    Among::new("ești", 4, -1, 1),
    Among::new("ăști", 4, -1, 1),
    Among::new("ui", 2, -1, 1),
    Among::new("ezi", 3, -1, 1),
    Among::new("âi", 2, -1, 1),
    Among::new("ași", 3, -1, 1),
    Among::new("seși", 4, -1, 2),
    Among::new("aseși", 5, 29, 1),
    Among::new("seseși", 6, 29, 2),
    Among::new("iseși", 5, 29, 1),
    Among::new("useși", 5, 29, 1),
    Among::new("âseși", 5, 29, 1),
    Among::new("iși", 3, -1, 1),
    Among::new("uși", 3, -1, 1),
    Among::new("âși", 3, -1, 1),
    Among::new("ați", 3, -1, 2),
    Among::new("eați", 4, 38, 1),
    Among::new("iați", 4, 38, 1),
    Among::new("eți", 3, -1, 2),
    Among::new("iți", 3, -1, 2),
    Among::new("âți", 3, -1, 2),
    Among::new("arăți", 5, -1, 1),
    Among::new("serăți", 6, -1, 2),
    Among::new("aserăți", 7, 45, 1),
    Among::new("seserăți", 8, 45, 2),
    Among::new("iserăți", 7, 45, 1),
    Among::new("userăți", 7, 45, 1),
    Among::new("âserăți", 7, 45, 1),
    Among::new("irăți", 5, -1, 1),
    Among::new("urăți", 5, -1, 1),
    Among::new("ârăți", 5, -1, 1),
    Among::new("am", 2, -1, 1),
    Among::new("eam", 3, 54, 1),
    Among::new("iam", 3, 54, 1),
    Among::new("em", 2, -1, 2),
    Among::new("asem", 4, 57, 1),
    Among::new("sesem", 5, 57, 2),
    Among::new("isem", 4, 57, 1),
    Among::new("usem", 4, 57, 1),
    Among::new("âsem", 4, 57, 1),
    Among::new("im", 2, -1, 2),
    Among::new("âm", 2, -1, 2),
    Among::new("ăm", 2, -1, 2),
    Among::new("arăm", 4, 65, 1),
    Among::new("serăm", 5, 65, 2),
    Among::new("aserăm", 6, 67, 1),
    Among::new("seserăm", 7, 67, 2),
    Among::new("iserăm", 6, 67, 1),
    Among::new("userăm", 6, 67, 1),
    Among::new("âserăm", 6, 67, 1),
    Among::new("irăm", 4, 65, 1),
    Among::new("urăm", 4, 65, 1),
    Among::new("ârăm", 4, 65, 1),
    Among::new("au", 2, -1, 1),
    Among::new("eau", 3, 76, 1),
    Among::new("iau", 3, 76, 1),
    Among::new("indu", 4, -1, 1),
    Among::new("ându", 4, -1, 1),
    Among::new("ez", 2, -1, 1),
    Among::new("ească", 5, -1, 1),
    Among::new("ară", 3, -1, 1),
    Among::new("seră", 4, -1, 2),
    Among::new("aseră", 5, 84, 1),
    Among::new("seseră", 6, 84, 2),
    Among::new("iseră", 5, 84, 1),
    Among::new("useră", 5, 84, 1),
    Among::new("âseră", 5, 84, 1),
    Among::new("iră", 3, -1, 1),
    Among::new("ură", 3, -1, 1),
    Among::new("âră", 3, -1, 1),
    Among::new("ează", 4, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("e", 1, -1, 1),
    Among::new("ie", 2, 1, 1),
    Among::new("i", 1, -1, 1),
    Among::new("ă", 1, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut among_var: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut I_pV: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut B_standard_suffix_removed: bool;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    'lab0_1: {
        v_1 = m.cursor;
        'lab1_2: {
            'repeat3: loop {
                v_2 = m.cursor;
                'lab2_4: {
                    'repeat5: loop {
                        v_3 = m.cursor;
                        'lab3_6: {
                            m.bra = m.cursor;
                            among_var = m.find_among(A_0)?;
                            if among_var == 0 {
                                break 'lab3_6;
                            }
                            m.ket = m.cursor;
                            m.slice_from(pick(AS_0, among_var - 1)?)?;
                            m.cursor = v_3;
                            break 'repeat5;
                        }
                        m.cursor = v_3;
                        if m.cursor >= m.limit {
                            break 'lab2_4;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat3;
                }
                m.cursor = v_2;
                break 'repeat3;
            }
        }
        m.cursor = v_1;
    }
    v_4 = m.cursor;
    'lab0_7: {
        'repeat8: loop {
            v_5 = m.cursor;
            'lab1_9: {
                'repeat10: loop {
                    v_6 = m.cursor;
                    'lab2_11: {
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_11;
                        }
                        m.bra = m.cursor;
                        'repeat12: {
                            v_7 = m.cursor;
                            'lab3_13: {
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'u' {
                                    break 'lab3_13;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                if !m.in_grouping(&G_V)? {
                                    break 'lab3_13;
                                }
                                m.slice_from("U")?;
                                break 'repeat12;
                            }
                            m.cursor = v_7;
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'i' {
                                break 'lab2_11;
                            }
                            m.cursor += 1;
                            m.ket = m.cursor;
                            if !m.in_grouping(&G_V)? {
                                break 'lab2_11;
                            }
                            m.slice_from("I")?;
                        }
                        m.cursor = v_6;
                        break 'repeat10;
                    }
                    m.cursor = v_6;
                    if m.cursor >= m.limit {
                        break 'lab1_9;
                    }
                    m.cursor += 1;
                }
                continue 'repeat8;
            }
            m.cursor = v_5;
            break 'repeat8;
        }
    }
    m.cursor = v_4;
    'lab0_14: {
        I_pV = m.limit;
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_8 = m.cursor;
        'lab1_15: {
            'repeat16: {
                v_9 = m.cursor;
                'lab2_17: {
                    if !m.in_grouping(&G_V)? {
                        break 'lab2_17;
                    }
                    'repeat18: {
                        v_10 = m.cursor;
                        'lab3_19: {
                            if !m.out_grouping(&G_V)? {
                                break 'lab3_19;
                            }
                            if !m.go_out_grouping(&G_V)? {
                                break 'lab3_19;
                            }
                            m.cursor += 1;
                            break 'repeat18;
                        }
                        m.cursor = v_10;
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_17;
                        }
                        if !m.go_in_grouping(&G_V)? {
                            break 'lab2_17;
                        }
                        m.cursor += 1;
                    }
                    break 'repeat16;
                }
                m.cursor = v_9;
                if !m.out_grouping(&G_V)? {
                    break 'lab1_15;
                }
                'repeat20: {
                    v_11 = m.cursor;
                    'lab2_21: {
                        if !m.out_grouping(&G_V)? {
                            break 'lab2_21;
                        }
                        if !m.go_out_grouping(&G_V)? {
                            break 'lab2_21;
                        }
                        m.cursor += 1;
                        break 'repeat20;
                    }
                    m.cursor = v_11;
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_15;
                    }
                    if m.cursor >= m.limit {
                        break 'lab1_15;
                    }
                    m.cursor += 1;
                }
            }
            I_pV = m.cursor;
        }
        m.cursor = v_8;
        v_12 = m.cursor;
        'lab1_22: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_22;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_12;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_13 = m.limit - m.cursor;
    'lab0_23: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_23;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_23;
        }
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                m.slice_from("a")?;
            } else {
                if among_var == 3 {
                    m.slice_from("e")?;
                } else {
                    if among_var == 4 {
                        m.slice_from("i")?;
                    } else {
                        if among_var == 5 {
                            'lab1_24: {
                                if !m.eq_s_b("ab")? {
                                    break 'lab1_24;
                                }
                                break 'lab0_23;
                            }
                            m.slice_from("i")?;
                        } else {
                            if among_var == 6 {
                                m.slice_from("at")?;
                            } else {
                                m.slice_from("ați")?;
                            }
                        }
                    }
                }
            }
        }
    }
    m.cursor = m.limit - v_13;
    v_14 = m.limit - m.cursor;
    'lab0_25: {
        B_standard_suffix_removed = false;
        'repeat26: loop {
            v_15 = m.limit - m.cursor;
            'lab1_27: {
                v_16 = m.limit - m.cursor;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_3)?;
                if among_var == 0 {
                    break 'lab1_27;
                }
                m.bra = m.cursor;
                if I_p1 > m.cursor {
                    break 'lab1_27;
                }
                m.slice_from(pick(AS_3, among_var - 1)?)?;
                B_standard_suffix_removed = true;
                m.cursor = m.limit - v_16;
                continue 'repeat26;
            }
            m.cursor = m.limit - v_15;
            break 'repeat26;
        }
        m.ket = m.cursor;
        among_var = m.find_among_b(A_4)?;
        if among_var == 0 {
            break 'lab0_25;
        }
        m.bra = m.cursor;
        if I_p2 > m.cursor {
            break 'lab0_25;
        }
        if among_var == 1 {
            m.slice_from("")?;
        } else {
            if among_var == 2 {
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ț' {
                    break 'lab0_25;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                m.slice_from("t")?;
            } else {
                m.slice_from("ist")?;
            }
        }
        B_standard_suffix_removed = true;
    }
    m.cursor = m.limit - v_14;
    v_17 = m.limit - m.cursor;
    'lab0_28: {
        'repeat29: {
            'lab1_30: {
                if !B_standard_suffix_removed {
                    break 'lab1_30;
                }
                break 'repeat29;
            }
            if m.cursor < I_pV {
                break 'lab0_28;
            }
            v_19 = m.limit_backward;
            m.limit_backward = I_pV;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_5)?;
            if among_var == 0 {
                m.limit_backward = v_19;
                break 'lab0_28;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                'repeat31: {
                    'lab1_32: {
                        if !m.out_grouping_b(&G_V)? {
                            break 'lab1_32;
                        }
                        break 'repeat31;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                        m.limit_backward = v_19;
                        break 'lab0_28;
                    }
                    m.cursor -= 1;
                }
                m.slice_from("")?;
            } else {
                m.slice_from("")?;
            }
            m.limit_backward = v_19;
        }
    }
    m.cursor = m.limit - v_17;
    v_20 = m.limit - m.cursor;
    'lab0_33: {
        m.ket = m.cursor;
        if m.find_among_b(A_6)? == 0 {
            break 'lab0_33;
        }
        m.bra = m.cursor;
        if I_pV > m.cursor {
            break 'lab0_33;
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_20;
    m.cursor = m.limit_backward;
    v_21 = m.cursor;
    'lab0_34: {
        'repeat35: loop {
            v_22 = m.cursor;
            'lab1_36: {
                m.bra = m.cursor;
                among_var = m.find_among(A_1)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("i")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("u")?;
                    } else {
                        if m.cursor >= m.limit {
                            break 'lab1_36;
                        }
                        m.cursor += 1;
                    }
                }
                continue 'repeat35;
            }
            m.cursor = v_22;
            break 'repeat35;
        }
    }
    m.cursor = v_21;
    return Ok(true);
}
