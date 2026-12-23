//! Translated from `basque_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x208222000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("idea", 4, -1, 1),
    Among::new("bidea", 5, 0, 1),
    Among::new("kidea", 5, 0, 1),
    Among::new("pidea", 5, 0, 1),
    Among::new("kundea", 6, -1, 1),
    Among::new("galea", 5, -1, 1),
    Among::new("tailea", 6, -1, 1),
    Among::new("tzailea", 7, -1, 1),
    Among::new("gunea", 5, -1, 1),
    Among::new("kunea", 5, -1, 1),
    Among::new("tzaga", 5, -1, 1),
    Among::new("gaia", 4, -1, 1),
    Among::new("aldia", 5, -1, 1),
    Among::new("taldia", 6, 12, 1),
    Among::new("karia", 5, -1, 1),
    Among::new("garria", 6, -1, 2),
    Among::new("karria", 6, -1, 1),
    Among::new("ka", 2, -1, 1),
    Among::new("tzaka", 5, 17, 1),
    Among::new("la", 2, -1, 1),
    Among::new("mena", 4, -1, 1),
    Among::new("pena", 4, -1, 1),
    Among::new("kina", 4, -1, 1),
    Among::new("ezina", 5, -1, 1),
    Among::new("tezina", 6, 23, 1),
    Among::new("kuna", 4, -1, 1),
    Among::new("tuna", 4, -1, 1),
    Among::new("kizuna", 6, -1, 1),
    Among::new("era", 3, -1, 1),
    Among::new("bera", 4, 28, 1),
    Among::new("arabera", 7, 29, -1),
    Among::new("kera", 4, 28, 1),
    Among::new("pera", 4, 28, 1),
    Among::new("orra", 4, -1, 1),
    Among::new("korra", 5, 33, 1),
    Among::new("dura", 4, -1, 1),
    Among::new("gura", 4, -1, 1),
    Among::new("kura", 4, -1, 1),
    Among::new("tura", 4, -1, 1),
    Among::new("eta", 3, -1, 1),
    Among::new("keta", 4, 39, 1),
    Among::new("gailua", 6, -1, 1),
    Among::new("eza", 3, -1, 1),
    Among::new("erreza", 6, 42, 1),
    Among::new("tza", 3, -1, 2),
    Among::new("gaitza", 6, 44, 1),
    Among::new("kaitza", 6, 44, 1),
    Among::new("kuntza", 6, 44, 1),
    Among::new("ide", 3, -1, 1),
    Among::new("bide", 4, 48, 1),
    Among::new("kide", 4, 48, 1),
    Among::new("pide", 4, 48, 1),
    Among::new("kunde", 5, -1, 1),
    Among::new("tzake", 5, -1, 1),
    Among::new("tzeke", 5, -1, 1),
    Among::new("le", 2, -1, 1),
    Among::new("gale", 4, 55, 1),
    Among::new("taile", 5, 55, 1),
    Among::new("tzaile", 6, 55, 1),
    Among::new("gune", 4, -1, 1),
    Among::new("kune", 4, -1, 1),
    Among::new("tze", 3, -1, 1),
    Among::new("atze", 4, 61, 1),
    Among::new("gai", 3, -1, 1),
    Among::new("aldi", 4, -1, 1),
    Among::new("taldi", 5, 64, 1),
    Among::new("ki", 2, -1, 1),
    Among::new("ari", 3, -1, 1),
    Among::new("kari", 4, 67, 1),
    Among::new("lari", 4, 67, 1),
    Among::new("tari", 4, 67, 1),
    Among::new("etari", 5, 70, 1),
    Among::new("garri", 5, -1, 2),
    Among::new("karri", 5, -1, 1),
    Among::new("arazi", 5, -1, 1),
    Among::new("tarazi", 6, 74, 1),
    Among::new("an", 2, -1, 1),
    Among::new("ean", 3, 76, 1),
    Among::new("rean", 4, 77, 1),
    Among::new("kan", 3, 76, 1),
    Among::new("etan", 4, 76, 1),
    Among::new("atseden", 7, -1, -1),
    Among::new("men", 3, -1, 1),
    Among::new("pen", 3, -1, 1),
    Among::new("kin", 3, -1, 1),
    Among::new("rekin", 5, 84, 1),
    Among::new("ezin", 4, -1, 1),
    Among::new("tezin", 5, 86, 1),
    Among::new("tun", 3, -1, 1),
    Among::new("kizun", 5, -1, 1),
    Among::new("go", 2, -1, 1),
    Among::new("ago", 3, 90, 1),
    Among::new("tio", 3, -1, 1),
    Among::new("dako", 4, -1, 1),
    Among::new("or", 2, -1, 1),
    Among::new("kor", 3, 94, 1),
    Among::new("tzat", 4, -1, 1),
    Among::new("du", 2, -1, 1),
    Among::new("gailu", 5, -1, 1),
    Among::new("tu", 2, -1, 1),
    Among::new("atu", 3, 99, 1),
    Among::new("aldatu", 6, 100, 1),
    Among::new("tatu", 4, 100, 1),
    Among::new("baditu", 6, 99, -1),
    Among::new("ez", 2, -1, 1),
    Among::new("errez", 5, 104, 1),
    Among::new("tzez", 4, 104, 1),
    Among::new("gaitz", 5, -1, 1),
    Among::new("kaitz", 5, -1, 1),
];

