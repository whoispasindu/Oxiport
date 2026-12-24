//! Translated from `armenian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x0, &['ա', 'ե', 'է', 'ը', 'ի', 'ո', 'ւ', 'օ']);

const A_0: &[Among] = &[
    Among::new("րորդ", 4, -1, 1),
    Among::new("երորդ", 5, 0, 1),
    Among::new("ալի", 3, -1, 1),
    Among::new("ակի", 3, -1, 1),
    Among::new("որակ", 4, -1, 1),
    Among::new("եղ", 2, -1, 1),
    Among::new("ական", 4, -1, 1),
    Among::new("արան", 4, -1, 1),
    Among::new("են", 2, -1, 1),
    Among::new("եկեն", 4, 8, 1),
    Among::new("երեն", 4, 8, 1),
    Among::new("որէն", 4, -1, 1),
    Among::new("ին", 2, -1, 1),
    Among::new("գին", 3, 12, 1),
    Among::new("ովին", 4, 12, 1),
    Among::new("լայն", 4, -1, 1),
    Among::new("վուն", 4, -1, 1),
    Among::new("պես", 3, -1, 1),
    Among::new("իվ", 2, -1, 1),
    Among::new("ատ", 2, -1, 1),
    Among::new("ավետ", 4, -1, 1),
    Among::new("կոտ", 3, -1, 1),
    Among::new("բար", 3, -1, 1),
];

const A_1: &[Among] = &[
    Among::new("ա", 1, -1, 1),
    Among::new("ացա", 3, 0, 1),
    Among::new("եցա", 3, 0, 1),
    Among::new("վե", 2, -1, 1),
    Among::new("ացրի", 4, -1, 1),
    Among::new("ացի", 3, -1, 1),
    Among::new("եցի", 3, -1, 1),
    Among::new("վեցի", 4, 6, 1),
    Among::new("ալ", 2, -1, 1),
    Among::new("ըալ", 3, 8, 1),
    Among::new("անալ", 4, 8, 1),
    Among::new("ենալ", 4, 8, 1),
    Among::new("ացնալ", 5, 8, 1),
    Among::new("ել", 2, -1, 1),
    Among::new("ըել", 3, 13, 1),
    Among::new("նել", 3, 13, 1),
    Among::new("ցնել", 4, 15, 1),
    Among::new("եցնել", 5, 16, 1),
    Among::new("չել", 3, 13, 1),
    Among::new("վել", 3, 13, 1),
    Among::new("ացվել", 5, 19, 1),
    Among::new("եցվել", 5, 19, 1),
    Among::new("տել", 3, 13, 1),
    Among::new("ատել", 4, 22, 1),
    Among::new("ոտել", 4, 22, 1),
    Among::new("կոտել", 5, 24, 1),
    Among::new("ված", 3, -1, 1),
    Among::new("ում", 3, -1, 1),
    Among::new("վում", 4, 27, 1),
    Among::new("ան", 2, -1, 1),
    Among::new("ցան", 3, 29, 1),
    Among::new("ացան", 4, 30, 1),
    Among::new("ացրին", 5, -1, 1),
    Among::new("ացին", 4, -1, 1),
    Among::new("եցին", 4, -1, 1),
    Among::new("վեցին", 5, 34, 1),
    Among::new("ալիս", 4, -1, 1),
    Among::new("ելիս", 4, -1, 1),
    Among::new("ավ", 2, -1, 1),
    Among::new("ացավ", 4, 38, 1),
    Among::new("եցավ", 4, 38, 1),
    Among::new("ալով", 4, -1, 1),
    Among::new("ելով", 4, -1, 1),
    Among::new("ար", 2, -1, 1),
    Among::new("ացար", 4, 43, 1),
    Among::new("եցար", 4, 43, 1),
    Among::new("ացրիր", 5, -1, 1),
    Among::new("ացիր", 4, -1, 1),
    Among::new("եցիր", 4, -1, 1),
    Among::new("վեցիր", 5, 48, 1),
    Among::new("աց", 2, -1, 1),
    Among::new("եց", 2, -1, 1),
    Among::new("ացրեց", 5, 51, 1),
    Among::new("ալուց", 5, -1, 1),
    Among::new("ելուց", 5, -1, 1),
    Among::new("ալու", 4, -1, 1),
    Among::new("ելու", 4, -1, 1),
    Among::new("աք", 2, -1, 1),
    Among::new("ցաք", 3, 57, 1),
    Among::new("ացաք", 4, 58, 1),
    Among::new("ացրիք", 5, -1, 1),
    Among::new("ացիք", 4, -1, 1),
    Among::new("եցիք", 4, -1, 1),
    Among::new("վեցիք", 5, 62, 1),
    Among::new("անք", 3, -1, 1),
    Among::new("ցանք", 4, 64, 1),
    Among::new("ացանք", 5, 65, 1),
    Among::new("ացրինք", 6, -1, 1),
    Among::new("ացինք", 5, -1, 1),
    Among::new("եցինք", 5, -1, 1),
    Among::new("վեցինք", 6, 69, 1),
];

