//! The combinations of characters that give garbled text away, in the original's order.

use crate::categories::{
    BAD, BOX, C1, COMMON, CURRENCY, END_PUNCTUATION, KAOMOJI, LAW, LOWER_ACCENTED, LOWER_COMMON,
    NUMERIC, START_PUNCTUATION, UPPER_ACCENTED, UPPER_COMMON,
};

/// Any whitespace.
pub const SPACE: &str = "\t-\r\u{1c}-\u{20}\u{85}\u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}";
/// Any letter, digit or underscore. Python decides which characters these are.
pub const WORD: &str = "\\w";
/// Any character but a line break.
pub const NOT_NEWLINE: &str = "^\n";
/// Any character but an unaccented Latin letter.
pub const NOT_LETTER: &str = "^a-zA-Z";
/// The start of the text.
pub const START: &str = "\\A";

/// The most characters that a rule looks at.
pub const LONGEST: usize = 7;

/// A set of characters, made of all the characters in these strings.
type Set = &'static [&'static str];

const ARABIC: Set = &[COMMON, CURRENCY, BAD, NUMERIC, START_PUNCTUATION, "ŸŠ®°µ»"];

/// Each rule is a sequence of sets, and matches one character of each.
pub const RULES: &[&[Set]] = &[
    &[&[C1]],
    &[
        &[
            BAD,
            LOWER_ACCENTED,
            UPPER_ACCENTED,
            BOX,
            START_PUNCTUATION,
            END_PUNCTUATION,
            CURRENCY,
            NUMERIC,
            LAW,
        ],
        &[BAD],
    ],
    &[&["a-zA-Z"], &[LOWER_COMMON, UPPER_COMMON], &[BAD]],
    &[
        &[BAD],
        &[
            LOWER_ACCENTED,
            UPPER_ACCENTED,
            BOX,
            START_PUNCTUATION,
            END_PUNCTUATION,
            CURRENCY,
            NUMERIC,
            LAW,
        ],
    ],
    &[
        &[
            LOWER_ACCENTED,
            LOWER_COMMON,
            BOX,
            END_PUNCTUATION,
            CURRENCY,
            NUMERIC,
        ],
        &[UPPER_ACCENTED],
    ],
    &[
        &[BOX, END_PUNCTUATION, CURRENCY, NUMERIC],
        &[LOWER_ACCENTED],
    ],
    &[&[LOWER_ACCENTED, BOX, END_PUNCTUATION], &[CURRENCY]],
    &[&[SPACE], &[UPPER_ACCENTED], &[CURRENCY]],
    &[&[UPPER_ACCENTED, BOX], &[NUMERIC, LAW]],
    &[
        &[
            LOWER_ACCENTED,
            UPPER_ACCENTED,
            BOX,
            CURRENCY,
            END_PUNCTUATION,
        ],
        &[START_PUNCTUATION],
        &[NUMERIC],
    ],
    &[
        &[LOWER_ACCENTED, UPPER_ACCENTED, CURRENCY, NUMERIC, BOX, LAW],
        &[END_PUNCTUATION],
        &[START_PUNCTUATION],
    ],
    &[&[CURRENCY, NUMERIC, BOX], &[START_PUNCTUATION]],
    &[&["a-z"], &[UPPER_ACCENTED], &[START_PUNCTUATION, CURRENCY]],
    &[&[BOX], &[KAOMOJI]],
    &[
        &[
            LOWER_ACCENTED,
            UPPER_ACCENTED,
            CURRENCY,
            NUMERIC,
            START_PUNCTUATION,
            END_PUNCTUATION,
            LAW,
        ],
        &[BOX],
    ],
    &[&[BOX], &[END_PUNCTUATION]],
    &[
        &[LOWER_ACCENTED, UPPER_ACCENTED],
        &[START_PUNCTUATION, END_PUNCTUATION],
        &[WORD],
    ],
    &[&["Œœ"], &[NOT_LETTER]],
    &[&[UPPER_ACCENTED], &["°"]],
    &[
        &["ÂÃÎÐ"],
        &[
            "€œŠš¢£Ÿž\u{a0}\u{ad}®©°·»–—´",
            START_PUNCTUATION,
            END_PUNCTUATION,
        ],
    ],
    &[&["×"], &["²³"]],
    &[&["ØÙ"], ARABIC, &["ØÙ"], ARABIC],
    &[&["à"], &["²µ¹¼½¾"]],
    &[&["√"], &["±∂†≠®™´≤≥¥µø"]],
    &[&["≈"], &["°¢"]],
    &[&["‚"], &["Ä"], &["ìîïòôúùû†°¢π"]],
    &[&["‚"], &["âó"], &["àä°ê"]],
    &[&["в"], &["Ђ"]],
    &[
        &["ВГРС"],
        &[C1, BAD, START_PUNCTUATION, END_PUNCTUATION, CURRENCY, "°µ"],
        &["ВГРС"],
    ],
    &[
        &["Г"],
        &["ў"],
        &["В"],
        &["Ђ"],
        &["В"],
        &[NOT_NEWLINE],
        &["A-Za-z "],
    ],
    &[&["Ã"], &["\u{a0}¡"]],
    &[&["a-z"], &[SPACE], &["ÃÂ"], &[" "]],
    &[&["a-z"], &["ÃÂ"], &[" "]],
    &[&[START, "ÃÂ"], &[" "]],
    &[
        &["a-z.,?!", END_PUNCTUATION],
        &["Â"],
        &[" ", START_PUNCTUATION, END_PUNCTUATION],
    ],
    &[&["β"], &["€"], &["™\u{a0}Ά\u{ad}®°"]],
    &[
        &["ΒΓΞΟ"],
        &[C1, BAD, START_PUNCTUATION, END_PUNCTUATION, CURRENCY, "°"],
        &["ΒΓΞΟ"],
    ],
    &[&["ā"], &["€"]],
];
