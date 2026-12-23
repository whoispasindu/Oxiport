//! Translated from `italian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x208222000000000000000000000000, &['à', 'è', 'ì', 'ò', 'ù']);

const G_AEIO: Grouping = Grouping::new(0x8222000000000000000000000000, &['à', 'è', 'ì', 'ò']);

const G_CG: Grouping = Grouping::new(0x88000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("all'", 4, -1, -1),
    Among::new("d'", 2, -1, -1),
    Among::new("dall'", 5, -1, -1),
    Among::new("dell'", 5, -1, -1),
    Among::new("gl'", 3, -1, -1),
    Among::new("l'", 2, -1, -1),
    Among::new("m'", 2, -1, -1),
    Among::new("nell'", 5, -1, -1),
    Among::new("quell'", 6, -1, -1),
    Among::new("quest'", 6, -1, -1),
    Among::new("s'", 2, -1, -1),
    Among::new("sull'", 5, -1, -1),
    Among::new("t'", 2, -1, -1),
    Among::new("tutt'", 5, -1, -1),
    Among::new("un'", 3, -1, -1),
    Among::new("v'", 2, -1, -1),
];

const A_1: &[Among] = &[
    Among::new("", 0, -1, 7),
    Among::new("qu", 2, 0, 6),
    Among::new("á", 1, 0, 1),
    Among::new("é", 1, 0, 2),
    Among::new("í", 1, 0, 3),
    Among::new("ó", 1, 0, 4),
    Among::new("ú", 1, 0, 5),
];

const A_2: &[Among] = &[
    Among::new("", 0, -1, 3),
    Among::new("I", 1, 0, 1),
    Among::new("U", 1, 0, 2),
];

const A_3: &[Among] = &[
    Among::new("la", 2, -1, -1),
    Among::new("cela", 4, 0, -1),
    Among::new("gliela", 6, 0, -1),
    Among::new("mela", 4, 0, -1),
    Among::new("tela", 4, 0, -1),
    Among::new("vela", 4, 0, -1),
    Among::new("le", 2, -1, -1),
    Among::new("cele", 4, 6, -1),
    Among::new("gliele", 6, 6, -1),
    Among::new("mele", 4, 6, -1),
    Among::new("tele", 4, 6, -1),
    Among::new("vele", 4, 6, -1),
    Among::new("ne", 2, -1, -1),
    Among::new("cene", 4, 12, -1),
    Among::new("gliene", 6, 12, -1),
    Among::new("mene", 4, 12, -1),
    Among::new("sene", 4, 12, -1),
    Among::new("tene", 4, 12, -1),
    Among::new("vene", 4, 12, -1),
    Among::new("ci", 2, -1, -1),
    Among::new("li", 2, -1, -1),
    Among::new("celi", 4, 20, -1),
    Among::new("glieli", 6, 20, -1),
    Among::new("meli", 4, 20, -1),
    Among::new("teli", 4, 20, -1),
    Among::new("veli", 4, 20, -1),
    Among::new("gli", 3, 20, -1),
    Among::new("mi", 2, -1, -1),
    Among::new("si", 2, -1, -1),
    Among::new("ti", 2, -1, -1),
    Among::new("vi", 2, -1, -1),
    Among::new("lo", 2, -1, -1),
    Among::new("celo", 4, 31, -1),
    Among::new("glielo", 6, 31, -1),
    Among::new("melo", 4, 31, -1),
    Among::new("telo", 4, 31, -1),
    Among::new("velo", 4, 31, -1),
];

const A_4: &[Among] = &[
    Among::new("ando", 4, -1, 1),
    Among::new("endo", 4, -1, 1),
    Among::new("ar", 2, -1, 2),
    Among::new("er", 2, -1, 2),
    Among::new("ir", 2, -1, 2),
];

const AS_4: &[&str] = &["", "e"];

