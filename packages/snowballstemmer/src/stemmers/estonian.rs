//! Translated from `estonian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V1: Grouping = Grouping::new(0x208222000000000000000000000000, &['ä', 'õ', 'ö', 'ü']);

const G_RV: Grouping = Grouping::new(0x208222000000000000008000000000, &[]);

const G_KI: Grouping = Grouping::new(0x41909d4000000000000000000000000, &['š', 'ž']);

const G_GI: Grouping = Grouping::new(0x1e6f62a000000000000000000000000, &['ä', 'õ', 'ö', 'ü']);

const A_0: &[Among] = &[Among::new("gi", 2, -1, 1), Among::new("ki", 2, -1, 2)];

const A_1: &[Among] = &[
    Among::new("da", 2, -1, 3),
    Among::new("mata", 4, -1, 1),
    Among::new("b", 1, -1, 3),
    Among::new("ksid", 4, -1, 1),
    Among::new("nuksid", 6, 3, 1),
    Among::new("me", 2, -1, 3),
    Among::new("sime", 4, 5, 1),
    Among::new("ksime", 5, 6, 1),
    Among::new("nuksime", 7, 7, 1),
    Among::new("akse", 4, -1, 2),
    Among::new("dakse", 5, 9, 1),
    Among::new("takse", 5, 9, 1),
    Among::new("site", 4, -1, 1),
    Among::new("ksite", 5, 12, 1),
    Among::new("nuksite", 7, 13, 1),
    Among::new("n", 1, -1, 3),
    Among::new("sin", 3, 15, 1),
    Among::new("ksin", 4, 16, 1),
    Among::new("nuksin", 6, 17, 1),
    Among::new("daks", 4, -1, 1),
    Among::new("taks", 4, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("aa", 2, -1, -1),
    Among::new("ee", 2, -1, -1),
    Among::new("ii", 2, -1, -1),
    Among::new("oo", 2, -1, -1),
    Among::new("uu", 2, -1, -1),
    Among::new("ää", 2, -1, -1),
    Among::new("õõ", 2, -1, -1),
    Among::new("öö", 2, -1, -1),
    Among::new("üü", 2, -1, -1),
];

const A_3: &[Among] = &[
    Among::new("lane", 4, -1, 1),
    Among::new("line", 4, -1, 3),
    Among::new("mine", 4, -1, 2),
    Among::new("lasse", 5, -1, 1),
    Among::new("lisse", 5, -1, 3),
    Among::new("misse", 5, -1, 2),
    Among::new("lasi", 4, -1, 1),
    Among::new("lisi", 4, -1, 3),
    Among::new("misi", 4, -1, 2),
    Among::new("last", 4, -1, 1),
    Among::new("list", 4, -1, 3),
    Among::new("mist", 4, -1, 2),
];

const AS_3: &[&str] = &["lase", "mise", "lise"];

const A_4: &[Among] = &[
    Among::new("ga", 2, -1, 1),
    Among::new("ta", 2, -1, 1),
    Among::new("le", 2, -1, 1),
    Among::new("sse", 3, -1, 1),
    Among::new("l", 1, -1, 1),
    Among::new("s", 1, -1, 1),
    Among::new("ks", 2, 5, 1),
    Among::new("t", 1, -1, 2),
    Among::new("lt", 2, 7, 1),
    Among::new("st", 2, 7, 1),
];

const A_5: &[Among] = &[
    Among::new("", 0, -1, 2),
    Among::new("las", 3, 0, 1),
    Among::new("lis", 3, 0, 1),
    Among::new("mis", 3, 0, 1),
    Among::new("t", 1, 0, -1),
];

const AS_5: &[&str] = &["e", ""];

const A_6: &[Among] = &[
    Among::new("d", 1, -1, 4),
    Among::new("sid", 3, 0, 2),
    Among::new("de", 2, -1, 4),
    Among::new("ikkude", 6, 2, 1),
    Among::new("ike", 3, -1, 1),
    Among::new("ikke", 4, -1, 1),
    Among::new("te", 2, -1, 3),
];

const A_7: &[Among] = &[
    Among::new("va", 2, -1, -1),
    Among::new("du", 2, -1, -1),
    Among::new("nu", 2, -1, -1),
    Among::new("tu", 2, -1, -1),
];

const A_8: &[Among] = &[
    Among::new("kk", 2, -1, 1),
    Among::new("pp", 2, -1, 2),
    Among::new("tt", 2, -1, 3),
];

const AS_8: &[&str] = &["k", "p", "t"];

const A_9: &[Among] = &[
    Among::new("ma", 2, -1, 2),
    Among::new("mai", 3, -1, 1),
    Among::new("m", 1, -1, 1),
];

const A_10: &[Among] = &[
    Among::new("joob", 4, -1, 1),
    Among::new("jood", 4, -1, 1),
    Among::new("joodakse", 8, 1, 1),
    Among::new("jooma", 5, -1, 1),
    Among::new("joomata", 7, 3, 1),
    Among::new("joome", 5, -1, 1),
    Among::new("joon", 4, -1, 1),
    Among::new("joote", 5, -1, 1),
    Among::new("joovad", 6, -1, 1),
    Among::new("juua", 4, -1, 1),
    Among::new("juuakse", 7, 9, 1),
    Among::new("jäi", 3, -1, 12),
    Among::new("jäid", 4, 11, 12),
    Among::new("jäime", 5, 11, 12),
    Among::new("jäin", 4, 11, 12),
    Among::new("jäite", 5, 11, 12),
    Among::new("jääb", 4, -1, 12),
    Among::new("jääd", 4, -1, 12),
    Among::new("jääda", 5, 17, 12),
    Among::new("jäädakse", 8, 18, 12),
    Among::new("jäädi", 5, 17, 12),
    Among::new("jääks", 5, -1, 12),
    Among::new("jääksid", 7, 21, 12),
    Among::new("jääksime", 8, 21, 12),
    Among::new("jääksin", 7, 21, 12),
    Among::new("jääksite", 8, 21, 12),
    Among::new("jääma", 5, -1, 12),
    Among::new("jäämata", 7, 26, 12),
    Among::new("jääme", 5, -1, 12),
    Among::new("jään", 4, -1, 12),
    Among::new("jääte", 5, -1, 12),
    Among::new("jäävad", 6, -1, 12),
    Among::new("jõi", 3, -1, 1),
    Among::new("jõid", 4, 32, 1),
    Among::new("jõime", 5, 32, 1),
    Among::new("jõin", 4, 32, 1),
    Among::new("jõite", 5, 32, 1),
    Among::new("keeb", 4, -1, 4),
    Among::new("keed", 4, -1, 4),
    Among::new("keedakse", 8, 38, 4),
    Among::new("keeks", 5, -1, 4),
    Among::new("keeksid", 7, 40, 4),
    Among::new("keeksime", 8, 40, 4),
    Among::new("keeksin", 7, 40, 4),
    Among::new("keeksite", 8, 40, 4),
    Among::new("keema", 5, -1, 4),
    Among::new("keemata", 7, 45, 4),
    Among::new("keeme", 5, -1, 4),
    Among::new("keen", 4, -1, 4),
    Among::new("kees", 4, -1, 4),
    Among::new("keeta", 5, -1, 4),
    Among::new("keete", 5, -1, 4),
    Among::new("keevad", 6, -1, 4),
    Among::new("käia", 4, -1, 8),
    Among::new("käiakse", 7, 53, 8),
    Among::new("käib", 4, -1, 8),
    Among::new("käid", 4, -1, 8),
    Among::new("käidi", 5, 56, 8),
    Among::new("käiks", 5, -1, 8),
    Among::new("käiksid", 7, 58, 8),
    Among::new("käiksime", 8, 58, 8),
    Among::new("käiksin", 7, 58, 8),
    Among::new("käiksite", 8, 58, 8),
    Among::new("käima", 5, -1, 8),
    Among::new("käimata", 7, 63, 8),
    Among::new("käime", 5, -1, 8),
    Among::new("käin", 4, -1, 8),
    Among::new("käis", 4, -1, 8),
    Among::new("käite", 5, -1, 8),
    Among::new("käivad", 6, -1, 8),
    Among::new("laob", 4, -1, 16),
    Among::new("laod", 4, -1, 16),
    Among::new("laoks", 5, -1, 16),
    Among::new("laoksid", 7, 72, 16),
    Among::new("laoksime", 8, 72, 16),
    Among::new("laoksin", 7, 72, 16),
    Among::new("laoksite", 8, 72, 16),
    Among::new("laome", 5, -1, 16),
    Among::new("laon", 4, -1, 16),
    Among::new("laote", 5, -1, 16),
    Among::new("laovad", 6, -1, 16),
    Among::new("loeb", 4, -1, 14),
    Among::new("loed", 4, -1, 14),
    Among::new("loeks", 5, -1, 14),
    Among::new("loeksid", 7, 83, 14),
    Among::new("loeksime", 8, 83, 14),
    Among::new("loeksin", 7, 83, 14),
    Among::new("loeksite", 8, 83, 14),
    Among::new("loeme", 5, -1, 14),
    Among::new("loen", 4, -1, 14),
    Among::new("loete", 5, -1, 14),
    Among::new("loevad", 6, -1, 14),
    Among::new("loob", 4, -1, 7),
    Among::new("lood", 4, -1, 7),
    Among::new("loodi", 5, 93, 7),
    Among::new("looks", 5, -1, 7),
    Among::new("looksid", 7, 95, 7),
    Among::new("looksime", 8, 95, 7),
    Among::new("looksin", 7, 95, 7),
    Among::new("looksite", 8, 95, 7),
    Among::new("looma", 5, -1, 7),
    Among::new("loomata", 7, 100, 7),
    Among::new("loome", 5, -1, 7),
    Among::new("loon", 4, -1, 7),
    Among::new("loote", 5, -1, 7),
    Among::new("loovad", 6, -1, 7),
    Among::new("luua", 4, -1, 7),
    Among::new("luuakse", 7, 106, 7),
    Among::new("lõi", 3, -1, 6),
    Among::new("lõid", 4, 108, 6),
    Among::new("lõime", 5, 108, 6),
    Among::new("lõin", 4, 108, 6),
    Among::new("lõite", 5, 108, 6),
    Among::new("lööb", 4, -1, 5),
    Among::new("lööd", 4, -1, 5),
    Among::new("löödakse", 8, 114, 5),
    Among::new("löödi", 5, 114, 5),
    Among::new("lööks", 5, -1, 5),
    Among::new("lööksid", 7, 117, 5),
    Among::new("lööksime", 8, 117, 5),
    Among::new("lööksin", 7, 117, 5),
    Among::new("lööksite", 8, 117, 5),
    Among::new("lööma", 5, -1, 5),
    Among::new("löömata", 7, 122, 5),
    Among::new("lööme", 5, -1, 5),
    Among::new("löön", 4, -1, 5),
    Among::new("lööte", 5, -1, 5),
    Among::new("löövad", 6, -1, 5),
    Among::new("lüüa", 4, -1, 5),
    Among::new("lüüakse", 7, 128, 5),
    Among::new("müüa", 4, -1, 13),
    Among::new("müüakse", 7, 130, 13),
    Among::new("müüb", 4, -1, 13),
    Among::new("müüd", 4, -1, 13),
    Among::new("müüdi", 5, 133, 13),
    Among::new("müüks", 5, -1, 13),
    Among::new("müüksid", 7, 135, 13),
    Among::new("müüksime", 8, 135, 13),
    Among::new("müüksin", 7, 135, 13),
    Among::new("müüksite", 8, 135, 13),
    Among::new("müüma", 5, -1, 13),
    Among::new("müümata", 7, 140, 13),
    Among::new("müüme", 5, -1, 13),
    Among::new("müün", 4, -1, 13),
    Among::new("müüs", 4, -1, 13),
    Among::new("müüte", 5, -1, 13),
    Among::new("müüvad", 6, -1, 13),
    Among::new("näeb", 4, -1, 18),
    Among::new("näed", 4, -1, 18),
    Among::new("näeks", 5, -1, 18),
    Among::new("näeksid", 7, 149, 18),
    Among::new("näeksime", 8, 149, 18),
    Among::new("näeksin", 7, 149, 18),
    Among::new("näeksite", 8, 149, 18),
    Among::new("näeme", 5, -1, 18),
    Among::new("näen", 4, -1, 18),
    Among::new("näete", 5, -1, 18),
    Among::new("näevad", 6, -1, 18),
    Among::new("nägema", 6, -1, 18),
    Among::new("nägemata", 8, 158, 18),
    Among::new("näha", 4, -1, 18),
    Among::new("nähakse", 7, 160, 18),
    Among::new("nähti", 5, -1, 18),
    Among::new("põeb", 4, -1, 15),
    Among::new("põed", 4, -1, 15),
    Among::new("põeks", 5, -1, 15),
    Among::new("põeksid", 7, 165, 15),
    Among::new("põeksime", 8, 165, 15),
    Among::new("põeksin", 7, 165, 15),
    Among::new("põeksite", 8, 165, 15),
    Among::new("põeme", 5, -1, 15),
    Among::new("põen", 4, -1, 15),
    Among::new("põete", 5, -1, 15),
    Among::new("põevad", 6, -1, 15),
    Among::new("saab", 4, -1, 2),
    Among::new("saad", 4, -1, 2),
    Among::new("saada", 5, 175, 2),
    Among::new("saadakse", 8, 176, 2),
    Among::new("saadi", 5, 175, 2),
    Among::new("saaks", 5, -1, 2),
    Among::new("saaksid", 7, 179, 2),
    Among::new("saaksime", 8, 179, 2),
    Among::new("saaksin", 7, 179, 2),
    Among::new("saaksite", 8, 179, 2),
    Among::new("saama", 5, -1, 2),
    Among::new("saamata", 7, 184, 2),
    Among::new("saame", 5, -1, 2),
    Among::new("saan", 4, -1, 2),
    Among::new("saate", 5, -1, 2),
    Among::new("saavad", 6, -1, 2),
    Among::new("sai", 3, -1, 2),
    Among::new("said", 4, 190, 2),
    Among::new("saime", 5, 190, 2),
    Among::new("sain", 4, 190, 2),
    Among::new("saite", 5, 190, 2),
    Among::new("sõi", 3, -1, 9),
    Among::new("sõid", 4, 195, 9),
    Among::new("sõime", 5, 195, 9),
    Among::new("sõin", 4, 195, 9),
    Among::new("sõite", 5, 195, 9),
    Among::new("sööb", 4, -1, 9),
    Among::new("sööd", 4, -1, 9),
    Among::new("söödakse", 8, 201, 9),
    Among::new("söödi", 5, 201, 9),
    Among::new("sööks", 5, -1, 9),
    Among::new("sööksid", 7, 204, 9),
    Among::new("sööksime", 8, 204, 9),
    Among::new("sööksin", 7, 204, 9),
    Among::new("sööksite", 8, 204, 9),
    Among::new("sööma", 5, -1, 9),
    Among::new("söömata", 7, 209, 9),
    Among::new("sööme", 5, -1, 9),
    Among::new("söön", 4, -1, 9),
    Among::new("sööte", 5, -1, 9),
    Among::new("söövad", 6, -1, 9),
    Among::new("süüa", 4, -1, 9),
    Among::new("süüakse", 7, 215, 9),
    Among::new("teeb", 4, -1, 17),
    Among::new("teed", 4, -1, 17),
    Among::new("teeks", 5, -1, 17),
    Among::new("teeksid", 7, 219, 17),
    Among::new("teeksime", 8, 219, 17),
    Among::new("teeksin", 7, 219, 17),
    Among::new("teeksite", 8, 219, 17),
    Among::new("teeme", 5, -1, 17),
    Among::new("teen", 4, -1, 17),
    Among::new("teete", 5, -1, 17),
    Among::new("teevad", 6, -1, 17),
    Among::new("tegema", 6, -1, 17),
    Among::new("tegemata", 8, 228, 17),
    Among::new("teha", 4, -1, 17),
    Among::new("tehakse", 7, 230, 17),
    Among::new("tehti", 5, -1, 17),
    Among::new("toob", 4, -1, 10),
    Among::new("tood", 4, -1, 10),
    Among::new("toodi", 5, 234, 10),
    Among::new("tooks", 5, -1, 10),
    Among::new("tooksid", 7, 236, 10),
    Among::new("tooksime", 8, 236, 10),
    Among::new("tooksin", 7, 236, 10),
    Among::new("tooksite", 8, 236, 10),
    Among::new("tooma", 5, -1, 10),
    Among::new("toomata", 7, 241, 10),
    Among::new("toome", 5, -1, 10),
    Among::new("toon", 4, -1, 10),
    Among::new("toote", 5, -1, 10),
    Among::new("toovad", 6, -1, 10),
    Among::new("tuua", 4, -1, 10),
    Among::new("tuuakse", 7, 247, 10),
    Among::new("tõi", 3, -1, 10),
    Among::new("tõid", 4, 249, 10),
    Among::new("tõime", 5, 249, 10),
    Among::new("tõin", 4, 249, 10),
    Among::new("tõite", 5, 249, 10),
    Among::new("viia", 4, -1, 3),
    Among::new("viiakse", 7, 254, 3),
    Among::new("viib", 4, -1, 3),
    Among::new("viid", 4, -1, 3),
    Among::new("viidi", 5, 257, 3),
    Among::new("viiks", 5, -1, 3),
    Among::new("viiksid", 7, 259, 3),
    Among::new("viiksime", 8, 259, 3),
    Among::new("viiksin", 7, 259, 3),
    Among::new("viiksite", 8, 259, 3),
    Among::new("viima", 5, -1, 3),
    Among::new("viimata", 7, 264, 3),
    Among::new("viime", 5, -1, 3),
    Among::new("viin", 4, -1, 3),
    Among::new("viisime", 7, -1, 3),
    Among::new("viisin", 6, -1, 3),
    Among::new("viisite", 7, -1, 3),
    Among::new("viite", 5, -1, 3),
    Among::new("viivad", 6, -1, 3),
    Among::new("võib", 4, -1, 11),
    Among::new("võid", 4, -1, 11),
    Among::new("võida", 5, 274, 11),
    Among::new("võidakse", 8, 275, 11),
    Among::new("võidi", 5, 274, 11),
    Among::new("võiks", 5, -1, 11),
    Among::new("võiksid", 7, 278, 11),
    Among::new("võiksime", 8, 278, 11),
    Among::new("võiksin", 7, 278, 11),
    Among::new("võiksite", 8, 278, 11),
    Among::new("võima", 5, -1, 11),
    Among::new("võimata", 7, 283, 11),
    Among::new("võime", 5, -1, 11),
    Among::new("võin", 4, -1, 11),
    Among::new("võis", 4, -1, 11),
    Among::new("võite", 5, -1, 11),
    Among::new("võivad", 6, -1, 11),
];

const AS_10: &[&str] = &[
    "joo", "saa", "viima", "keesi", "löö", "lõi", "loo", "käisi", "söö", "too", "võisi", "jääma",
    "müüsi", "luge", "põde", "ladu", "tegi", "nägi",
];

fn r_LONGV(m: &mut Machine) -> Step<bool> {
    return Ok(m.find_among_b(A_2)? != 0);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut among_var: isize;
    let mut v_2: isize;
    let mut I_p1: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_19: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    let mut v_25: isize;
    let mut v_26: isize;
    let mut v_27: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_32: isize;
    let mut v_33: isize;
    let mut v_35: isize;
    let mut v_36: isize;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        among_var = m.find_among(A_10)?;
        if among_var == 0 {
            break 'lab0_1;
        }
        m.ket = m.cursor;
        if m.cursor < m.limit {
            break 'lab0_1;
        }
        m.slice_from(pick(AS_10, among_var - 1)?)?;
        return Ok(false);
    }
    m.cursor = v_1;
    v_2 = m.cursor;
    'lab0_2: {
        I_p1 = m.limit;
        'repeat3: {
            v_3 = m.cursor;
            'lab1_4: {
                if m.cursor + 2 > m.limit {
                    break 'lab1_4;
                }
                m.cursor += 2;
                'repeat5: loop {
                    'lab2_6: {
                        if m.cursor == m.limit || m.char_at(m.cursor)? != '\'' {
                            break 'lab2_6;
                        }
                        m.cursor += 1;
                        break 'repeat5;
                    }
                    if m.cursor >= m.limit {
                        break 'lab1_4;
                    }
                    m.cursor += 1;
                }
                break 'repeat3;
            }
            m.cursor = v_3;
            if !m.go_out_grouping(&G_V1)? {
                break 'lab0_2;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V1)? {
                break 'lab0_2;
            }
            m.cursor += 1;
        }
        I_p1 = m.cursor;
    }
    m.cursor = v_2;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_4 = m.limit - m.cursor;
    'lab0_7: {
        if m.cursor < I_p1 {
            break 'lab0_7;
        }
        v_6 = m.limit_backward;
        m.limit_backward = I_p1;
        m.ket = m.cursor;
        among_var = m.find_among_b(A_0)?;
        if among_var == 0 {
            m.limit_backward = v_6;
            break 'lab0_7;
        }
        m.bra = m.cursor;
        m.limit_backward = v_6;
        v_7 = m.limit - m.cursor;
        if m.cursor - 4 < m.limit_backward {
            break 'lab0_7;
        }
        m.cursor -= 4;
        m.cursor = m.limit - v_7;
        if among_var == 1 {
            v_8 = m.limit - m.cursor;
            if !m.in_grouping_b(&G_GI)? {
                break 'lab0_7;
            }
            m.cursor = m.limit - v_8;
            v_9 = m.limit - m.cursor;
            'lab1_8: {
                if !r_LONGV(m)? {
                    break 'lab1_8;
                }
                break 'lab0_7;
            }
            m.cursor = m.limit - v_9;
            m.slice_from("")?;
        } else {
            if !m.in_grouping_b(&G_KI)? {
                break 'lab0_7;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_4;
    v_10 = m.limit - m.cursor;
    'lab0_9: {
        'repeat10: {
            v_11 = m.limit - m.cursor;
            'lab1_11: {
                if m.cursor < I_p1 {
                    break 'lab1_11;
                }
                v_13 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_1)?;
                if among_var == 0 {
                    m.limit_backward = v_13;
                    break 'lab1_11;
                }
                m.bra = m.cursor;
                m.limit_backward = v_13;
                if among_var == 1 {
                    m.slice_from("")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("a")?;
                    } else {
                        if !m.in_grouping_b(&G_V1)? {
                            break 'lab1_11;
                        }
                        m.slice_from("")?;
                    }
                }
                break 'repeat10;
            }
            m.cursor = m.limit - v_11;
            v_14 = m.limit - m.cursor;
            'lab1_12: {
                if m.cursor < I_p1 {
                    break 'lab1_12;
                }
                v_16 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_3)?;
                if among_var == 0 {
                    m.limit_backward = v_16;
                    break 'lab1_12;
                }
                m.bra = m.cursor;
                m.limit_backward = v_16;
                m.slice_from(pick(AS_3, among_var - 1)?)?;
            }
            m.cursor = m.limit - v_14;
            v_17 = m.limit - m.cursor;
            'lab1_13: {
                if m.cursor < I_p1 {
                    break 'lab1_13;
                }
                v_19 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_4)?;
                if among_var == 0 {
                    m.limit_backward = v_19;
                    break 'lab1_13;
                }
                m.bra = m.cursor;
                m.limit_backward = v_19;
                if among_var == 1 {
                    'repeat14: {
                        'lab2_15: {
                            if !m.in_grouping_b(&G_RV)? {
                                break 'lab2_15;
                            }
                            break 'repeat14;
                        }
                        if !r_LONGV(m)? {
                            break 'lab1_13;
                        }
                    }
                } else {
                    v_20 = m.limit - m.cursor;
                    if m.cursor - 4 < m.limit_backward {
                        break 'lab1_13;
                    }
                    m.cursor -= 4;
                    m.cursor = m.limit - v_20;
                }
                m.slice_from("")?;
            }
            m.cursor = m.limit - v_17;
            v_21 = m.limit - m.cursor;
            'lab1_16: {
                if m.cursor < I_p1 {
                    break 'lab1_16;
                }
                v_23 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_6)?;
                if among_var == 0 {
                    m.limit_backward = v_23;
                    break 'lab1_16;
                }
                m.bra = m.cursor;
                m.limit_backward = v_23;
                if among_var == 1 {
                    m.slice_from("iku")?;
                } else {
                    if among_var == 2 {
                        v_24 = m.limit - m.cursor;
                        'lab2_17: {
                            if !r_LONGV(m)? {
                                break 'lab2_17;
                            }
                            break 'lab1_16;
                        }
                        m.cursor = m.limit - v_24;
                        m.slice_from("")?;
                    } else {
                        if among_var == 3 {
                            'repeat18: {
                                v_25 = m.limit - m.cursor;
                                'lab2_19: {
                                    v_26 = m.limit - m.cursor;
                                    if m.cursor - 4 < m.limit_backward {
                                        break 'lab2_19;
                                    }
                                    m.cursor -= 4;
                                    m.cursor = m.limit - v_26;
                                    among_var = m.find_among_b(A_5)?;
                                    if among_var > 0 {
                                        m.slice_from(pick(AS_5, among_var - 1)?)?;
                                    }
                                    break 'repeat18;
                                }
                                m.cursor = m.limit - v_25;
                                m.slice_from("t")?;
                            }
                        } else {
                            'repeat20: {
                                'lab2_21: {
                                    if !m.in_grouping_b(&G_RV)? {
                                        break 'lab2_21;
                                    }
                                    break 'repeat20;
                                }
                                if !r_LONGV(m)? {
                                    break 'lab1_16;
                                }
                            }
                            m.slice_from("")?;
                        }
                    }
                }
            }
            m.cursor = m.limit - v_21;
            v_27 = m.limit - m.cursor;
            'lab1_22: {
                if m.cursor < I_p1 {
                    break 'lab1_22;
                }
                v_29 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                among_var = m.find_among_b(A_9)?;
                if among_var == 0 {
                    m.limit_backward = v_29;
                    break 'lab1_22;
                }
                m.bra = m.cursor;
                m.limit_backward = v_29;
                if among_var == 1 {
                    if !m.in_grouping_b(&G_RV)? {
                        break 'lab1_22;
                    }
                    m.slice_from("")?;
                } else {
                    m.slice_from("")?;
                }
            }
            m.cursor = m.limit - v_27;
            v_30 = m.limit - m.cursor;
            'lab1_23: {
                if m.cursor < I_p1 {
                    break 'lab1_23;
                }
                v_32 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'i' {
                    m.limit_backward = v_32;
                    break 'lab1_23;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                m.limit_backward = v_32;
                if !m.in_grouping_b(&G_RV)? {
                    break 'lab1_23;
                }
                m.slice_from("")?;
            }
            m.cursor = m.limit - v_30;
            v_33 = m.limit - m.cursor;
            'lab1_24: {
                if m.cursor < I_p1 {
                    break 'lab1_24;
                }
                v_35 = m.limit_backward;
                m.limit_backward = I_p1;
                m.ket = m.cursor;
                if m.find_among_b(A_7)? == 0 {
                    m.limit_backward = v_35;
                    break 'lab1_24;
                }
                m.bra = m.cursor;
                m.limit_backward = v_35;
                m.slice_from("")?;
            }
            m.cursor = m.limit - v_33;
        }
    }
    m.cursor = m.limit - v_10;
    v_36 = m.limit - m.cursor;
    'lab0_25: {
        if !m.in_grouping_b(&G_V1)? {
            break 'lab0_25;
        }
        if I_p1 > m.cursor {
            break 'lab0_25;
        }
        m.ket = m.cursor;
        among_var = m.find_among_b(A_8)?;
        if among_var == 0 {
            break 'lab0_25;
        }
        m.bra = m.cursor;
        m.slice_from(pick(AS_8, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_36;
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
