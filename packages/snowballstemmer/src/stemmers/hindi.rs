//! Translated from `hindi_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_CONSONANT: Grouping = Grouping::new(
    0x0,
    &[
        'क', 'ख', 'ग', 'घ', 'ङ', 'च', 'छ', 'ज', 'झ', 'ञ', 'ट', 'ठ', 'ड', 'ढ', 'ण', 'त', 'थ', 'द',
        'ध', 'न', 'ऩ', 'प', 'फ', 'ब', 'भ', 'म', 'य', 'र', 'ऱ', 'ल', 'ळ', 'ऴ', 'व', 'श', 'ष', 'स',
        'ह', '\u{93c}', 'क़', 'ख़', 'ग़', 'ज़', 'ड़', 'ढ़', 'फ़', 'य़',
    ],
);

const A_0: &[Among] = &[
    Among::new("आ\u{901}", 2, -1, -1),
    Among::new("\u{93e}\u{901}", 2, -1, -1),
    Among::new("इय\u{93e}\u{901}", 4, 1, -1),
    Among::new("आइय\u{93e}\u{901}", 5, 2, -1),
    Among::new("\u{93e}इय\u{93e}\u{901}", 5, 2, -1),
    Among::new("\u{93f}य\u{93e}\u{901}", 4, 1, -1),
    Among::new("आ\u{902}", 2, -1, -1),
    Among::new("उआ\u{902}", 3, 6, -1),
    Among::new("\u{941}आ\u{902}", 3, 6, -1),
    Among::new("ई\u{902}", 2, -1, -1),
    Among::new("आई\u{902}", 3, 9, -1),
    Among::new("\u{93e}ई\u{902}", 3, 9, -1),
    Among::new("ए\u{902}", 2, -1, -1),
    Among::new("आए\u{902}", 3, 12, -1),
    Among::new("उए\u{902}", 3, 12, -1),
    Among::new("\u{93e}ए\u{902}", 3, 12, -1),
    Among::with("त\u{93e}ए\u{902}", 4, 15, -1, r_CONSONANT),
    Among::new("अत\u{93e}ए\u{902}", 5, 16, -1),
    Among::with("न\u{93e}ए\u{902}", 4, 15, -1, r_CONSONANT),
    Among::new("अन\u{93e}ए\u{902}", 5, 18, -1),
    Among::new("\u{941}ए\u{902}", 3, 12, -1),
    Among::new("ओ\u{902}", 2, -1, -1),
    Among::new("आओ\u{902}", 3, 21, -1),
    Among::new("उओ\u{902}", 3, 21, -1),
    Among::new("\u{93e}ओ\u{902}", 3, 21, -1),
    Among::with("त\u{93e}ओ\u{902}", 4, 24, -1, r_CONSONANT),
    Among::new("अत\u{93e}ओ\u{902}", 5, 25, -1),
    Among::with("न\u{93e}ओ\u{902}", 4, 24, -1, r_CONSONANT),
    Among::new("अन\u{93e}ओ\u{902}", 5, 27, -1),
    Among::new("\u{941}ओ\u{902}", 3, 21, -1),
    Among::new("\u{93e}\u{902}", 2, -1, -1),
    Among::new("इय\u{93e}\u{902}", 4, 30, -1),
    Among::new("आइय\u{93e}\u{902}", 5, 31, -1),
    Among::new("\u{93e}इय\u{93e}\u{902}", 5, 31, -1),
    Among::new("\u{93f}य\u{93e}\u{902}", 4, 30, -1),
    Among::new("\u{940}\u{902}", 2, -1, -1),
    Among::with("त\u{940}\u{902}", 3, 35, -1, r_CONSONANT),
    Among::new("अत\u{940}\u{902}", 4, 36, -1),
    Among::new("आत\u{940}\u{902}", 4, 36, -1),
    Among::new("\u{93e}त\u{940}\u{902}", 4, 36, -1),
    Among::new("\u{947}\u{902}", 2, -1, -1),
    Among::new("\u{94b}\u{902}", 2, -1, -1),
    Among::new("इय\u{94b}\u{902}", 4, 41, -1),
    Among::new("आइय\u{94b}\u{902}", 5, 42, -1),
    Among::new("\u{93e}इय\u{94b}\u{902}", 5, 42, -1),
    Among::new("\u{93f}य\u{94b}\u{902}", 4, 41, -1),
    Among::new("अ", 1, -1, -1),
    Among::new("आ", 1, -1, -1),
    Among::new("इ", 1, -1, -1),
    Among::new("ई", 1, -1, -1),
    Among::new("आई", 2, 49, -1),
    Among::new("\u{93e}ई", 2, 49, -1),
    Among::new("उ", 1, -1, -1),
    Among::new("ऊ", 1, -1, -1),
    Among::new("ए", 1, -1, -1),
    Among::new("आए", 2, 54, -1),
    Among::new("इए", 2, 54, -1),
    Among::new("आइए", 3, 56, -1),
    Among::new("\u{93e}इए", 3, 56, -1),
    Among::new("\u{93e}ए", 2, 54, -1),
    Among::new("\u{93f}ए", 2, 54, -1),
    Among::new("ओ", 1, -1, -1),
    Among::new("आओ", 2, 61, -1),
    Among::new("\u{93e}ओ", 2, 61, -1),
    Among::with("कर", 2, -1, -1, r_CONSONANT),
    Among::new("अकर", 3, 64, -1),
    Among::new("आकर", 3, 64, -1),
    Among::new("\u{93e}कर", 3, 64, -1),
    Among::new("\u{93e}", 1, -1, -1),
    Among::new("ऊ\u{902}ग\u{93e}", 4, 68, -1),
    Among::new("आऊ\u{902}ग\u{93e}", 5, 69, -1),
    Among::new("\u{93e}ऊ\u{902}ग\u{93e}", 5, 69, -1),
    Among::new("\u{942}\u{902}ग\u{93e}", 4, 68, -1),
    Among::new("एग\u{93e}", 3, 68, -1),
    Among::new("आएग\u{93e}", 4, 73, -1),
    Among::new("\u{93e}एग\u{93e}", 4, 73, -1),
    Among::new("\u{947}ग\u{93e}", 3, 68, -1),
    Among::with("त\u{93e}", 2, 68, -1, r_CONSONANT),
    Among::new("अत\u{93e}", 3, 77, -1),
    Among::new("आत\u{93e}", 3, 77, -1),
    Among::new("\u{93e}त\u{93e}", 3, 77, -1),
    Among::with("न\u{93e}", 2, 68, -1, r_CONSONANT),
    Among::new("अन\u{93e}", 3, 81, -1),
    Among::new("आन\u{93e}", 3, 81, -1),
    Among::new("\u{93e}न\u{93e}", 3, 81, -1),
    Among::new("आय\u{93e}", 3, 68, -1),
    Among::new("\u{93e}य\u{93e}", 3, 68, -1),
    Among::new("\u{93f}", 1, -1, -1),
    Among::new("\u{940}", 1, -1, -1),
    Among::new("ऊ\u{902}ग\u{940}", 4, 88, -1),
    Among::new("आऊ\u{902}ग\u{940}", 5, 89, -1),
    Among::new("\u{93e}ऊ\u{902}ग\u{940}", 5, 89, -1),
    Among::new("ए\u{902}ग\u{940}", 4, 88, -1),
    Among::new("आए\u{902}ग\u{940}", 5, 92, -1),
    Among::new("\u{93e}ए\u{902}ग\u{940}", 5, 92, -1),
    Among::new("\u{942}\u{902}ग\u{940}", 4, 88, -1),
    Among::new("\u{947}\u{902}ग\u{940}", 4, 88, -1),
    Among::new("एग\u{940}", 3, 88, -1),
    Among::new("आएग\u{940}", 4, 97, -1),
    Among::new("\u{93e}एग\u{940}", 4, 97, -1),
    Among::new("ओग\u{940}", 3, 88, -1),
    Among::new("आओग\u{940}", 4, 100, -1),
    Among::new("\u{93e}ओग\u{940}", 4, 100, -1),
    Among::new("\u{947}ग\u{940}", 3, 88, -1),
    Among::new("\u{94b}ग\u{940}", 3, 88, -1),
    Among::with("त\u{940}", 2, 88, -1, r_CONSONANT),
    Among::new("अत\u{940}", 3, 105, -1),
    Among::new("आत\u{940}", 3, 105, -1),
    Among::new("\u{93e}त\u{940}", 3, 105, -1),
    Among::with("न\u{940}", 2, 88, -1, r_CONSONANT),
    Among::new("अन\u{940}", 3, 109, -1),
    Among::new("\u{941}", 1, -1, -1),
    Among::new("\u{942}", 1, -1, -1),
    Among::new("\u{947}", 1, -1, -1),
    Among::new("ए\u{902}ग\u{947}", 4, 113, -1),
    Among::new("आए\u{902}ग\u{947}", 5, 114, -1),
    Among::new("\u{93e}ए\u{902}ग\u{947}", 5, 114, -1),
    Among::new("\u{947}\u{902}ग\u{947}", 4, 113, -1),
    Among::new("ओग\u{947}", 3, 113, -1),
    Among::new("आओग\u{947}", 4, 118, -1),
    Among::new("\u{93e}ओग\u{947}", 4, 118, -1),
    Among::new("\u{94b}ग\u{947}", 3, 113, -1),
    Among::with("त\u{947}", 2, 113, -1, r_CONSONANT),
    Among::new("अत\u{947}", 3, 122, -1),
    Among::new("आत\u{947}", 3, 122, -1),
    Among::new("\u{93e}त\u{947}", 3, 122, -1),
    Among::with("न\u{947}", 2, 113, -1, r_CONSONANT),
    Among::new("अन\u{947}", 3, 126, -1),
    Among::new("आन\u{947}", 3, 126, -1),
    Among::new("\u{93e}न\u{947}", 3, 126, -1),
    Among::new("\u{94b}", 1, -1, -1),
    Among::new("\u{94d}", 1, -1, -1),
];

fn r_CONSONANT(m: &mut Machine) -> Step<bool> {
    return Ok(m.in_grouping_b(&G_CONSONANT)?);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    if m.cursor >= m.limit {
        return Ok(false);
    }
    m.cursor += 1;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    m.ket = m.cursor;
    if m.find_among_b(A_0)? == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    m.slice_from("")?;
    m.cursor = m.limit_backward;
    return Ok(true);
}
