//! Translated from `spanish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(
    0x208222000000000000000000000000,
    &['á', 'é', 'í', 'ó', 'ú', 'ü'],
);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 6),
    Among::new("á", 1, 0, 1),
    Among::new("é", 1, 0, 2),
    Among::new("í", 1, 0, 3),
    Among::new("ó", 1, 0, 4),
    Among::new("ú", 1, 0, 5),
];

const A_1: &[Among] = &[
    Among::new("la", 2, -1, -1),
    Among::new("sela", 4, 0, -1),
    Among::new("le", 2, -1, -1),
    Among::new("me", 2, -1, -1),
    Among::new("se", 2, -1, -1),
    Among::new("lo", 2, -1, -1),
    Among::new("selo", 4, 5, -1),
    Among::new("las", 3, -1, -1),
    Among::new("selas", 5, 7, -1),
    Among::new("les", 3, -1, -1),
    Among::new("los", 3, -1, -1),
    Among::new("selos", 5, 10, -1),
    Among::new("nos", 3, -1, -1),
];

const A_2: &[Among] = &[
    Among::new("ando", 4, -1, 6),
    Among::new("iendo", 5, -1, 6),
    Among::new("yendo", 5, -1, 7),
    Among::new("ándo", 4, -1, 2),
    Among::new("iéndo", 5, -1, 1),
    Among::new("ar", 2, -1, 6),
    Among::new("er", 2, -1, 6),
    Among::new("ir", 2, -1, 6),
    Among::new("ár", 2, -1, 3),
    Among::new("ér", 2, -1, 4),
    Among::new("ír", 2, -1, 5),
];

const A_3: &[Among] = &[
    Among::new("ic", 2, -1, -1),
    Among::new("ad", 2, -1, -1),
    Among::new("os", 2, -1, -1),
    Among::new("iv", 2, -1, 1),
];

