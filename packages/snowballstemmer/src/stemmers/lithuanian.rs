//! Translated from `lithuanian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(
    0x2208222000000000000000000000000,
    &['ą', 'ė', 'ę', 'į', 'ū', 'ų'],
);

const A_0: &[Among] = &[
    Among::new("a", 1, -1, -1),
    Among::new("ia", 2, 0, -1),
    Among::new("osna", 4, 0, -1),
    Among::new("iosna", 5, 2, -1),
    Among::new("uosna", 5, 2, -1),
    Among::new("iuosna", 6, 4, -1),
    Among::new("ysna", 4, 0, -1),
    Among::new("ėsna", 4, 0, -1),
    Among::new("e", 1, -1, -1),
    Among::new("ie", 2, 8, -1),
    Among::new("enie", 4, 9, -1),
    Among::new("oje", 3, 8, -1),
    Among::new("ioje", 4, 11, -1),
    Among::new("uje", 3, 8, -1),
    Among::new("iuje", 4, 13, -1),
    Among::new("yje", 3, 8, -1),
    Among::new("enyje", 5, 15, -1),
    Among::new("ėje", 3, 8, -1),
    Among::new("ame", 3, 8, -1),
    Among::new("iame", 4, 18, -1),
    Among::new("sime", 4, 8, -1),
    Among::new("ome", 3, 8, -1),
    Among::new("ėme", 3, 8, -1),
    Among::new("tumėme", 6, 22, -1),
    Among::new("ose", 3, 8, -1),
    Among::new("iose", 4, 24, -1),
    Among::new("uose", 4, 24, -1),
    Among::new("iuose", 5, 26, -1),
    Among::new("yse", 3, 8, -1),
    Among::new("enyse", 5, 28, -1),
    Among::new("ėse", 3, 8, -1),
    Among::new("ate", 3, 8, -1),
    Among::new("iate", 4, 31, -1),
    Among::new("ite", 3, 8, -1),
    Among::new("kite", 4, 33, -1),
    Among::new("site", 4, 33, -1),
    Among::new("ote", 3, 8, -1),
    Among::new("tute", 4, 8, -1),
    Among::new("ėte", 3, 8, -1),
    Among::new("tumėte", 6, 38, -1),
    Among::new("i", 1, -1, -1),
    Among::new("ai", 2, 40, -1),
    Among::new("iai", 3, 41, -1),
    Among::new("ei", 2, 40, -1),
    Among::new("tumei", 5, 43, -1),
    Among::new("ki", 2, 40, -1),
    Among::new("imi", 3, 40, -1),
    Among::new("umi", 3, 40, -1),
    Among::new("iumi", 4, 47, -1),
    Among::new("si", 2, 40, -1),
    Among::new("asi", 3, 49, -1),
    Among::new("iasi", 4, 50, -1),
    Among::new("esi", 3, 49, -1),
    Among::new("iesi", 4, 52, -1),
    Among::new("siesi", 5, 53, -1),
    Among::new("isi", 3, 49, -1),
    Among::new("aisi", 4, 55, -1),
    Among::new("eisi", 4, 55, -1),
    Among::new("tumeisi", 7, 57, -1),
    Among::new("uisi", 4, 55, -1),
    Among::new("osi", 3, 49, -1),
    Among::new("ėjosi", 5, 60, -1),
    Among::new("uosi", 4, 60, -1),
    Among::new("iuosi", 5, 62, -1),
    Among::new("siuosi", 6, 63, -1),
    Among::new("usi", 3, 49, -1),
    Among::new("ausi", 4, 65, -1),
    Among::new("čiausi", 6, 66, -1),
    Among::new("ąsi", 3, 49, -1),
    Among::new("ėsi", 3, 49, -1),
    Among::new("ųsi", 3, 49, -1),
    Among::new("tųsi", 4, 70, -1),
    Among::new("ti", 2, 40, -1),
    Among::new("enti", 4, 72, -1),
    Among::new("inti", 4, 72, -1),
    Among::new("oti", 3, 72, -1),
    Among::new("ioti", 4, 75, -1),
    Among::new("uoti", 4, 75, -1),
    Among::new("iuoti", 5, 77, -1),
    Among::new("auti", 4, 72, -1),
    Among::new("iauti", 5, 79, -1),
    Among::new("yti", 3, 72, -1),
    Among::new("ėti", 3, 72, -1),
    Among::new("telėti", 6, 82, -1),
    Among::new("inėti", 5, 82, -1),
    Among::new("terėti", 6, 82, -1),
    Among::new("ui", 2, 40, -1),
    Among::new("iui", 3, 86, -1),
    Among::new("eniui", 5, 87, -1),
    Among::new("oj", 2, -1, -1),
    Among::new("ėj", 2, -1, -1),
    Among::new("k", 1, -1, -1),
    Among::new("am", 2, -1, -1),
    Among::new("iam", 3, 92, -1),
    Among::new("iem", 3, -1, -1),
    Among::new("im", 2, -1, -1),
    Among::new("sim", 3, 95, -1),
    Among::new("om", 2, -1, -1),
    Among::new("tum", 3, -1, -1),
    Among::new("ėm", 2, -1, -1),
    Among::new("tumėm", 5, 99, -1),
    Among::new("an", 2, -1, -1),
    Among::new("on", 2, -1, -1),
    Among::new("ion", 3, 102, -1),
    Among::new("un", 2, -1, -1),
    Among::new("iun", 3, 104, -1),
    Among::new("ėn", 2, -1, -1),
    Among::new("o", 1, -1, -1),
    Among::new("io", 2, 107, -1),
    Among::new("enio", 4, 108, -1),
    Among::new("ėjo", 3, 107, -1),
    Among::new("uo", 2, 107, -1),
    Among::new("s", 1, -1, -1),
    Among::new("as", 2, 112, -1),
    Among::new("ias", 3, 113, -1),
    Among::new("es", 2, 112, -1),
    Among::new("ies", 3, 115, -1),
    Among::new("is", 2, 112, -1),
    Among::new("ais", 3, 117, -1),
    Among::new("iais", 4, 118, -1),
    Among::new("tumeis", 6, 117, -1),
    Among::new("imis", 4, 117, -1),
    Among::new("enimis", 6, 121, -1),
    Among::new("omis", 4, 117, -1),
    Among::new("iomis", 5, 123, -1),
    Among::new("umis", 4, 117, -1),
    Among::new("ėmis", 4, 117, -1),
    Among::new("enis", 4, 117, -1),
    Among::new("asis", 4, 117, -1),
    Among::new("ysis", 4, 117, -1),
    Among::new("ams", 3, 112, -1),
    Among::new("iams", 4, 130, -1),
    Among::new("iems", 4, 112, -1),
    Among::new("ims", 3, 112, -1),
    Among::new("enims", 5, 133, -1),
    Among::new("oms", 3, 112, -1),
    Among::new("ioms", 4, 135, -1),
    Among::new("ums", 3, 112, -1),
    Among::new("ėms", 3, 112, -1),
    Among::new("ens", 3, 112, -1),
    Among::new("os", 2, 112, -1),
    Among::new("ios", 3, 140, -1),
    Among::new("uos", 3, 140, -1),
    Among::new("iuos", 4, 142, -1),
    Among::new("us", 2, 112, -1),
    Among::new("aus", 3, 144, -1),
    Among::new("iaus", 4, 145, -1),
    Among::new("ius", 3, 144, -1),
    Among::new("ys", 2, 112, -1),
    Among::new("enys", 4, 148, -1),
    Among::new("ąs", 2, 112, -1),
    Among::new("iąs", 3, 150, -1),
    Among::new("ės", 2, 112, -1),
    Among::new("amės", 4, 152, -1),
    Among::new("iamės", 5, 153, -1),
    Among::new("imės", 4, 152, -1),
    Among::new("kimės", 5, 155, -1),
    Among::new("simės", 5, 155, -1),
    Among::new("omės", 4, 152, -1),
    Among::new("ėmės", 4, 152, -1),
    Among::new("tumėmės", 7, 159, -1),
    Among::new("atės", 4, 152, -1),
    Among::new("iatės", 5, 161, -1),
    Among::new("sitės", 5, 152, -1),
    Among::new("otės", 4, 152, -1),
    Among::new("ėtės", 4, 152, -1),
    Among::new("tumėtės", 7, 165, -1),
    Among::new("įs", 2, 112, -1),
    Among::new("ūs", 2, 112, -1),
    Among::new("tųs", 3, 112, -1),
    Among::new("at", 2, -1, -1),
    Among::new("iat", 3, 170, -1),
    Among::new("it", 2, -1, -1),
    Among::new("sit", 3, 172, -1),
    Among::new("ot", 2, -1, -1),
    Among::new("ėt", 2, -1, -1),
    Among::new("tumėt", 5, 175, -1),
    Among::new("u", 1, -1, -1),
    Among::new("au", 2, 177, -1),
    Among::new("iau", 3, 178, -1),
    Among::new("čiau", 4, 179, -1),
    Among::new("iu", 2, 177, -1),
    Among::new("eniu", 4, 181, -1),
    Among::new("siu", 3, 181, -1),
    Among::new("y", 1, -1, -1),
    Among::new("ą", 1, -1, -1),
    Among::new("ią", 2, 185, -1),
    Among::new("ė", 1, -1, -1),
    Among::new("ę", 1, -1, -1),
    Among::new("į", 1, -1, -1),
    Among::new("enį", 3, 189, -1),
    Among::new("ų", 1, -1, -1),
    Among::new("ių", 2, 191, -1),
];

