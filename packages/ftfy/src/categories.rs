//! The kinds of characters that ftfy's heuristic tells apart. A `-` between two characters means a range.

/// Characters that appear in many contexts.
pub const COMMON: &str = "\u{a0}\u{ad}·´–—―…’";

/// The C1 control characters, which only appear in garbled text.
pub const C1: &str = "\u{80}-\u{9f}";

/// Characters that nearly always come from garbled text.
pub const BAD: &str = "¦¤¨¬¯¸ƒˆˇ˘˛˜†‡‰⌐◊\u{fffd}ªº";

/// Characters used in legal texts.
pub const LAW: &str = "¶§";

/// Currency signs.
pub const CURRENCY: &str = "¢£¥₧€";

/// Punctuation before a word.
pub const START_PUNCTUATION: &str = "¡«¿©΄΅‘‚“„•‹\u{f8ff}";

/// Punctuation after a word.
pub const END_PUNCTUATION: &str = "®»˝”›™";

/// Characters used with numbers.
pub const NUMERIC: &str = "²³¹±¼½¾×µ÷⁄∂∆∏∑√∞∩∫≈≠≡≤≥№";

/// Letters that also appear in faces made of characters.
pub const KAOMOJI: &str = "Ò-ÖÙ-Üò-öø-üŐŌŪŲ°";

/// Accented capital letters.
pub const UPPER_ACCENTED: &str = "À-ÑØÜÝĂĀĄĆČĎĐĘĚĒĖĞĢİĪĶĹĽŁĻŃŇŅŒŘŚŞŠŢŤŮŰŸŹŻŽҐ";

/// Accented small letters.
pub const LOWER_ACCENTED: &str = "ßà-ñăąāćčďđęěēėğģįīķĺľłļœŕśşšťüźżžґﬁﬂ";

/// Capital letters of other alphabets.
pub const UPPER_COMMON: &str = "ÞΑ-ΩΆΈΉΊΌΎΏΪΫЁ-Я";

/// Small letters of other alphabets.
pub const LOWER_COMMON: &str = "α-ωάέήίΰа-џ";

/// Box drawing characters.
pub const BOX: &str = "│┌┐┘├┤┬┼═-╬▀▄█▌▐░▒▓";

/// What the first byte of a two-byte UTF-8 sequence turns into.
pub const UTF8_FIRST_OF_2: &str = "ĂÂÄĀÅÃÆĆČÇĎĐÉĚÊËĖÈĒĘÐĞĢÍÎÏİÌĪĶĹĻŁŃŇŅÑÓÔÖŐÒŌØÕŘŚŠŞŢÞÚÛÜŰÙŪŲŮÝŹŽŻß×ΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ\
    ΪΫάέήίВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ";

/// What the first byte of a three-byte UTF-8 sequence turns into.
pub const UTF8_FIRST_OF_3: &str =
    "áăâäàāąåãæćčçďéěêëėèēęęģíîïìīįķĺļŕźΰαβγδεζηθικλμνξοабвгдежзийклмноп";

/// What the first byte of a four-byte UTF-8 sequence turns into.
pub const UTF8_FIRST_OF_4: &str = "đðğóšπσру";

/// What the other bytes of a UTF-8 sequence turn into, or a space instead of byte A0.
pub const UTF8_CONTINUATION: &str = "\u{80}-¿ ĄÆĽŁØŖŚŠŞŤŸŹŽŻŒąæƒľłøŗśšşťźžżœˆˇ˘˛˜˝΄΅ΆΈΉΊΌΎΏЁЂЃЄЅІЇЈЉЊЋЌЎЏёђѓєѕіїјљњћќўџҐґ–—―‘\
    ’‚“”„†‡•…‰‹›€№™";

/// The same, without characters that are common in ordinary text.
pub const UTF8_CONTINUATION_STRICT: &str = "\u{80}-¿ĄÆĽŁØŖŚŠŞŤŸŹŽŻŒąæƒľłøŗśšşťźžżœˆˇ˘˛˜˝΄΅ΆΈΉΊΌΎΏЁЂЃЄЅІЇЈЉЊЋЌЎЏёђѓєѕіїјљњћќўџҐґ†‡‰‹›\
    €№™";