const A_4: &[Among] = &[
    Among::new("able", 4, -1, 1),
    Among::new("ible", 4, -1, 1),
    Among::new("ante", 4, -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ic", 2, -1, 1),
    Among::new("abil", 4, -1, 1),
    Among::new("iv", 2, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ica", 3, -1, 1),
    Among::new("ancia", 5, -1, 2),
    Among::new("encia", 5, -1, 5),
    Among::new("adora", 5, -1, 2),
    Among::new("osa", 3, -1, 1),
    Among::new("ista", 4, -1, 1),
    Among::new("iva", 3, -1, 9),
    Among::new("anza", 4, -1, 1),
    Among::new("logía", 5, -1, 3),
    Among::new("idad", 4, -1, 8),
    Among::new("able", 4, -1, 1),
    Among::new("ible", 4, -1, 1),
    Among::new("ante", 4, -1, 2),
    Among::new("mente", 5, -1, 7),
    Among::new("amente", 6, 13, 6),
    Among::new("acion", 5, -1, 2),
    Among::new("ucion", 5, -1, 4),
    Among::new("ación", 5, -1, 2),
    Among::new("ución", 5, -1, 4),
    Among::new("ico", 3, -1, 1),
    Among::new("ismo", 4, -1, 1),
    Among::new("oso", 3, -1, 1),
    Among::new("amiento", 7, -1, 1),
    Among::new("imiento", 7, -1, 1),
    Among::new("ivo", 3, -1, 9),
    Among::new("ador", 4, -1, 2),
    Among::new("icas", 4, -1, 1),
    Among::new("ancias", 6, -1, 2),
    Among::new("encias", 6, -1, 5),
    Among::new("adoras", 6, -1, 2),
    Among::new("osas", 4, -1, 1),
    Among::new("istas", 5, -1, 1),
    Among::new("ivas", 4, -1, 9),
    Among::new("anzas", 5, -1, 1),
    Among::new("logías", 6, -1, 3),
    Among::new("idades", 6, -1, 8),
    Among::new("ables", 5, -1, 1),
    Among::new("ibles", 5, -1, 1),
    Among::new("aciones", 7, -1, 2),
    Among::new("uciones", 7, -1, 4),
    Among::new("adores", 6, -1, 2),
    Among::new("antes", 5, -1, 2),
    Among::new("icos", 4, -1, 1),
    Among::new("ismos", 5, -1, 1),
    Among::new("osos", 4, -1, 1),
    Among::new("amientos", 8, -1, 1),
    Among::new("imientos", 8, -1, 1),
    Among::new("ivos", 4, -1, 9),
];

const A_7: &[Among] = &[
    Among::new("ya", 2, -1, 1),
    Among::new("ye", 2, -1, 1),
    Among::new("yan", 3, -1, 1),
    Among::new("yen", 3, -1, 1),
    Among::new("yeron", 5, -1, 1),
    Among::new("yendo", 5, -1, 1),
    Among::new("yo", 2, -1, 1),
    Among::new("yas", 3, -1, 1),
    Among::new("yes", 3, -1, 1),
    Among::new("yais", 4, -1, 1),
    Among::new("yamos", 5, -1, 1),
    Among::new("yó", 2, -1, 1),
];

const A_8: &[Among] = &[
    Among::new("aba", 3, -1, 2),
    Among::new("ada", 3, -1, 2),
    Among::new("ida", 3, -1, 2),
    Among::new("ara", 3, -1, 2),
    Among::new("iera", 4, -1, 2),
    Among::new("ía", 2, -1, 2),
    Among::new("aría", 4, 5, 2),
    Among::new("ería", 4, 5, 2),
    Among::new("iría", 4, 5, 2),
    Among::new("ad", 2, -1, 2),
    Among::new("ed", 2, -1, 2),
    Among::new("id", 2, -1, 2),
    Among::new("ase", 3, -1, 2),
    Among::new("iese", 4, -1, 2),
    Among::new("aste", 4, -1, 2),
    Among::new("iste", 4, -1, 2),
    Among::new("an", 2, -1, 2),
    Among::new("aban", 4, 16, 2),
    Among::new("aran", 4, 16, 2),
    Among::new("ieran", 5, 16, 2),
    Among::new("ían", 3, 16, 2),
    Among::new("arían", 5, 20, 2),
    Among::new("erían", 5, 20, 2),
    Among::new("irían", 5, 20, 2),
    Among::new("en", 2, -1, 1),
    Among::new("asen", 4, 24, 2),
    Among::new("iesen", 5, 24, 2),
    Among::new("aron", 4, -1, 2),
    Among::new("ieron", 5, -1, 2),
    Among::new("arán", 4, -1, 2),
    Among::new("erán", 4, -1, 2),
    Among::new("irán", 4, -1, 2),
    Among::new("ado", 3, -1, 2),
    Among::new("ido", 3, -1, 2),
    Among::new("ando", 4, -1, 2),
    Among::new("iendo", 5, -1, 2),
    Among::new("ar", 2, -1, 2),
    Among::new("er", 2, -1, 2),
    Among::new("ir", 2, -1, 2),
    Among::new("as", 2, -1, 2),
    Among::new("abas", 4, 39, 2),
    Among::new("adas", 4, 39, 2),
    Among::new("idas", 4, 39, 2),
    Among::new("aras", 4, 39, 2),
    Among::new("ieras", 5, 39, 2),
    Among::new("ías", 3, 39, 2),
    Among::new("arías", 5, 45, 2),
    Among::new("erías", 5, 45, 2),
    Among::new("irías", 5, 45, 2),
    Among::new("es", 2, -1, 1),
    Among::new("ases", 4, 49, 2),
    Among::new("ieses", 5, 49, 2),
    Among::new("abais", 5, -1, 2),
    Among::new("arais", 5, -1, 2),
    Among::new("ierais", 6, -1, 2),
    Among::new("íais", 4, -1, 2),
    Among::new("aríais", 6, 55, 2),
    Among::new("eríais", 6, 55, 2),
    Among::new("iríais", 6, 55, 2),
    Among::new("aseis", 5, -1, 2),
    Among::new("ieseis", 6, -1, 2),
    Among::new("asteis", 6, -1, 2),
    Among::new("isteis", 6, -1, 2),
    Among::new("áis", 3, -1, 2),
    Among::new("éis", 3, -1, 1),
    Among::new("aréis", 5, 64, 2),
    Among::new("eréis", 5, 64, 2),
    Among::new("iréis", 5, 64, 2),
    Among::new("ados", 4, -1, 2),
    Among::new("idos", 4, -1, 2),
    Among::new("amos", 4, -1, 2),
    Among::new("ábamos", 6, 70, 2),
    Among::new("áramos", 6, 70, 2),
    Among::new("iéramos", 7, 70, 2),
    Among::new("íamos", 5, 70, 2),
    Among::new("aríamos", 7, 74, 2),
    Among::new("eríamos", 7, 74, 2),
    Among::new("iríamos", 7, 74, 2),
    Among::new("emos", 4, -1, 1),
    Among::new("aremos", 6, 78, 2),
    Among::new("eremos", 6, 78, 2),
    Among::new("iremos", 6, 78, 2),
    Among::new("ásemos", 6, 78, 2),
    Among::new("iésemos", 7, 78, 2),
    Among::new("imos", 4, -1, 2),
    Among::new("arás", 4, -1, 2),
    Among::new("erás", 4, -1, 2),
    Among::new("irás", 4, -1, 2),
    Among::new("ís", 2, -1, 2),
    Among::new("ará", 3, -1, 2),
    Among::new("erá", 3, -1, 2),
    Among::new("irá", 3, -1, 2),
    Among::new("aré", 3, -1, 2),
    Among::new("eré", 3, -1, 2),
    Among::new("iré", 3, -1, 2),
    Among::new("ió", 2, -1, 2),
];

const A_9: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("e", 1, -1, 2),
    Among::new("o", 1, -1, 1),
    Among::new("os", 2, -1, 1),
    Among::new("á", 1, -1, 1),
    Among::new("é", 1, -1, 2),
    Among::new("í", 1, -1, 1),
    Among::new("ó", 1, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut I_pV: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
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
    let mut v_15: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    'lab0_1: {
        I_pV = m.limit;
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_1 = m.cursor;
        'lab1_2: {
            'repeat3: {
                v_2 = m.cursor;
                'lab2_4: {
                    if !m.in_grouping(&G_V)? {
                        break 'lab2_4;
                    }
                    'repeat5: {
                        v_3 = m.cursor;
                        'lab3_6: {
                            if !m.out_grouping(&G_V)? {
                                break 'lab3_6;
                            }
                            if !m.go_out_grouping(&G_V)? {
                                break 'lab3_6;
                            }
                            m.cursor += 1;
                            break 'repeat5;
                        }
                        m.cursor = v_3;
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_4;
                        }
                        if !m.go_in_grouping(&G_V)? {
                            break 'lab2_4;
                        }
                        m.cursor += 1;
                    }
                    break 'repeat3;
                }
                m.cursor = v_2;
                if !m.out_grouping(&G_V)? {
                    break 'lab1_2;
                }
                'repeat7: {
                    v_4 = m.cursor;
                    'lab2_8: {
                        if !m.out_grouping(&G_V)? {
                            break 'lab2_8;
                        }
                        if !m.go_out_grouping(&G_V)? {
                            break 'lab2_8;
                        }
                        m.cursor += 1;
                        break 'repeat7;
                    }
                    m.cursor = v_4;
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_2;
                    }
                    if m.cursor >= m.limit {
                        break 'lab1_2;
                    }
                    m.cursor += 1;
                }
            }
            I_pV = m.cursor;
        }
        m.cursor = v_1;
        v_5 = m.cursor;
        'lab1_9: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_9;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_9;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_9;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_9;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_5;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_6 = m.limit - m.cursor;
    'lab0_10: {
        m.ket = m.cursor;
        if m.find_among_b(A_1)? == 0 {
            break 'lab0_10;
        }
        m.bra = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_10;
        }
        if I_pV > m.cursor {
            break 'lab0_10;
        }
        if among_var == 1 {
            m.bra = m.cursor;
            m.slice_from("iendo")?;
        } else {
            if among_var == 2 {
                m.bra = m.cursor;
                m.slice_from("ando")?;
            } else {
                if among_var == 3 {
                    m.bra = m.cursor;
                    m.slice_from("ar")?;
                } else {
                    if among_var == 4 {
                        m.bra = m.cursor;
                        m.slice_from("er")?;
                    } else {
                        if among_var == 5 {
                            m.bra = m.cursor;
                            m.slice_from("ir")?;
                        } else {
                            if among_var == 6 {
                                m.slice_from("")?;
                            } else {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                                    break 'lab0_10;
                                }
                                m.cursor -= 1;
                                m.slice_from("")?;
                            }
                        }
                    }
                }
            }
        }
    }
    m.cursor = m.limit - v_6;
    v_7 = m.limit - m.cursor;
    'lab0_11: {
        'repeat12: {
            v_8 = m.limit - m.cursor;
            'lab1_13: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_6)?;
                if among_var == 0 {
                    break 'lab1_13;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    if I_p2 > m.cursor {
                        break 'lab1_13;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 2 {
                        if I_p2 > m.cursor {
                            break 'lab1_13;
                        }
                        m.slice_from("")?;
                        v_9 = m.limit - m.cursor;
                        'lab2_14: {
                            m.ket = m.cursor;
                            if !m.eq_s_b("ic")? {
                                m.cursor = m.limit - v_9;
                                break 'lab2_14;
                            }
                            m.bra = m.cursor;
                            if I_p2 > m.cursor {
                                m.cursor = m.limit - v_9;
                                break 'lab2_14;
                            }
                            m.slice_from("")?;
                        }
                    } else {
                        if among_var == 3 {
                            if I_p2 > m.cursor {
                                break 'lab1_13;
                            }
                            m.slice_from("log")?;
                        } else {
                            if among_var == 4 {
                                if I_p2 > m.cursor {
                                    break 'lab1_13;
                                }
                                m.slice_from("u")?;
                            } else {
                                if among_var == 5 {
                                    if I_p2 > m.cursor {
                                        break 'lab1_13;
                                    }
                                    m.slice_from("ente")?;
                                } else {
                                    if among_var == 6 {
                                        if I_p1 > m.cursor {
                                            break 'lab1_13;
                                        }
                                        m.slice_from("")?;
                                        v_10 = m.limit - m.cursor;
                                        'lab2_15: {
                                            m.ket = m.cursor;
                                            among_var = m.find_among_b(A_3)?;
                                            if among_var == 0 {
                                                m.cursor = m.limit - v_10;
                                                break 'lab2_15;
                                            }
                                            m.bra = m.cursor;
                                            if I_p2 > m.cursor {
                                                m.cursor = m.limit - v_10;
                                                break 'lab2_15;
                                            }
                                            m.slice_from("")?;
                                            if among_var == 1 {
                                                m.ket = m.cursor;
                                                if !m.eq_s_b("at")? {
                                                    m.cursor = m.limit - v_10;
                                                    break 'lab2_15;
                                                }
                                                m.bra = m.cursor;
                                                if I_p2 > m.cursor {
                                                    m.cursor = m.limit - v_10;
                                                    break 'lab2_15;
                                                }
                                                m.slice_from("")?;
                                            }
                                        }
                                    } else {
                                        if among_var == 7 {
                                            if I_p2 > m.cursor {
                                                break 'lab1_13;
                                            }
                                            m.slice_from("")?;
                                            v_11 = m.limit - m.cursor;
                                            'lab2_16: {
                                                m.ket = m.cursor;
                                                if m.find_among_b(A_4)? == 0 {
                                                    m.cursor = m.limit - v_11;
                                                    break 'lab2_16;
                                                }
                                                m.bra = m.cursor;
                                                if I_p2 > m.cursor {
                                                    m.cursor = m.limit - v_11;
                                                    break 'lab2_16;
                                                }
                                                m.slice_from("")?;
                                            }
                                        } else {
                                            if among_var == 8 {
                                                if I_p2 > m.cursor {
                                                    break 'lab1_13;
                                                }
                                                m.slice_from("")?;
                                                v_12 = m.limit - m.cursor;
                                                'lab2_17: {
                                                    m.ket = m.cursor;
                                                    if m.find_among_b(A_5)? == 0 {
                                                        m.cursor = m.limit - v_12;
                                                        break 'lab2_17;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_12;
                                                        break 'lab2_17;
                                                    }
                                                    m.slice_from("")?;
                                                }
                                            } else {
                                                if I_p2 > m.cursor {
                                                    break 'lab1_13;
                                                }
                                                m.slice_from("")?;
                                                v_13 = m.limit - m.cursor;
                                                'lab2_18: {
                                                    m.ket = m.cursor;
                                                    if !m.eq_s_b("at")? {
                                                        m.cursor = m.limit - v_13;
                                                        break 'lab2_18;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_13;
                                                        break 'lab2_18;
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
                break 'repeat12;
            }
            m.cursor = m.limit - v_8;
            'lab1_19: {
                if m.cursor < I_pV {
                    break 'lab1_19;
                }
                v_15 = m.limit_backward;
                m.limit_backward = I_pV;
                m.ket = m.cursor;
                if m.find_among_b(A_7)? == 0 {
                    m.limit_backward = v_15;
                    break 'lab1_19;
                }
                m.bra = m.cursor;
                m.limit_backward = v_15;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                    break 'lab1_19;
                }
                m.cursor -= 1;
                m.slice_from("")?;
                break 'repeat12;
            }
            m.cursor = m.limit - v_8;
            if m.cursor < I_pV {
                break 'lab0_11;
            }
            v_17 = m.limit_backward;
            m.limit_backward = I_pV;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_8)?;
            if among_var == 0 {
                m.limit_backward = v_17;
                break 'lab0_11;
            }
            m.bra = m.cursor;
            m.limit_backward = v_17;
            if among_var == 1 {
                v_18 = m.limit - m.cursor;
                'lab1_20: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                        m.cursor = m.limit - v_18;
                        break 'lab1_20;
                    }
                    m.cursor -= 1;
                    v_19 = m.limit - m.cursor;
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'g' {
                        m.cursor = m.limit - v_18;
                        break 'lab1_20;
                    }
                    m.cursor -= 1;
                    m.cursor = m.limit - v_19;
                }
                m.bra = m.cursor;
                m.slice_from("")?;
            } else {
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_7;
    v_20 = m.limit - m.cursor;
    'lab0_21: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_9)?;
        if among_var == 0 {
            break 'lab0_21;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_pV > m.cursor {
                break 'lab0_21;
            }
            m.slice_from("")?;
        } else {
            if I_pV > m.cursor {
                break 'lab0_21;
            }
            m.slice_from("")?;
            v_21 = m.limit - m.cursor;
            'lab1_22: {
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                    m.cursor = m.limit - v_21;
                    break 'lab1_22;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                v_22 = m.limit - m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'g' {
                    m.cursor = m.limit - v_21;
                    break 'lab1_22;
                }
                m.cursor -= 1;
                m.cursor = m.limit - v_22;
                if I_pV > m.cursor {
                    m.cursor = m.limit - v_21;
                    break 'lab1_22;
                }
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_20;
    m.cursor = m.limit_backward;
    v_23 = m.cursor;
    'lab0_23: {
        'repeat24: loop {
            v_24 = m.cursor;
            'lab1_25: {
                m.bra = m.cursor;
                among_var = m.find_among(A_0)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("a")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("e")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("i")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("o")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("u")?;
                                } else {
                                    if m.cursor >= m.limit {
                                        break 'lab1_25;
                                    }
                                    m.cursor += 1;
                                }
                            }
                        }
                    }
                }
                continue 'repeat24;
            }
            m.cursor = v_24;
            break 'repeat24;
        }
    }
    m.cursor = v_23;
    return Ok(true);
}