const A_1: &[Among] = &[
    Among::new("ing", 3, -1, -1),
    Among::new("aj", 2, -1, -1),
    Among::new("iaj", 3, 1, -1),
    Among::new("iej", 3, -1, -1),
    Among::new("oj", 2, -1, -1),
    Among::new("ioj", 3, 4, -1),
    Among::new("uoj", 3, 4, -1),
    Among::new("iuoj", 4, 6, -1),
    Among::new("auj", 3, -1, -1),
    Among::new("ąj", 2, -1, -1),
    Among::new("iąj", 3, 9, -1),
    Among::new("ėj", 2, -1, -1),
    Among::new("ųj", 2, -1, -1),
    Among::new("iųj", 3, 12, -1),
    Among::new("ok", 2, -1, -1),
    Among::new("iok", 3, 14, -1),
    Among::new("iuk", 3, -1, -1),
    Among::new("uliuk", 5, 16, -1),
    Among::new("učiuk", 5, 16, -1),
    Among::new("išk", 3, -1, -1),
    Among::new("iul", 3, -1, -1),
    Among::new("yl", 2, -1, -1),
    Among::new("ėl", 2, -1, -1),
    Among::new("am", 2, -1, -1),
    Among::new("dam", 3, 23, -1),
    Among::new("jam", 3, 23, -1),
    Among::new("zgan", 4, -1, -1),
    Among::new("ain", 3, -1, -1),
    Among::new("esn", 3, -1, -1),
    Among::new("op", 2, -1, -1),
    Among::new("iop", 3, 29, -1),
    Among::new("ias", 3, -1, -1),
    Among::new("ies", 3, -1, -1),
    Among::new("ais", 3, -1, -1),
    Among::new("iais", 4, 33, -1),
    Among::new("os", 2, -1, -1),
    Among::new("ios", 3, 35, -1),
    Among::new("uos", 3, 35, -1),
    Among::new("iuos", 4, 37, -1),
    Among::new("aus", 3, -1, -1),
    Among::new("iaus", 4, 39, -1),
    Among::new("ąs", 2, -1, -1),
    Among::new("iąs", 3, 41, -1),
    Among::new("ęs", 2, -1, -1),
    Among::new("utėait", 6, -1, -1),
    Among::new("ant", 3, -1, -1),
    Among::new("iant", 4, 45, -1),
    Among::new("siant", 5, 46, -1),
    Among::new("int", 3, -1, -1),
    Among::new("ot", 2, -1, -1),
    Among::new("uot", 3, 49, -1),
    Among::new("iuot", 4, 50, -1),
    Among::new("yt", 2, -1, -1),
    Among::new("ėt", 2, -1, -1),
    Among::new("ykšt", 4, -1, -1),
    Among::new("iau", 3, -1, -1),
    Among::new("dav", 3, -1, -1),
    Among::new("sv", 2, -1, -1),
    Among::new("šv", 2, -1, -1),
    Among::new("ykšč", 4, -1, -1),
    Among::new("ę", 1, -1, -1),
    Among::new("ėję", 3, 60, -1),
];

