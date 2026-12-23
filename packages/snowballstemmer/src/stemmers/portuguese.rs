//! Translated from `portuguese_stemmer.py` by `generate/translate.py`. Do not edit.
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
    &['á', 'â', 'é', 'ê', 'í', 'ó', 'ô', 'ú'],
);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 3),
    Among::new("ã", 1, 0, 1),
    Among::new("õ", 1, 0, 2),
];

const A_1: &[Among] = &[
    Among::new("", 0, -1, 3),
    Among::new("a~", 2, 0, 1),
    Among::new("o~", 2, 0, 2),
];

const A_2: &[Among] = &[
    Among::new("ic", 2, -1, -1),
    Among::new("ad", 2, -1, -1),
    Among::new("os", 2, -1, -1),
    Among::new("iv", 2, -1, 1),
];

const A_3: &[Among] = &[
    Among::new("ante", 4, -1, 1),
    Among::new("avel", 4, -1, 1),
    Among::new("ível", 4, -1, 1),
];

const A_4: &[Among] = &[
    Among::new("ic", 2, -1, 1),
    Among::new("abil", 4, -1, 1),
    Among::new("iv", 2, -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ica", 3, -1, 1),
    Among::new("ância", 5, -1, 1),
    Among::new("ência", 5, -1, 4),
    Among::new("logia", 5, -1, 2),
    Among::new("ira", 3, -1, 9),
    Among::new("adora", 5, -1, 1),
    Among::new("osa", 3, -1, 1),
    Among::new("ista", 4, -1, 1),
    Among::new("iva", 3, -1, 8),
    Among::new("eza", 3, -1, 1),
    Among::new("idade", 5, -1, 7),
    Among::new("ante", 4, -1, 1),
    Among::new("mente", 5, -1, 6),
    Among::new("amente", 6, 12, 5),
    Among::new("ável", 4, -1, 1),
    Among::new("ível", 4, -1, 1),
    Among::new("ico", 3, -1, 1),
    Among::new("ismo", 4, -1, 1),
    Among::new("oso", 3, -1, 1),
    Among::new("amento", 6, -1, 1),
    Among::new("imento", 6, -1, 1),
    Among::new("ivo", 3, -1, 8),
    Among::new("aça~o", 5, -1, 1),
    Among::new("uça~o", 5, -1, 3),
    Among::new("ador", 4, -1, 1),
    Among::new("icas", 4, -1, 1),
    Among::new("ências", 6, -1, 4),
    Among::new("logias", 6, -1, 2),
    Among::new("iras", 4, -1, 9),
    Among::new("adoras", 6, -1, 1),
    Among::new("osas", 4, -1, 1),
    Among::new("istas", 5, -1, 1),
    Among::new("ivas", 4, -1, 8),
    Among::new("ezas", 4, -1, 1),
    Among::new("idades", 6, -1, 7),
    Among::new("adores", 6, -1, 1),
    Among::new("antes", 5, -1, 1),
    Among::new("aço~es", 6, -1, 1),
    Among::new("uço~es", 6, -1, 3),
    Among::new("icos", 4, -1, 1),
    Among::new("ismos", 5, -1, 1),
    Among::new("osos", 4, -1, 1),
    Among::new("amentos", 7, -1, 1),
    Among::new("imentos", 7, -1, 1),
    Among::new("ivos", 4, -1, 8),
];

const A_6: &[Among] = &[
    Among::new("ada", 3, -1, 1),
    Among::new("ida", 3, -1, 1),
    Among::new("ia", 2, -1, 1),
    Among::new("aria", 4, 2, 1),
    Among::new("eria", 4, 2, 1),
    Among::new("iria", 4, 2, 1),
    Among::new("ara", 3, -1, 1),
    Among::new("era", 3, -1, 1),
    Among::new("ira", 3, -1, 1),
    Among::new("ava", 3, -1, 1),
    Among::new("asse", 4, -1, 1),
    Among::new("esse", 4, -1, 1),
    Among::new("isse", 4, -1, 1),
    Among::new("aste", 4, -1, 1),
    Among::new("este", 4, -1, 1),
    Among::new("iste", 4, -1, 1),
    Among::new("ei", 2, -1, 1),
    Among::new("arei", 4, 16, 1),
    Among::new("erei", 4, 16, 1),
    Among::new("irei", 4, 16, 1),
    Among::new("am", 2, -1, 1),
    Among::new("iam", 3, 20, 1),
    Among::new("ariam", 5, 21, 1),
    Among::new("eriam", 5, 21, 1),
    Among::new("iriam", 5, 21, 1),
    Among::new("aram", 4, 20, 1),
    Among::new("eram", 4, 20, 1),
    Among::new("iram", 4, 20, 1),
    Among::new("avam", 4, 20, 1),
    Among::new("em", 2, -1, 1),
    Among::new("arem", 4, 29, 1),
    Among::new("erem", 4, 29, 1),
    Among::new("irem", 4, 29, 1),
    Among::new("assem", 5, 29, 1),
    Among::new("essem", 5, 29, 1),
    Among::new("issem", 5, 29, 1),
    Among::new("ado", 3, -1, 1),
    Among::new("ido", 3, -1, 1),
    Among::new("ando", 4, -1, 1),
    Among::new("endo", 4, -1, 1),
    Among::new("indo", 4, -1, 1),
    Among::new("ara~o", 5, -1, 1),
    Among::new("era~o", 5, -1, 1),
    Among::new("ira~o", 5, -1, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("er", 2, -1, 1),
    Among::new("ir", 2, -1, 1),
    Among::new("as", 2, -1, 1),
    Among::new("adas", 4, 47, 1),
    Among::new("idas", 4, 47, 1),
    Among::new("ias", 3, 47, 1),
    Among::new("arias", 5, 50, 1),
    Among::new("erias", 5, 50, 1),
    Among::new("irias", 5, 50, 1),
    Among::new("aras", 4, 47, 1),
    Among::new("eras", 4, 47, 1),
    Among::new("iras", 4, 47, 1),
    Among::new("avas", 4, 47, 1),
    Among::new("es", 2, -1, 1),
    Among::new("ardes", 5, 58, 1),
    Among::new("erdes", 5, 58, 1),
    Among::new("irdes", 5, 58, 1),
    Among::new("ares", 4, 58, 1),
    Among::new("eres", 4, 58, 1),
    Among::new("ires", 4, 58, 1),
    Among::new("asses", 5, 58, 1),
    Among::new("esses", 5, 58, 1),
    Among::new("isses", 5, 58, 1),
    Among::new("astes", 5, 58, 1),
    Among::new("estes", 5, 58, 1),
    Among::new("istes", 5, 58, 1),
    Among::new("is", 2, -1, 1),
    Among::new("ais", 3, 71, 1),
    Among::new("eis", 3, 71, 1),
    Among::new("areis", 5, 73, 1),
    Among::new("ereis", 5, 73, 1),
    Among::new("ireis", 5, 73, 1),
    Among::new("áreis", 5, 73, 1),
    Among::new("éreis", 5, 73, 1),
    Among::new("íreis", 5, 73, 1),
    Among::new("ásseis", 6, 73, 1),
    Among::new("ésseis", 6, 73, 1),
    Among::new("ísseis", 6, 73, 1),
    Among::new("áveis", 5, 73, 1),
    Among::new("íeis", 4, 73, 1),
    Among::new("aríeis", 6, 84, 1),
    Among::new("eríeis", 6, 84, 1),
    Among::new("iríeis", 6, 84, 1),
    Among::new("ados", 4, -1, 1),
    Among::new("idos", 4, -1, 1),
    Among::new("amos", 4, -1, 1),
    Among::new("áramos", 6, 90, 1),
    Among::new("éramos", 6, 90, 1),
    Among::new("íramos", 6, 90, 1),
    Among::new("ávamos", 6, 90, 1),
    Among::new("íamos", 5, 90, 1),
    Among::new("aríamos", 7, 95, 1),
    Among::new("eríamos", 7, 95, 1),
    Among::new("iríamos", 7, 95, 1),
    Among::new("emos", 4, -1, 1),
    Among::new("aremos", 6, 99, 1),
    Among::new("eremos", 6, 99, 1),
    Among::new("iremos", 6, 99, 1),
    Among::new("ássemos", 7, 99, 1),
    Among::new("êssemos", 7, 99, 1),
    Among::new("íssemos", 7, 99, 1),
    Among::new("imos", 4, -1, 1),
    Among::new("armos", 5, -1, 1),
    Among::new("ermos", 5, -1, 1),
    Among::new("irmos", 5, -1, 1),
    Among::new("ámos", 4, -1, 1),
    Among::new("arás", 4, -1, 1),
    Among::new("erás", 4, -1, 1),
    Among::new("irás", 4, -1, 1),
    Among::new("eu", 2, -1, 1),
    Among::new("iu", 2, -1, 1),
    Among::new("ou", 2, -1, 1),
    Among::new("ará", 3, -1, 1),
    Among::new("erá", 3, -1, 1),
    Among::new("irá", 3, -1, 1),
];

const A_7: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("i", 1, -1, 1),
    Among::new("o", 1, -1, 1),
    Among::new("os", 2, -1, 1),
    Among::new("á", 1, -1, 1),
    Among::new("í", 1, -1, 1),
    Among::new("ó", 1, -1, 1),
];

const A_8: &[Among] = &[
    Among::new("e", 1, -1, 1),
    Among::new("ç", 1, -1, 2),
    Among::new("é", 1, -1, 1),
    Among::new("ê", 1, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut among_var: isize;
    let mut I_pV: isize;
    let mut I_p1: isize;
    let mut I_p2: isize;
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
    let mut v_15: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    let mut v_25: isize;
    v_1 = m.cursor;
    'lab0_1: {
        'repeat2: loop {
            v_2 = m.cursor;
            'lab1_3: {
                m.bra = m.cursor;
                among_var = m.find_among(A_0)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("a~")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("o~")?;
                    } else {
                        if m.cursor >= m.limit {
                            break 'lab1_3;
                        }
                        m.cursor += 1;
                    }
                }
                continue 'repeat2;
            }
            m.cursor = v_2;
            break 'repeat2;
        }
    }
    m.cursor = v_1;
    'lab0_4: {
        I_pV = m.limit;
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_3 = m.cursor;
        'lab1_5: {
            'repeat6: {
                v_4 = m.cursor;
                'lab2_7: {
                    if !m.in_grouping(&G_V)? {
                        break 'lab2_7;
                    }
                    'repeat8: {
                        v_5 = m.cursor;
                        'lab3_9: {
                            if !m.out_grouping(&G_V)? {
                                break 'lab3_9;
                            }
                            if !m.go_out_grouping(&G_V)? {
                                break 'lab3_9;
                            }
                            m.cursor += 1;
                            break 'repeat8;
                        }
                        m.cursor = v_5;
                        if !m.in_grouping(&G_V)? {
                            break 'lab2_7;
                        }
                        if !m.go_in_grouping(&G_V)? {
                            break 'lab2_7;
                        }
                        m.cursor += 1;
                    }
                    break 'repeat6;
                }
                m.cursor = v_4;
                if !m.out_grouping(&G_V)? {
                    break 'lab1_5;
                }
                'repeat10: {
                    v_6 = m.cursor;
                    'lab2_11: {
                        if !m.out_grouping(&G_V)? {
                            break 'lab2_11;
                        }
                        if !m.go_out_grouping(&G_V)? {
                            break 'lab2_11;
                        }
                        m.cursor += 1;
                        break 'repeat10;
                    }
                    m.cursor = v_6;
                    if !m.in_grouping(&G_V)? {
                        break 'lab1_5;
                    }
                    if m.cursor >= m.limit {
                        break 'lab1_5;
                    }
                    m.cursor += 1;
                }
            }
            I_pV = m.cursor;
        }
        m.cursor = v_3;
        v_7 = m.cursor;
        'lab1_12: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_12;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_12;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_12;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_12;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_7;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_8 = m.limit - m.cursor;
    'lab0_13: {
        'repeat14: {
            v_9 = m.limit - m.cursor;
            'lab1_15: {
                v_10 = m.limit - m.cursor;
                'repeat16: {
                    v_11 = m.limit - m.cursor;
                    'lab2_17: {
                        m.ket = m.cursor;
                        among_var = m.find_among_b(A_5)?;
                        if among_var == 0 {
                            break 'lab2_17;
                        }
                        m.bra = m.cursor;
                        if among_var == 1 {
                            if I_p2 > m.cursor {
                                break 'lab2_17;
                            }
                            m.slice_from("")?;
                        } else {
                            if among_var == 2 {
                                if I_p2 > m.cursor {
                                    break 'lab2_17;
                                }
                                m.slice_from("log")?;
                            } else {
                                if among_var == 3 {
                                    if I_p2 > m.cursor {
                                        break 'lab2_17;
                                    }
                                    m.slice_from("u")?;
                                } else {
                                    if among_var == 4 {
                                        if I_p2 > m.cursor {
                                            break 'lab2_17;
                                        }
                                        m.slice_from("ente")?;
                                    } else {
                                        if among_var == 5 {
                                            if I_p1 > m.cursor {
                                                break 'lab2_17;
                                            }
                                            m.slice_from("")?;
                                            v_12 = m.limit - m.cursor;
                                            'lab3_18: {
                                                m.ket = m.cursor;
                                                among_var = m.find_among_b(A_2)?;
                                                if among_var == 0 {
                                                    m.cursor = m.limit - v_12;
                                                    break 'lab3_18;
                                                }
                                                m.bra = m.cursor;
                                                if I_p2 > m.cursor {
                                                    m.cursor = m.limit - v_12;
                                                    break 'lab3_18;
                                                }
                                                m.slice_from("")?;
                                                if among_var == 1 {
                                                    m.ket = m.cursor;
                                                    if !m.eq_s_b("at")? {
                                                        m.cursor = m.limit - v_12;
                                                        break 'lab3_18;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_12;
                                                        break 'lab3_18;
                                                    }
                                                    m.slice_from("")?;
                                                }
                                            }
                                        } else {
                                            if among_var == 6 {
                                                if I_p2 > m.cursor {
                                                    break 'lab2_17;
                                                }
                                                m.slice_from("")?;
                                                v_13 = m.limit - m.cursor;
                                                'lab3_19: {
                                                    m.ket = m.cursor;
                                                    if m.find_among_b(A_3)? == 0 {
                                                        m.cursor = m.limit - v_13;
                                                        break 'lab3_19;
                                                    }
                                                    m.bra = m.cursor;
                                                    if I_p2 > m.cursor {
                                                        m.cursor = m.limit - v_13;
                                                        break 'lab3_19;
                                                    }
                                                    m.slice_from("")?;
                                                }
                                            } else {
                                                if among_var == 7 {
                                                    if I_p2 > m.cursor {
                                                        break 'lab2_17;
                                                    }
                                                    m.slice_from("")?;
                                                    v_14 = m.limit - m.cursor;
                                                    'lab3_20: {
                                                        m.ket = m.cursor;
                                                        if m.find_among_b(A_4)? == 0 {
                                                            m.cursor = m.limit - v_14;
                                                            break 'lab3_20;
                                                        }
                                                        m.bra = m.cursor;
                                                        if I_p2 > m.cursor {
                                                            m.cursor = m.limit - v_14;
                                                            break 'lab3_20;
                                                        }
                                                        m.slice_from("")?;
                                                    }
                                                } else {
                                                    if among_var == 8 {
                                                        if I_p2 > m.cursor {
                                                            break 'lab2_17;
                                                        }
                                                        m.slice_from("")?;
                                                        v_15 = m.limit - m.cursor;
                                                        'lab3_21: {
                                                            m.ket = m.cursor;
                                                            if !m.eq_s_b("at")? {
                                                                m.cursor = m.limit - v_15;
                                                                break 'lab3_21;
                                                            }
                                                            m.bra = m.cursor;
                                                            if I_p2 > m.cursor {
                                                                m.cursor = m.limit - v_15;
                                                                break 'lab3_21;
                                                            }
                                                            m.slice_from("")?;
                                                        }
                                                    } else {
                                                        if I_pV > m.cursor {
                                                            break 'lab2_17;
                                                        }
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'e'
                                                        {
                                                            break 'lab2_17;
                                                        }
                                                        m.cursor -= 1;
                                                        m.slice_from("ir")?;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        break 'repeat16;
                    }
                    m.cursor = m.limit - v_11;
                    if m.cursor < I_pV {
                        break 'lab1_15;
                    }
                    v_17 = m.limit_backward;
                    m.limit_backward = I_pV;
                    m.ket = m.cursor;
                    if m.find_among_b(A_6)? == 0 {
                        m.limit_backward = v_17;
                        break 'lab1_15;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    m.limit_backward = v_17;
                }
                m.cursor = m.limit - v_10;
                v_18 = m.limit - m.cursor;
                'lab2_22: {
                    m.ket = m.cursor;
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                        break 'lab2_22;
                    }
                    m.cursor -= 1;
                    m.bra = m.cursor;
                    v_19 = m.limit - m.cursor;
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'c' {
                        break 'lab2_22;
                    }
                    m.cursor -= 1;
                    m.cursor = m.limit - v_19;
                    if I_pV > m.cursor {
                        break 'lab2_22;
                    }
                    m.slice_from("")?;
                }
                m.cursor = m.limit - v_18;
                break 'repeat14;
            }
            m.cursor = m.limit - v_9;
            m.ket = m.cursor;
            if m.find_among_b(A_7)? == 0 {
                break 'lab0_13;
            }
            m.bra = m.cursor;
            if I_pV > m.cursor {
                break 'lab0_13;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_8;
    v_20 = m.limit - m.cursor;
    'lab0_23: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_8)?;
        if among_var == 0 {
            break 'lab0_23;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_pV > m.cursor {
                break 'lab0_23;
            }
            m.slice_from("")?;
            m.ket = m.cursor;
            'repeat24: {
                v_21 = m.limit - m.cursor;
                'lab1_25: {
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'u' {
                        break 'lab1_25;
                    }
                    m.cursor -= 1;
                    m.bra = m.cursor;
                    v_22 = m.limit - m.cursor;
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'g' {
                        break 'lab1_25;
                    }
                    m.cursor -= 1;
                    m.cursor = m.limit - v_22;
                    break 'repeat24;
                }
                m.cursor = m.limit - v_21;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                    break 'lab0_23;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                v_23 = m.limit - m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'c' {
                    break 'lab0_23;
                }
                m.cursor -= 1;
                m.cursor = m.limit - v_23;
            }
            if I_pV > m.cursor {
                break 'lab0_23;
            }
            m.slice_from("")?;
        } else {
            m.slice_from("c")?;
        }
    }
    m.cursor = m.limit - v_20;
    m.cursor = m.limit_backward;
    v_24 = m.cursor;
    'lab0_26: {
        'repeat27: loop {
            v_25 = m.cursor;
            'lab1_28: {
                m.bra = m.cursor;
                among_var = m.find_among(A_1)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("ã")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("õ")?;
                    } else {
                        if m.cursor >= m.limit {
                            break 'lab1_28;
                        }
                        m.cursor += 1;
                    }
                }
                continue 'repeat27;
            }
            m.cursor = v_25;
            break 'repeat27;
        }
    }
    m.cursor = v_24;
    return Ok(true);
}