const A_5: &[Among] = &[
    Among::new("ic", 2, -1, -1),
    Among::new("abil", 4, -1, -1),
    Among::new("os", 2, -1, -1),
    Among::new("iv", 2, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ic", 2, -1, 1),
    Among::new("abil", 4, -1, 1),
    Among::new("iv", 2, -1, 1),
];

const A_7: &[Among] = &[
    Among::new("ica", 3, -1, 1),
    Among::new("logia", 5, -1, 3),
    Among::new("osa", 3, -1, 1),
    Among::new("ista", 4, -1, 1),
    Among::new("iva", 3, -1, 9),
    Among::new("anza", 4, -1, 1),
    Among::new("enza", 4, -1, 5),
    Among::new("ice", 3, -1, 1),
    Among::new("atrice", 6, 7, 1),
    Among::new("iche", 4, -1, 1),
    Among::new("logie", 5, -1, 3),
    Among::new("abile", 5, -1, 1),
    Among::new("ibile", 5, -1, 1),
    Among::new("usione", 6, -1, 4),
    Among::new("azione", 6, -1, 2),
    Among::new("uzione", 6, -1, 4),
    Among::new("atore", 5, -1, 2),
    Among::new("ose", 3, -1, 1),
    Among::new("ante", 4, -1, 1),
    Among::new("mente", 5, -1, 1),
    Among::new("amente", 6, 19, 7),
    Among::new("iste", 4, -1, 1),
    Among::new("ive", 3, -1, 9),
    Among::new("anze", 4, -1, 1),
    Among::new("enze", 4, -1, 5),
    Among::new("ici", 3, -1, 1),
    Among::new("atrici", 6, 25, 1),
    Among::new("ichi", 4, -1, 1),
    Among::new("abili", 5, -1, 1),
    Among::new("ibili", 5, -1, 1),
    Among::new("ismi", 4, -1, 1),
    Among::new("usioni", 6, -1, 4),
    Among::new("azioni", 6, -1, 2),
    Among::new("uzioni", 6, -1, 4),
    Among::new("atori", 5, -1, 2),
    Among::new("osi", 3, -1, 1),
    Among::new("anti", 4, -1, 1),
    Among::new("amenti", 6, -1, 6),
    Among::new("imenti", 6, -1, 6),
    Among::new("isti", 4, -1, 1),
    Among::new("ivi", 3, -1, 9),
    Among::new("ico", 3, -1, 1),
    Among::new("ismo", 4, -1, 1),
    Among::new("oso", 3, -1, 1),
    Among::new("amento", 6, -1, 6),
    Among::new("imento", 6, -1, 6),
    Among::new("ivo", 3, -1, 9),
    Among::new("ità", 3, -1, 8),
    Among::new("istà", 4, -1, 1),
    Among::new("istè", 4, -1, 1),
    Among::new("istì", 4, -1, 1),
];

const A_8: &[Among] = &[
    Among::new("isca", 4, -1, 1),
    Among::new("enda", 4, -1, 1),
    Among::new("ata", 3, -1, 1),
    Among::new("ita", 3, -1, 1),
    Among::new("uta", 3, -1, 1),
    Among::new("ava", 3, -1, 1),
    Among::new("eva", 3, -1, 1),
    Among::new("iva", 3, -1, 1),
    Among::new("erebbe", 6, -1, 1),
    Among::new("irebbe", 6, -1, 1),
    Among::new("isce", 4, -1, 1),
    Among::new("ende", 4, -1, 1),
    Among::new("are", 3, -1, 1),
    Among::new("ere", 3, -1, 1),
    Among::new("ire", 3, -1, 1),
    Among::new("asse", 4, -1, 1),
    Among::new("ate", 3, -1, 1),
    Among::new("avate", 5, 16, 1),
    Among::new("evate", 5, 16, 1),
    Among::new("ivate", 5, 16, 1),
    Among::new("ete", 3, -1, 1),
    Among::new("erete", 5, 20, 1),
    Among::new("irete", 5, 20, 1),
    Among::new("ite", 3, -1, 1),
    Among::new("ereste", 6, -1, 1),
    Among::new("ireste", 6, -1, 1),
    Among::new("ute", 3, -1, 1),
    Among::new("erai", 4, -1, 1),
    Among::new("irai", 4, -1, 1),
    Among::new("isci", 4, -1, 1),
    Among::new("endi", 4, -1, 1),
    Among::new("erei", 4, -1, 1),
    Among::new("irei", 4, -1, 1),
    Among::new("assi", 4, -1, 1),
    Among::new("ati", 3, -1, 1),
    Among::new("iti", 3, -1, 1),
    Among::new("eresti", 6, -1, 1),
    Among::new("iresti", 6, -1, 1),
    Among::new("uti", 3, -1, 1),
    Among::new("avi", 3, -1, 1),
    Among::new("evi", 3, -1, 1),
    Among::new("ivi", 3, -1, 1),
    Among::new("isco", 4, -1, 1),
    Among::new("ando", 4, -1, 1),
    Among::new("endo", 4, -1, 1),
    Among::new("Yamo", 4, -1, 1),
    Among::new("iamo", 4, -1, 1),
    Among::new("avamo", 5, -1, 1),
    Among::new("evamo", 5, -1, 1),
    Among::new("ivamo", 5, -1, 1),
    Among::new("eremo", 5, -1, 1),
    Among::new("iremo", 5, -1, 1),
    Among::new("assimo", 6, -1, 1),
    Among::new("ammo", 4, -1, 1),
    Among::new("emmo", 4, -1, 1),
    Among::new("eremmo", 6, 54, 1),
    Among::new("iremmo", 6, 54, 1),
    Among::new("immo", 4, -1, 1),
    Among::new("ano", 3, -1, 1),
    Among::new("iscano", 6, 58, 1),
    Among::new("avano", 5, 58, 1),
    Among::new("evano", 5, 58, 1),
    Among::new("ivano", 5, 58, 1),
    Among::new("eranno", 6, -1, 1),
    Among::new("iranno", 6, -1, 1),
    Among::new("ono", 3, -1, 1),
    Among::new("iscono", 6, 65, 1),
    Among::new("arono", 5, 65, 1),
    Among::new("erono", 5, 65, 1),
    Among::new("irono", 5, 65, 1),
    Among::new("erebbero", 8, -1, 1),
    Among::new("irebbero", 8, -1, 1),
    Among::new("assero", 6, -1, 1),
    Among::new("essero", 6, -1, 1),
    Among::new("issero", 6, -1, 1),
    Among::new("ato", 3, -1, 1),
    Among::new("ito", 3, -1, 1),
    Among::new("uto", 3, -1, 1),
    Among::new("avo", 3, -1, 1),
    Among::new("evo", 3, -1, 1),
    Among::new("ivo", 3, -1, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("ir", 2, -1, 1),
    Among::new("erà", 3, -1, 1),
    Among::new("irà", 3, -1, 1),
    Among::new("erò", 3, -1, 1),
    Among::new("irò", 3, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut among_var: isize;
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
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    let mut v_25: isize;
    let mut v_26: isize;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        if m.find_among(A_0)? == 0 {
            break 'lab0_1;
        }
        m.ket = m.cursor;
        if m.cursor >= m.limit {
            break 'lab0_1;
        }
        m.slice_from("")?;
    }
    m.cursor = v_1;
    v_2 = m.cursor;
    'lab0_2: {
        v_3 = m.cursor;
        'repeat3: loop {
            v_4 = m.cursor;
            'lab1_4: {
                m.bra = m.cursor;
                among_var = m.find_among(A_1)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("à")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("è")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("ì")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("ò")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("ù")?;
                                } else {
                                    if among_var == 6 {
                                        m.slice_from("qU")?;
                                    } else {
                                        if m.cursor >= m.limit {
                                            break 'lab1_4;
                                        }
                                        m.cursor += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'repeat3;
            }
            m.cursor = v_4;
            break 'repeat3;
        }
        m.cursor = v_3;
        'repeat5: loop {
            v_5 = m.cursor;
            'lab1_6: {
                'repeat7: loop {
                    v_6 = m.cursor;
                    'lab2_8: {
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_8;
                        }
                        m.bra = m.cursor;
                        'repeat9: {
                            v_7 = m.cursor;
                            'lab3_10: {
                                if m.cursor == m.limit || m.char_at(m.cursor)? != 'u' {
                                    break 'lab3_10;
                                }
                                m.cursor += 1;
                                m.ket = m.cursor;
                                if !m.in_grouping(&G_V)? {
                                    break 'lab3_10;
                                }
                                m.slice_from("U")?;
                                break 'repeat9;
                            }
                            m.cursor = v_7;
                            if m.cursor == m.limit || m.char_at(m.cursor)? != 'i' {
                                break 'lab2_8;
                            }
                            m.cursor += 1;
                            m.ket = m.cursor;
                            if !m.in_grouping(&G_V)? {
                                break 'lab2_8;
                            }
                            m.slice_from("I")?;
                        }
                        m.cursor = v_6;
                        break 'repeat7;
                    }
                    m.cursor = v_6;
                    if m.cursor >= m.limit {
                        break 'lab1_6;
                    }
                    m.cursor += 1;
                }
                continue 'repeat5;
            }
            m.cursor = v_5;
            break 'repeat5;
        }
    }
    m.cursor = v_2;
    'lab0_11: {
        I_pV = m.limit;
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_8 = m.cursor;
        'lab1_12: {
            'repeat13: {
                v_9 = m.cursor;
                'lab2_14: {
                    if !m.in_grouping(&G_V)? {
                        break 'lab2_14;
                    }
                    'repeat15: {
                        v_10 = m.cursor;
                        'lab3_16: {
                            if !m.out_grouping(&G_V)? {
                                break 'lab3_16;
                            }
                            if !m.go_out_grouping(&G_V)? {
                                break 'lab3_16;
                            }
                            m.cursor += 1;
                            break 'repeat15;
                        }
                        m.cursor = v_10;
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_14;
                        }
                        if !m.go_in_grouping(&G_V)? {
                            break 'lab2_14;
                        }
                        m.cursor += 1;
                    }
                    break 'repeat13;
                }
                m.cursor = v_9;
                'lab2_17: {
                    if !m.eq_s("divan")? {
                        break 'lab2_17;
                    }
                    break 'repeat13;
                }
                m.cursor = v_9;
                if !m.out_grouping(&G_V)? {
                    break 'lab1_12;
                }
                'repeat18: {
                    v_11 = m.cursor;
                    'lab2_19: {
                        if !m.out_grouping(&G_V)? {
                            break 'lab2_19;
                        }
                        if !m.go_out_grouping(&G_V)? {
                            break 'lab2_19;
                        }
                        m.cursor += 1;
                        break 'repeat18;
                    }
                    m.cursor = v_11;
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_12;
                    }
                    if m.cursor >= m.limit {
                        break 'lab1_12;
                    }
                    m.cursor += 1;
                }
            }
            I_pV = m.cursor;
        }
        m.cursor = v_8;
        v_12 = m.cursor;
        'lab1_20: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_20;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_20;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_20;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_20;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_12;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_13 = m.limit - m.cursor;
    'lab0_21: {
        m.ket = m.cursor;
        if m.find_among_b(A_3)? == 0 {
            break 'lab0_21;
        }
        m.bra = m.cursor;
        among_var = m.find_among_b(A_4)?;
        if among_var == 0 {
            break 'lab0_21;
        }
        if I_pV > m.cursor {
            break 'lab0_21;
        }
        m.slice_from(pick(AS_4, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_13;
    v_14 = m.limit - m.cursor;
    'lab0_22: {
        'repeat23: {
            v_15 = m.limit - m.cursor;
            'lab1_24: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_7)?;
                if among_var == 0 {
                    break 'lab1_24;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    if I_p2 > m.cursor {
                        break 'lab1_24;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 2 {
                        if I_p2 > m.cursor {
                            break 'lab1_24;
                        }
                        m.slice_from("")?;
                        v_16 = m.limit - m.cursor;
                        'lab2_25: {
                            m.ket = m.cursor;
                            if !m.eq_s_b("ic")? {
                                m.cursor = m.limit - v_16;
                                break 'lab2_25;
                            }
                            m.bra = m.cursor;
                            if I_p2 > m.cursor {
                                m.cursor = m.limit - v_16;
                                break 'lab2_25;
                            }
                            m.slice_from("")?;
                        }
                    } else {
                        if among_var == 3 {
                            if I_p2 > m.cursor {
                                break 'lab1_24;
                            }
                            m.slice_from("log")?;
                        } else {
                            if among_var == 4 {
                                if I_p2 > m.cursor {
                                    break 'lab1_24;
                                }
                                m.slice_from("u")?;
                            } else {
                                if among_var == 5 {
                                    if I_p2 > m.cursor {
                                        break 'lab1_24;
                                    }
                                    m.slice_from("ente")?;
                                } else {
                                    if among_var == 6 {
                                        if I_pV > m.cursor {
                                            break 'lab1_24;
                                        }
                                        m.slice_from("")?;
                                    } else {
                                        if among_var == 7 {
                                            if I_p1 > m.cursor {
                                                break 'lab1_24;
                                            }
                                            m.slice_from("")?;
                                            v_17 = m.limit - m.cursor;
                                            'lab2_26: {
                                                m.ket = m.cursor;
                                                among_var = m.find_among_b(A_5)?;
                                                if among_var == 0 {
                                                    m.cursor = m.limit - v_17;
                                                    break 'lab2_26;
                                                }
                                                m.bra = m.cursor;
                                                if I_p2 > m.cursor {
                                                    m.cursor = m.limit - v_17;
                                                    break 'lab2_26;
                                                }
                                                m.slice_from("")?;
                                                if among_var == 1 {
                                                    m.ket = m.cursor;
                                                    if !m.eq_s_b("at")? {
                                                        m.cursor = m.limit - v_17;
                                                        break 'lab2_26;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_17;
                                                        break 'lab2_26;
                                                    }
                                                    m.slice_from("")?;
                                                }
                                            }
                                        } else {
                                            if among_var == 8 {
                                                if I_p2 > m.cursor {
                                                    break 'lab1_24;
                                                }
                                                m.slice_from("")?;
                                                v_18 = m.limit - m.cursor;
                                                'lab2_27: {
                                                    m.ket = m.cursor;
                                                    if m.find_among_b(A_6)? == 0 {
                                                        m.cursor = m.limit - v_18;
                                                        break 'lab2_27;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_18;
                                                        break 'lab2_27;
                                                    }
                                                    m.slice_from("")?;
                                                }
                                            } else {
                                                if I_p2 > m.cursor {
                                                    break 'lab1_24;
                                                }
                                                m.slice_from("")?;
                                                v_19 = m.limit - m.cursor;
                                                'lab2_28: {
                                                    m.ket = m.cursor;
                                                    if !m.eq_s_b("at")? {
                                                        m.cursor = m.limit - v_19;
                                                        break 'lab2_28;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_19;
                                                        break 'lab2_28;
                                                    }
                                                    m.slice_from("")?;
                                                    m.ket = m.cursor;
                                                    if !m.eq_s_b("ic")? {
                                                        m.cursor = m.limit - v_19;
                                                        break 'lab2_28;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_19;
                                                        break 'lab2_28;
                                                    }
                                                    m.slice_from("")?;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                break 'repeat23;
            }
            m.cursor = m.limit - v_15;
            if m.cursor < I_pV {
                break 'lab0_22;
            }
            v_21 = m.limit_backward;
            m.limit_backward = I_pV;
            m.ket = m.cursor;
            if m.find_among_b(A_8)? == 0 {
                m.limit_backward = v_21;
                break 'lab0_22;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            m.limit_backward = v_21;
        }
    }
    m.cursor = m.limit - v_14;
    v_22 = m.limit - m.cursor;
    'lab0_29: {
        v_23 = m.limit - m.cursor;
        'lab1_30: {
            m.ket = m.cursor;
            if !m.in_grouping_b(&G_AEIO)? {
                m.cursor = m.limit - v_23;
                break 'lab1_30;
            }
            m.bra = m.cursor;
            if I_pV > m.cursor {
                m.cursor = m.limit - v_23;
                break 'lab1_30;
            }
            m.slice_from("")?;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                m.cursor = m.limit - v_23;
                break 'lab1_30;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            if I_pV > m.cursor {
                m.cursor = m.limit - v_23;
                break 'lab1_30;
            }
            m.slice_from("")?;
        }
        v_24 = m.limit - m.cursor;
        'lab1_31: {
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'h' {
                m.cursor = m.limit - v_24;
                break 'lab1_31;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            if !m.in_grouping_b(&G_CG)? {
                m.cursor = m.limit - v_24;
                break 'lab1_31;
            }
            if I_pV > m.cursor {
                m.cursor = m.limit - v_24;
                break 'lab1_31;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_22;
    m.cursor = m.limit_backward;
    v_25 = m.cursor;
    'lab0_32: {
        'repeat33: loop {
            v_26 = m.cursor;
            'lab1_34: {
                m.bra = m.cursor;
                among_var = m.find_among(A_2)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("i")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("u")?;
                    } else {
                        if m.cursor >= m.limit {
                            break 'lab1_34;
                        }
                        m.cursor += 1;
                    }
                }
                continue 'repeat33;
            }
            m.cursor = v_26;
            break 'repeat33;
        }
    }
    m.cursor = v_25;
    return Ok(true);
}