const A_2: &[Among] = &[
    Among::new("ojime", 5, -1, 7),
    Among::new("ėjime", 5, -1, 3),
    Among::new("avime", 5, -1, 6),
    Among::new("okate", 5, -1, 8),
    Among::new("aite", 4, -1, 1),
    Among::new("uote", 4, -1, 2),
    Among::new("asius", 5, -1, 5),
    Among::new("okatės", 6, -1, 8),
    Among::new("aitės", 5, -1, 1),
    Among::new("uotės", 5, -1, 2),
    Among::new("esiu", 4, -1, 4),
];

const AS_2: &[&str] = &[
    "aitė", "uotė", "ėjimas", "esys", "asys", "avimas", "ojimas", "okatė",
];

const A_3: &[Among] = &[Among::new("č", 1, -1, 1), Among::new("dž", 2, -1, 2)];

const AS_3: &[&str] = &["t", "d"];

fn r_fix_chdz(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_3)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    m.slice_from(pick(AS_3, among_var - 1)?)?;
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut I_p1: isize;
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut among_var: isize;
    let mut v_4: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    I_p1 = m.limit;
    v_1 = m.cursor;
    'lab0_1: {
        v_2 = m.cursor;
        'lab1_2: {
            if m.cursor == m.limit || m.char_at(m.cursor)? != 'a' {
                m.cursor = v_2;
                break 'lab1_2;
            }
            m.cursor += 1;
            if m.len() < 7 {
                m.cursor = v_2;
                break 'lab1_2;
            }
        }
        if !m.go_out_grouping(&G_V)? {
            break 'lab0_1;
        }
        m.cursor += 1;
        if !m.go_in_grouping(&G_V)? {
            break 'lab0_1;
        }
        m.cursor += 1;
        I_p1 = m.cursor;
    }
    m.cursor = v_1;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_3 = m.limit - m.cursor;
    'lab0_3: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_3;
        }
        m.bra = m.cursor;
        m.slice_from(pick(AS_2, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_3;
    v_4 = m.limit - m.cursor;
    'lab0_4: {
        if m.cursor < I_p1 {
            break 'lab0_4;
        }
        v_6 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        if m.find_among_b(A_0)? == 0 {
            m.limit_backward = v_6;
            break 'lab0_4;
        }
        m.bra = m.cursor;
        m.limit_backward = v_6;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_4;
    v_7 = m.limit - m.cursor;
    r_fix_chdz(m)?;
    m.cursor = m.limit - v_7;
    v_8 = m.limit - m.cursor;
    'lab0_5: {
        'repeat6: loop {
            v_9 = m.limit - m.cursor;
            'lab1_7: {
                if m.cursor < I_p1 {
                    break 'lab1_7;
                }
                v_11 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                if m.find_among_b(A_1)? == 0 {
                    m.limit_backward = v_11;
                    break 'lab1_7;
                }
                m.bra = m.cursor;
                m.limit_backward = v_11;
                m.slice_from("")?;
                continue 'repeat6;
            }
            m.cursor = m.limit - v_9;
            break 'repeat6;
        }
    }
    m.cursor = m.limit - v_8;
    v_12 = m.limit - m.cursor;
    r_fix_chdz(m)?;
    m.cursor = m.limit - v_12;
    v_13 = m.limit - m.cursor;
    'lab0_8: {
        m.ket = m.cursor;
        if !m.eq_s_b("gd")? {
            break 'lab0_8;
        }
        m.bra = m.cursor;
        m.slice_from("g")?;
    }
    m.cursor = m.limit - v_13;
    m.ket = m.cursor;
    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != '\'' {
        return Ok(false);
    }
    m.cursor -= 1;
    m.bra = m.cursor;
    m.slice_from("")?;
    m.cursor = m.limit_backward;
    return Ok(true);
}
