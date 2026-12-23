//! Translated from `polish_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x2208222000000000000000000000000, &['ó', 'ą', 'ę']);

const A_0: &[Among] = &[
    Among::new("byście", 6, -1, 1),
    Among::new("bym", 3, -1, 1),
    Among::new("by", 2, -1, 1),
    Among::new("byśmy", 5, -1, 1),
    Among::new("byś", 3, -1, 1),
];

const A_1: &[Among] = &[
    Among::new("ąc", 2, -1, 1),
    Among::new("ając", 4, 0, 1),
    Among::new("sząc", 4, 0, 2),
    Among::new("sz", 2, -1, 1),
    Among::new("iejsz", 5, 3, 1),
];

const AS_1: &[&str] = &["", "s"];

const A_2: &[Among] = &[
    Among::with("a", 1, -1, 1, r_R1),
    Among::new("ąca", 3, 0, 1),
    Among::new("ająca", 5, 1, 1),
    Among::new("sząca", 5, 1, 2),
    Among::with("ia", 2, 0, 1, r_R1),
    Among::new("sza", 3, 0, 1),
    Among::new("iejsza", 6, 5, 1),
    Among::new("ała", 3, 0, 1),
    Among::new("iała", 4, 7, 1),
    Among::new("iła", 3, 0, 1),
    Among::new("ąc", 2, -1, 1),
    Among::new("ając", 4, 10, 1),
    Among::with("e", 1, -1, 1, r_R1),
    Among::new("ące", 3, 12, 1),
    Among::new("ające", 5, 13, 1),
    Among::new("szące", 5, 13, 2),
    Among::with("ie", 2, 12, 1, r_R1),
    Among::new("cie", 3, 16, 1),
    Among::new("acie", 4, 17, 1),
    Among::new("ecie", 4, 17, 1),
    Among::new("icie", 4, 17, 1),
    Among::new("ajcie", 5, 17, 1),
    Among::new("liście", 6, 17, 4),
    Among::new("aliście", 7, 22, 1),
    Among::new("ieliście", 8, 22, 1),
    Among::new("iliście", 7, 22, 1),
    Among::new("łyście", 6, 17, 4),
    Among::new("ałyście", 7, 26, 1),
    Among::new("iałyście", 8, 27, 1),
    Among::new("iłyście", 7, 26, 1),
    Among::new("sze", 3, 12, 1),
    Among::new("iejsze", 6, 30, 1),
    Among::with("ach", 3, -1, 1, r_R1),
    Among::with("iach", 4, 32, 1, r_R1),
    Among::new("ich", 3, -1, 5),
    Among::new("ych", 3, -1, 5),
    Among::with("i", 1, -1, 1, r_R1),
    Among::new("ali", 3, 36, 1),
    Among::new("ieli", 4, 36, 1),
    Among::new("ili", 3, 36, 1),
    Among::with("ami", 3, 36, 1, r_R1),
    Among::with("iami", 4, 40, 1, r_R1),
    Among::new("imi", 3, 36, 5),
    Among::new("ymi", 3, 36, 5),
    Among::with("owi", 3, 36, 1, r_R1),
    Among::with("iowi", 4, 44, 1, r_R1),
    Among::new("aj", 2, -1, 1),
    Among::new("ej", 2, -1, 5),
    Among::new("iej", 3, 47, 5),
    Among::new("am", 2, -1, 1),
    Among::new("ałam", 4, 49, 1),
    Among::new("iałam", 5, 50, 1),
    Among::new("iłam", 4, 49, 1),
    Among::with("em", 2, -1, 1, r_R1),
    Among::with("iem", 3, 53, 1, r_R1),
    Among::new("ałem", 4, 53, 1),
    Among::new("iałem", 5, 55, 1),
    Among::new("iłem", 4, 53, 1),
    Among::new("im", 2, -1, 5),
    Among::with("om", 2, -1, 1, r_R1),
    Among::with("iom", 3, 59, 1, r_R1),
    Among::new("ym", 2, -1, 5),
    Among::with("o", 1, -1, 1, r_R1),
    Among::new("ego", 3, 62, 5),
    Among::new("iego", 4, 63, 5),
    Among::new("ało", 3, 62, 1),
    Among::new("iało", 4, 65, 1),
    Among::new("iło", 3, 62, 1),
    Among::with("u", 1, -1, 1, r_R1),
    Among::with("iu", 2, 68, 1, r_R1),
    Among::new("emu", 3, 68, 5),
    Among::new("iemu", 4, 70, 5),
    Among::with("ów", 2, -1, 1, r_R1),
    Among::new("y", 1, -1, 5),
    Among::new("amy", 3, 73, 1),
    Among::new("emy", 3, 73, 1),
    Among::new("imy", 3, 73, 1),
    Among::new("liśmy", 5, 73, 4),
    Among::new("aliśmy", 6, 77, 1),
    Among::new("ieliśmy", 7, 77, 1),
    Among::new("iliśmy", 6, 77, 1),
    Among::new("łyśmy", 5, 73, 4),
    Among::new("ałyśmy", 6, 81, 1),
    Among::new("iałyśmy", 7, 82, 1),
    Among::new("iłyśmy", 6, 81, 1),
    Among::new("ały", 3, 73, 1),
    Among::new("iały", 4, 85, 1),
    Among::new("iły", 3, 73, 1),
    Among::new("asz", 3, -1, 1),
    Among::new("esz", 3, -1, 1),
    Among::new("isz", 3, -1, 1),
    Among::with("ą", 1, -1, 1, r_R1),
    Among::new("ącą", 3, 91, 1),
    Among::new("ającą", 5, 92, 1),
    Among::new("szącą", 5, 92, 2),
    Among::with("ią", 2, 91, 1, r_R1),
    Among::new("ają", 3, 91, 1),
    Among::new("szą", 3, 91, 3),
    Among::new("iejszą", 6, 97, 1),
    Among::new("ać", 2, -1, 1),
    Among::new("ieć", 3, -1, 1),
    Among::new("ić", 2, -1, 1),
    Among::new("ąć", 2, -1, 1),
    Among::new("aść", 3, -1, 1),
    Among::new("eść", 3, -1, 1),
    Among::new("ę", 1, -1, 1),
    Among::new("szę", 3, 105, 2),
    Among::new("ał", 2, -1, 1),
    Among::new("iał", 3, 107, 1),
    Among::new("ił", 2, -1, 1),
    Among::new("łaś", 3, -1, 4),
    Among::new("ałaś", 4, 110, 1),
    Among::new("iałaś", 5, 111, 1),
    Among::new("iłaś", 4, 110, 1),
    Among::new("łeś", 3, -1, 4),
    Among::new("ałeś", 4, 114, 1),
    Among::new("iałeś", 5, 115, 1),
    Among::new("iłeś", 4, 114, 1),
];