const A_1: &[Among] = &[
    Among::new("ada", 3, -1, 1),
    Among::new("kada", 4, 0, 1),
    Among::new("anda", 4, -1, 1),
    Among::new("denda", 5, -1, 1),
    Among::new("gabea", 5, -1, 1),
    Among::new("kabea", 5, -1, 1),
    Among::new("aldea", 5, -1, 1),
    Among::new("kaldea", 6, 6, 1),
    Among::new("taldea", 6, 6, 1),
    Among::new("ordea", 5, -1, 1),
    Among::new("zalea", 5, -1, 1),
    Among::new("tzalea", 6, 10, 1),
    Among::new("gilea", 5, -1, 1),
    Among::new("emea", 4, -1, 1),
    Among::new("kumea", 5, -1, 1),
    Among::new("nea", 3, -1, 1),
    Among::new("enea", 4, 15, 1),
    Among::new("zionea", 6, 15, 1),
    Among::new("unea", 4, 15, 1),
    Among::new("gunea", 5, 18, 1),
    Among::new("pea", 3, -1, 1),
    Among::new("aurrea", 6, -1, 1),
    Among::new("tea", 3, -1, 1),
    Among::new("kotea", 5, 22, 1),
    Among::new("artea", 5, 22, 1),
    Among::new("ostea", 5, 22, 1),
    Among::new("etxea", 5, -1, 1),
    Among::new("ga", 2, -1, 1),
    Among::new("anga", 4, 27, 1),
    Among::new("gaia", 4, -1, 1),
    Among::new("aldia", 5, -1, 1),
    Among::new("taldia", 6, 30, 1),
    Among::new("handia", 6, -1, 1),
    Among::new("mendia", 6, -1, 1),
    Among::new("geia", 4, -1, 1),
    Among::new("egia", 4, -1, 1),
    Among::new("degia", 5, 35, 1),
    Among::new("tegia", 5, 35, 1),
    Among::new("nahia", 5, -1, 1),
    Among::new("ohia", 4, -1, 1),
    Among::new("kia", 3, -1, 1),
    Among::new("tokia", 5, 40, 1),
    Among::new("oia", 3, -1, 1),
    Among::new("koia", 4, 42, 1),
    Among::new("aria", 4, -1, 1),
    Among::new("karia", 5, 44, 1),
    Among::new("laria", 5, 44, 1),
    Among::new("taria", 5, 44, 1),
    Among::new("eria", 4, -1, 1),
    Among::new("keria", 5, 48, 1),
    Among::new("teria", 5, 48, 1),
    Among::new("garria", 6, -1, 2),
    Among::new("larria", 6, -1, 1),
    Among::new("kirria", 6, -1, 1),
    Among::new("duria", 5, -1, 1),
    Among::new("asia", 4, -1, 1),
    Among::new("tia", 3, -1, 1),
    Among::new("ezia", 4, -1, 1),
    Among::new("bizia", 5, -1, 1),
    Among::new("ontzia", 6, -1, 1),
    Among::new("ka", 2, -1, 1),
    Among::new("joka", 4, 60, 3),
    Among::new("aurka", 5, 60, -1),
    Among::new("ska", 3, 60, 1),
    Among::new("xka", 3, 60, 1),
    Among::new("zka", 3, 60, 1),
    Among::new("gibela", 6, -1, 1),
    Among::new("gela", 4, -1, 1),
    Among::new("kaila", 5, -1, 1),
    Among::new("skila", 5, -1, 1),
    Among::new("tila", 4, -1, 1),
    Among::new("ola", 3, -1, 1),
    Among::new("na", 2, -1, 1),
    Among::new("kana", 4, 72, 1),
    Among::new("ena", 3, 72, 1),
    Among::new("garrena", 7, 74, 1),
    Among::new("gerrena", 7, 74, 1),
    Among::new("urrena", 6, 74, 1),
    Among::new("zaina", 5, 72, 1),
    Among::new("tzaina", 6, 78, 1),
    Among::new("kina", 4, 72, 1),
    Among::new("mina", 4, 72, 1),
    Among::new("garna", 5, 72, 1),
    Among::new("una", 3, 72, 1),
    Among::new("duna", 4, 83, 1),
    Among::new("asuna", 5, 83, 1),
    Among::new("tasuna", 6, 85, 1),
    Among::new("ondoa", 5, -1, 1),
    Among::new("kondoa", 6, 87, 1),
    Among::new("ngoa", 4, -1, 1),
    Among::new("zioa", 4, -1, 1),
    Among::new("koa", 3, -1, 1),
    Among::new("takoa", 5, 91, 1),
    Among::new("zkoa", 4, 91, 1),
    Among::new("noa", 3, -1, 1),
    Among::new("zinoa", 5, 94, 1),
    Among::new("aroa", 4, -1, 1),
    Among::new("taroa", 5, 96, 1),
    Among::new("zaroa", 5, 96, 1),
    Among::new("eroa", 4, -1, 1),
    Among::new("oroa", 4, -1, 1),
    Among::new("osoa", 4, -1, 1),
    Among::new("toa", 3, -1, 1),
    Among::new("ttoa", 4, 102, 1),
    Among::new("ztoa", 4, 102, 1),
    Among::new("txoa", 4, -1, 1),
    Among::new("tzoa", 4, -1, 1),
    Among::new("ñoa", 3, -1, 1),
    Among::new("ra", 2, -1, 1),
    Among::new("ara", 3, 108, 1),
    Among::new("dara", 4, 109, 1),
    Among::new("liara", 5, 109, 1),
    Among::new("tiara", 5, 109, 1),
    Among::new("tara", 4, 109, 1),
    Among::new("etara", 5, 113, 1),
    Among::new("tzara", 5, 109, 1),
    Among::new("bera", 4, 108, 1),
    Among::new("kera", 4, 108, 1),
    Among::new("pera", 4, 108, 1),
    Among::new("ora", 3, 108, 2),
    Among::new("tzarra", 6, 108, 1),
    Among::new("korra", 5, 108, 1),
    Among::new("tra", 3, 108, 1),
    Among::new("sa", 2, -1, 1),
    Among::new("osa", 3, 123, 1),
    Among::new("ta", 2, -1, 1),
    Among::new("eta", 3, 125, 1),
    Among::new("keta", 4, 126, 1),
    Among::new("sta", 3, 125, 1),
    Among::new("dua", 3, -1, 1),
    Among::new("mendua", 6, 129, 1),
    Among::new("ordua", 5, 129, 1),
    Among::new("lekua", 5, -1, 1),
    Among::new("burua", 5, -1, 1),
    Among::new("durua", 5, -1, 1),
    Among::new("tsua", 4, -1, 1),
    Among::new("tua", 3, -1, 1),
    Among::new("mentua", 6, 136, 1),
    Among::new("estua", 5, 136, 1),
    Among::new("txua", 4, -1, 1),
    Among::new("zua", 3, -1, 1),
    Among::new("tzua", 4, 140, 1),
    Among::new("za", 2, -1, 1),
    Among::new("eza", 3, 142, 1),
    Among::new("eroza", 5, 142, 1),
    Among::new("tza", 3, 142, 2),
    Among::new("koitza", 6, 145, 1),
    Among::new("antza", 5, 145, 1),
    Among::new("gintza", 6, 145, 1),
    Among::new("kintza", 6, 145, 1),
    Among::new("kuntza", 6, 145, 1),
    Among::new("gabe", 4, -1, 1),
    Among::new("kabe", 4, -1, 1),
    Among::new("kide", 4, -1, 1),
    Among::new("alde", 4, -1, 1),
    Among::new("kalde", 5, 154, 1),
    Among::new("talde", 5, 154, 1),
    Among::new("orde", 4, -1, 1),
    Among::new("ge", 2, -1, 1),
    Among::new("zale", 4, -1, 1),
    Among::new("tzale", 5, 159, 1),
    Among::new("gile", 4, -1, 1),
    Among::new("eme", 3, -1, 1),
    Among::new("kume", 4, -1, 1),
    Among::new("ne", 2, -1, 1),
    Among::new("zione", 5, 164, 1),
    Among::new("une", 3, 164, 1),
    Among::new("gune", 4, 166, 1),
    Among::new("pe", 2, -1, 1),
    Among::new("aurre", 5, -1, 1),
    Among::new("te", 2, -1, 1),
    Among::new("kote", 4, 170, 1),
    Among::new("arte", 4, 170, 1),
    Among::new("oste", 4, 170, 1),
    Among::new("etxe", 4, -1, 1),
    Among::new("gai", 3, -1, 1),
    Among::new("di", 2, -1, 1),
    Among::new("aldi", 4, 176, 1),
    Among::new("taldi", 5, 177, 1),
    Among::new("geldi", 5, 176, -1),
    Among::new("handi", 5, 176, 1),
    Among::new("mendi", 5, 176, 1),
    Among::new("gei", 3, -1, 1),
    Among::new("egi", 3, -1, 1),
    Among::new("degi", 4, 183, 1),
    Among::new("tegi", 4, 183, 1),
    Among::new("nahi", 4, -1, 1),
    Among::new("ohi", 3, -1, 1),
    Among::new("ki", 2, -1, 1),
    Among::new("toki", 4, 188, 1),
    Among::new("oi", 2, -1, 1),
    Among::new("goi", 3, 190, 1),
    Among::new("koi", 3, 190, 1),
    Among::new("ari", 3, -1, 1),
    Among::new("kari", 4, 193, 1),
    Among::new("lari", 4, 193, 1),
    Among::new("tari", 4, 193, 1),
    Among::new("garri", 5, -1, 2),
    Among::new("larri", 5, -1, 1),
    Among::new("kirri", 5, -1, 1),
    Among::new("duri", 4, -1, 1),
    Among::new("asi", 3, -1, 1),
    Among::new("ti", 2, -1, 1),
    Among::new("ontzi", 5, -1, 1),
    Among::new("ñi", 2, -1, 1),
    Among::new("ak", 2, -1, 1),
    Among::new("ek", 2, -1, 1),
    Among::new("tarik", 5, -1, 1),
    Among::new("gibel", 5, -1, 1),
    Among::new("ail", 3, -1, 1),
    Among::new("kail", 4, 209, 1),
    Among::new("kan", 3, -1, 1),
    Among::new("tan", 3, -1, 1),
    Among::new("etan", 4, 212, 1),
    Among::new("en", 2, -1, 4),
    Among::new("ren", 3, 214, 2),
    Among::new("garren", 6, 215, 1),
    Among::new("gerren", 6, 215, 1),
    Among::new("urren", 5, 215, 1),
    Among::new("ten", 3, 214, 4),
    Among::new("tzen", 4, 214, 4),
    Among::new("zain", 4, -1, 1),
    Among::new("tzain", 5, 221, 1),
    Among::new("kin", 3, -1, 1),
    Among::new("min", 3, -1, 1),
    Among::new("dun", 3, -1, 1),
    Among::new("asun", 4, -1, 1),
    Among::new("tasun", 5, 226, 1),
    Among::new("aizun", 5, -1, 1),
    Among::new("ondo", 4, -1, 1),
    Among::new("kondo", 5, 229, 1),
    Among::new("go", 2, -1, 1),
    Among::new("ngo", 3, 231, 1),
    Among::new("zio", 3, -1, 1),
    Among::new("ko", 2, -1, 1),
    Among::new("trako", 5, 234, 5),
    Among::new("tako", 4, 234, 1),
    Among::new("etako", 5, 236, 1),
    Among::new("eko", 3, 234, 1),
    Among::new("tariko", 6, 234, 1),
    Among::new("sko", 3, 234, 1),
    Among::new("tuko", 4, 234, 1),
    Among::new("minutuko", 8, 241, 6),
    Among::new("zko", 3, 234, 1),
    Among::new("no", 2, -1, 1),
    Among::new("zino", 4, 244, 1),
    Among::new("ro", 2, -1, 1),
    Among::new("aro", 3, 246, 1),
    Among::new("igaro", 5, 247, -1),
    Among::new("taro", 4, 247, 1),
    Among::new("zaro", 4, 247, 1),
    Among::new("ero", 3, 246, 1),
    Among::new("giro", 4, 246, 1),
    Among::new("oro", 3, 246, 1),
    Among::new("oso", 3, -1, 1),
    Among::new("to", 2, -1, 1),
    Among::new("tto", 3, 255, 1),
    Among::new("zto", 3, 255, 1),
    Among::new("txo", 3, -1, 1),
    Among::new("tzo", 3, -1, 1),
    Among::new("gintzo", 6, 259, 1),
    Among::new("ño", 2, -1, 1),
    Among::new("zp", 2, -1, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("dar", 3, 263, 1),
    Among::new("behar", 5, 263, 1),
    Among::new("zehar", 5, 263, -1),
    Among::new("liar", 4, 263, 1),
    Among::new("tiar", 4, 263, 1),
    Among::new("tar", 3, 263, 1),
    Among::new("tzar", 4, 263, 1),
    Among::new("or", 2, -1, 2),
    Among::new("kor", 3, 271, 1),
    Among::new("os", 2, -1, 1),
    Among::new("ket", 3, -1, 1),
    Among::new("du", 2, -1, 1),
    Among::new("mendu", 5, 275, 1),
    Among::new("ordu", 4, 275, 1),
    Among::new("leku", 4, -1, 1),
    Among::new("buru", 4, -1, 2),
    Among::new("duru", 4, -1, 1),
    Among::new("tsu", 3, -1, 1),
    Among::new("tu", 2, -1, 1),
    Among::new("tatu", 4, 282, 4),
    Among::new("mentu", 5, 282, 1),
    Among::new("estu", 4, 282, 1),
    Among::new("txu", 3, -1, 1),
    Among::new("zu", 2, -1, 1),
    Among::new("tzu", 3, 287, 1),
    Among::new("gintzu", 6, 288, 1),
    Among::new("z", 1, -1, 1),
    Among::new("ez", 2, 290, 1),
    Among::new("eroz", 4, 290, 1),
    Among::new("tz", 2, 290, 1),
    Among::new("koitz", 5, 293, 1),
];

const A_2: &[Among] = &[
    Among::new("zlea", 4, -1, 2),
    Among::new("keria", 5, -1, 1),
    Among::new("la", 2, -1, 1),
    Among::new("era", 3, -1, 1),
    Among::new("dade", 4, -1, 1),
    Among::new("tade", 4, -1, 1),
    Among::new("date", 4, -1, 1),
    Among::new("tate", 4, -1, 1),
    Among::new("gi", 2, -1, 1),
    Among::new("ki", 2, -1, 1),
    Among::new("ik", 2, -1, 1),
    Among::new("lanik", 5, 10, 1),
    Among::new("rik", 3, 10, 1),
    Among::new("larik", 5, 12, 1),
    Among::new("ztik", 4, 10, 1),
    Among::new("go", 2, -1, 1),
    Among::new("ro", 2, -1, 1),
    Among::new("ero", 3, 16, 1),
    Among::new("to", 2, -1, 1),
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
    'repeat10: loop {
        v_6 = m.limit - m.cursor;
        'lab0_11: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_0)?;
            if among_var == 0 {
                break 'lab0_11;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_pV > m.cursor {
                    break 'lab0_11;
                }
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    if I_p2 > m.cursor {
                        break 'lab0_11;
                    }
                    m.slice_from("")?;
                }
            }
            continue 'repeat10;
        }
        m.cursor = m.limit - v_6;
        break 'repeat10;
    }
    'repeat12: loop {
        v_7 = m.limit - m.cursor;
        'lab0_13: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_1)?;
            if among_var == 0 {
                break 'lab0_13;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_pV > m.cursor {
                    break 'lab0_13;
                }
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    if I_p2 > m.cursor {
                        break 'lab0_13;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("jok")?;
                    } else {
                        if among_var == 4 {
                            if I_p1 > m.cursor {
                                break 'lab0_13;
                            }
                            m.slice_from("")?;
                        } else {
                            if among_var == 5 {
                                m.slice_from("tra")?;
                            } else {
                                if among_var == 6 {
                                    m.slice_from("minutu")?;
                                }
                            }
                        }
                    }
                }
            }
            continue 'repeat12;
        }
        m.cursor = m.limit - v_7;
        break 'repeat12;
    }
    v_8 = m.limit - m.cursor;
    'lab0_14: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_14;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_pV > m.cursor {
                break 'lab0_14;
            }
            m.slice_from("")?;
        } else {
            m.slice_from("z")?;
        }
    }
    m.cursor = m.limit - v_8;
    m.cursor = m.limit_backward;
    return Ok(true);
}