const A_2: &[Among] = &[
    Among::new("որդ", 3, -1, 1),
    Among::new("ույթ", 4, -1, 1),
    Among::new("ուհի", 4, -1, 1),
    Among::new("ցի", 2, -1, 1),
    Among::new("իլ", 2, -1, 1),
    Among::new("ակ", 2, -1, 1),
    Among::new("յակ", 3, 5, 1),
    Among::new("անակ", 4, 5, 1),
    Among::new("իկ", 2, -1, 1),
    Among::new("ուկ", 3, -1, 1),
    Among::new("ան", 2, -1, 1),
    Among::new("պան", 3, 10, 1),
    Among::new("ստան", 4, 10, 1),
    Among::new("արան", 4, 10, 1),
    Among::new("եղէն", 4, -1, 1),
    Among::new("յուն", 4, -1, 1),
    Among::new("ություն", 7, 15, 1),
    Among::new("ածո", 3, -1, 1),
    Among::new("իչ", 2, -1, 1),
    Among::new("ուս", 3, -1, 1),
    Among::new("ուստ", 4, -1, 1),
    Among::new("գար", 3, -1, 1),
    Among::new("վոր", 3, -1, 1),
    Among::new("ավոր", 4, 22, 1),
    Among::new("ոց", 2, -1, 1),
    Among::new("անօց", 4, -1, 1),
    Among::new("ու", 2, -1, 1),
    Among::new("ք", 1, -1, 1),
    Among::new("չեք", 3, 27, 1),
    Among::new("իք", 2, 27, 1),
    Among::new("ալիք", 4, 29, 1),
    Among::new("անիք", 4, 29, 1),
    Among::new("վածք", 4, 27, 1),
    Among::new("ույք", 4, 27, 1),
    Among::new("ենք", 3, 27, 1),
    Among::new("ոնք", 3, 27, 1),
    Among::new("ունք", 4, 27, 1),
    Among::new("մունք", 5, 36, 1),
    Among::new("իչք", 3, 27, 1),
    Among::new("արք", 3, 27, 1),
];

const A_3: &[Among] = &[
    Among::new("սա", 2, -1, 1),
    Among::new("վա", 2, -1, 1),
    Among::new("ամբ", 3, -1, 1),
    Among::new("դ", 1, -1, 1),
    Among::new("անդ", 3, 3, 1),
    Among::new("ությանդ", 7, 4, 1),
    Among::new("վանդ", 4, 4, 1),
    Among::new("ոջդ", 3, 3, 1),
    Among::new("երդ", 3, 3, 1),
    Among::new("ներդ", 4, 8, 1),
    Among::new("ուդ", 3, 3, 1),
    Among::new("ը", 1, -1, 1),
    Among::new("անը", 3, 11, 1),
    Among::new("ությանը", 7, 12, 1),
    Among::new("վանը", 4, 12, 1),
    Among::new("ոջը", 3, 11, 1),
    Among::new("երը", 3, 11, 1),
    Among::new("ները", 4, 16, 1),
    Among::new("ի", 1, -1, 1),
    Among::new("վի", 2, 18, 1),
    Among::new("երի", 3, 18, 1),
    Among::new("ների", 4, 20, 1),
    Among::new("անում", 5, -1, 1),
    Among::new("երում", 5, -1, 1),
    Among::new("ներում", 6, 23, 1),
    Among::new("ն", 1, -1, 1),
    Among::new("ան", 2, 25, 1),
    Among::new("ության", 6, 26, 1),
    Among::new("վան", 3, 26, 1),
    Among::new("ին", 2, 25, 1),
    Among::new("երին", 4, 29, 1),
    Among::new("ներին", 5, 30, 1),
    Among::new("ությանն", 7, 25, 1),
    Among::new("երն", 3, 25, 1),
    Among::new("ներն", 4, 33, 1),
    Among::new("ուն", 3, 25, 1),
    Among::new("ոջ", 2, -1, 1),
    Among::new("ությանս", 7, -1, 1),
    Among::new("վանս", 4, -1, 1),
    Among::new("ոջս", 3, -1, 1),
    Among::new("ով", 2, -1, 1),
    Among::new("անով", 4, 40, 1),
    Among::new("վով", 3, 40, 1),
    Among::new("երով", 4, 40, 1),
    Among::new("ներով", 5, 43, 1),
    Among::new("եր", 2, -1, 1),
    Among::new("ներ", 3, 45, 1),
    Among::new("ց", 1, -1, 1),
    Among::new("ից", 2, 47, 1),
    Among::new("վանից", 5, 48, 1),
    Among::new("ոջից", 4, 48, 1),
    Among::new("վից", 3, 48, 1),
    Among::new("երից", 4, 48, 1),
    Among::new("ներից", 5, 52, 1),
    Among::new("ցից", 3, 48, 1),
    Among::new("ոց", 2, 47, 1),
    Among::new("ուց", 3, 47, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut I_pV: isize;
    let mut I_p2: isize;
    let mut v_1: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    'lab0_1: {
        I_pV = m.limit;
        I_p2 = m.limit;
        v_1 = m.cursor;
        'lab1_2: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_2;
            }
            m.cursor += 1;
            I_pV = m.cursor;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_2;
            }
            m.cursor += 1;
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_2;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_2;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_1;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    if m.cursor < I_pV {
        return Ok(false);
    }
    v_3 = m.limit_backward;
    m.limit_backward = I_pV;
    v_4 = m.limit - m.cursor;
    'lab0_3: {
        m.ket = m.cursor;
        if m.find_among_b(A_3)? == 0 {
            break 'lab0_3;
        }
        m.bra = m.cursor;
        if I_p2 > m.cursor {
            break 'lab0_3;
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_4;
    v_5 = m.limit - m.cursor;
    'lab0_4: {
        m.ket = m.cursor;
        if m.find_among_b(A_1)? == 0 {
            break 'lab0_4;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_5;
    v_6 = m.limit - m.cursor;
    'lab0_5: {
        m.ket = m.cursor;
        if m.find_among_b(A_0)? == 0 {
            break 'lab0_5;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_6;
    v_7 = m.limit - m.cursor;
    'lab0_6: {
        m.ket = m.cursor;
        if m.find_among_b(A_2)? == 0 {
            break 'lab0_6;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_7;
    m.limit_backward = v_3;
    m.cursor = m.limit_backward;
    return Ok(true);
}