const A_3: &[Among] = &[
    Among::new("ć", 1, -1, 1),
    Among::new("ń", 1, -1, 2),
    Among::new("ś", 1, -1, 3),
    Among::new("ź", 1, -1, 4),
];

const AS_3: &[&str] = &["c", "n", "s", "z"];

fn r_R1(m: &mut Machine) -> Step<bool> {
    return Ok(m.var(0) <= m.cursor);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_5: isize;
    let mut among_var: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    v_1 = m.cursor;
    'lab0_1: {
        m.set_var(0, m.limit);
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_1;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_1;
        }
        m.cursor += 1;
        m.set_var(0, m.cursor);
    }
    m.cursor = v_1;
    'repeat2: {
        v_2 = m.cursor;
        'lab0_3: {
            if m.cursor + 2 > m.limit {
                break 'lab0_3;
            }
            m.cursor += 2;
            m.limit_backward = m.cursor;
            m.cursor = m.limit;
            v_3 = m.limit - m.cursor;
            'lab1_4: {
                if m.cursor < m.var(0) {
                    break 'lab1_4;
                }
                v_5 = m.limit_backward;
                m.limit_backward = m.var(0);
                m.ket = m.cursor;
                if m.find_among_b(A_0)? == 0 {
                    m.limit_backward = v_5;
                    break 'lab1_4;
                }
                m.bra = m.cursor;
                m.limit_backward = v_5;
                m.slice_from("")?;
            }
            m.cursor = m.limit - v_3;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_2)?;
            if among_var == 0 {
                break 'lab0_3;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    m.slice_from("s")?;
                } else {
                    if among_var == 3 {
                        'repeat5: {
                            v_6 = m.limit - m.cursor;
                            'lab1_6: {
                                if m.var(0) > m.cursor {
                                    break 'lab1_6;
                                }
                                m.slice_from("")?;
                                break 'repeat5;
                            }
                            m.cursor = m.limit - v_6;
                            m.slice_from("s")?;
                        }
                    } else {
                        if among_var == 4 {
                            m.slice_from("ł")?;
                        } else {
                            m.slice_from("")?;
                            v_7 = m.limit - m.cursor;
                            'lab1_7: {
                                m.ket = m.cursor;
                                among_var = m.find_among_b(A_1)?;
                                if among_var == 0 {
                                    m.cursor = m.limit - v_7;
                                    break 'lab1_7;
                                }
                                m.bra = m.cursor;
                                m.slice_from(pick(AS_1, among_var - 1)?)?;
                            }
                        }
                    }
                }
            }
            v_8 = m.limit - m.cursor;
            'lab1_8: {
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
                    m.cursor = m.limit - v_8;
                    break 'lab1_8;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                m.slice_from("")?;
            }
            m.cursor = m.limit_backward;
            break 'repeat2;
        }
        m.cursor = v_2;
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_3)?;
        if among_var == 0 {
            return Ok(false);
        }
        m.bra = m.cursor;
        if m.cursor <= m.limit_backward {
            return Ok(false);
        }
        m.slice_from(pick(AS_3, among_var - 1)?)?;
        m.cursor = m.limit_backward;
    }
    return Ok(true);
}
