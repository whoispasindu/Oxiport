//! Translated from `serbian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x208222000000000000000000000000, &[]);

const G_SA: Grouping = Grouping::new(0x0, &['ć', 'č', 'đ', 'š', 'ž']);

const G_CA: Grouping = Grouping::new(
    0x45d7ddc000000000000000000000000,
    &['ć', 'č', 'đ', 'š', 'ž'],
);

const G_RG: Grouping = Grouping::new(0x40000000000000000000000000000, &[]);

const A_0: &[Among] = &[
    Among::new("а", 1, -1, 1),
    Among::new("б", 1, -1, 2),
    Among::new("в", 1, -1, 3),
    Among::new("г", 1, -1, 4),
    Among::new("д", 1, -1, 5),
    Among::new("е", 1, -1, 7),
    Among::new("ж", 1, -1, 8),
    Among::new("з", 1, -1, 9),
    Among::new("и", 1, -1, 10),
    Among::new("к", 1, -1, 12),
    Among::new("л", 1, -1, 13),
    Among::new("м", 1, -1, 15),
    Among::new("н", 1, -1, 16),
    Among::new("о", 1, -1, 18),
    Among::new("п", 1, -1, 19),
    Among::new("р", 1, -1, 20),
    Among::new("с", 1, -1, 21),
    Among::new("т", 1, -1, 22),
    Among::new("у", 1, -1, 24),
    Among::new("ф", 1, -1, 25),
    Among::new("х", 1, -1, 26),
    Among::new("ц", 1, -1, 27),
    Among::new("ч", 1, -1, 28),
    Among::new("ш", 1, -1, 30),
    Among::new("ђ", 1, -1, 6),
    Among::new("ј", 1, -1, 11),
    Among::new("љ", 1, -1, 14),
    Among::new("њ", 1, -1, 17),
    Among::new("ћ", 1, -1, 23),
    Among::new("џ", 1, -1, 29),
];

const AS_0: &[&str] = &[
    "a", "b", "v", "g", "d", "đ", "e", "ž", "z", "i", "j", "k", "l", "lj", "m", "n", "nj", "o",
    "p", "r", "s", "t", "ć", "u", "f", "h", "c", "č", "dž", "š",
];

const A_1: &[Among] = &[
    Among::new("daba", 4, -1, 73),
    Among::new("ajaca", 5, -1, 12),
    Among::new("ejaca", 5, -1, 14),
    Among::new("ljaca", 5, -1, 13),
    Among::new("njaca", 5, -1, 85),
    Among::new("ojaca", 5, -1, 15),
    Among::new("alaca", 5, -1, 82),
    Among::new("elaca", 5, -1, 83),
    Among::new("olaca", 5, -1, 84),
    Among::new("maca", 4, -1, 75),
    Among::new("naca", 4, -1, 76),
    Among::new("raca", 4, -1, 81),
    Among::new("saca", 4, -1, 80),
    Among::new("vaca", 4, -1, 79),
    Among::new("šaca", 4, -1, 18),
    Among::new("aoca", 4, -1, 82),
    Among::new("acaka", 5, -1, 55),
    Among::new("ajaka", 5, -1, 16),
    Among::new("ojaka", 5, -1, 17),
    Among::new("anaka", 5, -1, 78),
    Among::new("ataka", 5, -1, 58),
    Among::new("etaka", 5, -1, 59),
    Among::new("itaka", 5, -1, 60),
    Among::new("otaka", 5, -1, 61),
    Among::new("utaka", 5, -1, 62),
    Among::new("ačaka", 5, -1, 54),
    Among::new("esama", 5, -1, 67),
    Among::new("izama", 5, -1, 87),
    Among::new("jacima", 6, -1, 5),
    Among::new("nicima", 6, -1, 23),
    Among::new("ticima", 6, -1, 24),
    Among::new("teticima", 8, 30, 21),
    Among::new("zicima", 6, -1, 25),
    Among::new("atcima", 6, -1, 58),
    Among::new("utcima", 6, -1, 62),
    Among::new("čcima", 5, -1, 74),
    Among::new("pesima", 6, -1, 2),
    Among::new("inzima", 6, -1, 19),
    Among::new("lozima", 6, -1, 1),
    Among::new("metara", 6, -1, 68),
    Among::new("centara", 7, -1, 69),
    Among::new("istara", 6, -1, 70),
    Among::new("ekata", 5, -1, 86),
    Among::new("anata", 5, -1, 53),
    Among::new("nstava", 6, -1, 22),
    Among::new("kustava", 7, -1, 29),
    Among::new("ajac", 4, -1, 12),
    Among::new("ejac", 4, -1, 14),
    Among::new("ljac", 4, -1, 13),
    Among::new("njac", 4, -1, 85),
    Among::new("anjac", 5, 49, 11),
    Among::new("ojac", 4, -1, 15),
    Among::new("alac", 4, -1, 82),
    Among::new("elac", 4, -1, 83),
    Among::new("olac", 4, -1, 84),
    Among::new("mac", 3, -1, 75),
    Among::new("nac", 3, -1, 76),
    Among::new("rac", 3, -1, 81),
    Among::new("sac", 3, -1, 80),
    Among::new("vac", 3, -1, 79),
    Among::new("šac", 3, -1, 18),
    Among::new("jebe", 4, -1, 88),
    Among::new("olce", 4, -1, 84),
    Among::new("kuse", 4, -1, 27),
    Among::new("rave", 4, -1, 42),
    Among::new("save", 4, -1, 52),
    Among::new("šave", 4, -1, 51),
    Among::new("baci", 4, -1, 89),
    Among::new("jaci", 4, -1, 5),
    Among::new("tvenici", 7, -1, 20),
    Among::new("snici", 5, -1, 26),
    Among::new("tetici", 6, -1, 21),
    Among::new("bojci", 5, -1, 4),
    Among::new("vojci", 5, -1, 3),
    Among::new("ojsci", 5, -1, 66),
    Among::new("atci", 4, -1, 58),
    Among::new("itci", 4, -1, 60),
    Among::new("utci", 4, -1, 62),
    Among::new("čci", 3, -1, 74),
    Among::new("pesi", 4, -1, 2),
    Among::new("inzi", 4, -1, 19),
    Among::new("lozi", 4, -1, 1),
    Among::new("acak", 4, -1, 55),
    Among::new("usak", 4, -1, 57),
    Among::new("atak", 4, -1, 58),
    Among::new("etak", 4, -1, 59),
    Among::new("itak", 4, -1, 60),
    Among::new("otak", 4, -1, 61),
    Among::new("utak", 4, -1, 62),
    Among::new("ačak", 4, -1, 54),
    Among::new("ušak", 4, -1, 56),
    Among::new("izam", 4, -1, 87),
    Among::new("tican", 5, -1, 65),
    Among::new("cajan", 5, -1, 7),
    Among::new("čajan", 5, -1, 6),
    Among::new("voljan", 6, -1, 77),
    Among::new("eskan", 5, -1, 63),
    Among::new("alan", 4, -1, 40),
    Among::new("bilan", 5, -1, 33),
    Among::new("gilan", 5, -1, 37),
    Among::new("nilan", 5, -1, 39),
    Among::new("rilan", 5, -1, 38),
    Among::new("silan", 5, -1, 36),
    Among::new("tilan", 5, -1, 34),
    Among::new("avilan", 6, -1, 35),
    Among::new("laran", 5, -1, 9),
    Among::new("eran", 4, -1, 8),
    Among::new("asan", 4, -1, 91),
    Among::new("esan", 4, -1, 10),
    Among::new("dusan", 5, -1, 31),
    Among::new("kusan", 5, -1, 28),
    Among::new("atan", 4, -1, 47),
    Among::new("pletan", 6, -1, 50),
    Among::new("tetan", 5, -1, 49),
    Among::new("antan", 5, -1, 32),
    Among::new("pravan", 6, -1, 44),
    Among::new("stavan", 6, -1, 43),
    Among::new("sivan", 5, -1, 46),
    Among::new("tivan", 5, -1, 45),
    Among::new("ozan", 4, -1, 41),
    Among::new("tičan", 5, -1, 64),
    Among::new("ašan", 4, -1, 90),
    Among::new("dušan", 5, -1, 30),
    Among::new("metar", 5, -1, 68),
    Among::new("centar", 6, -1, 69),
    Among::new("istar", 5, -1, 70),
    Among::new("ekat", 4, -1, 86),
    Among::new("enat", 4, -1, 48),
    Among::new("oscu", 4, -1, 72),
    Among::new("ošću", 4, -1, 71),
];

const A_2: &[Among] = &[
    Among::new("aca", 3, -1, 124),
    Among::new("eca", 3, -1, 125),
    Among::new("uca", 3, -1, 126),
    Among::new("ga", 2, -1, 20),
    Among::new("acega", 5, 3, 124),
    Among::new("ecega", 5, 3, 125),
    Among::new("ucega", 5, 3, 126),
    Among::new("anjijega", 8, 3, 84),
    Among::new("enjijega", 8, 3, 85),
    Among::new("snjijega", 8, 3, 122),
    Among::new("šnjijega", 8, 3, 86),
    Among::new("kijega", 6, 3, 95),
    Among::new("skijega", 7, 11, 1),
    Among::new("škijega", 7, 11, 2),
    Among::new("elijega", 7, 3, 83),
    Among::new("nijega", 6, 3, 13),
    Among::new("osijega", 7, 3, 123),
    Among::new("atijega", 7, 3, 120),
    Among::new("evitijega", 9, 3, 92),
    Among::new("ovitijega", 9, 3, 93),
    Among::new("astijega", 8, 3, 94),
    Among::new("avijega", 7, 3, 77),
    Among::new("evijega", 7, 3, 78),
    Among::new("ivijega", 7, 3, 79),
    Among::new("ovijega", 7, 3, 80),
    Among::new("ošijega", 7, 3, 91),
    Among::new("anjega", 6, 3, 84),
    Among::new("enjega", 6, 3, 85),
    Among::new("snjega", 6, 3, 122),
    Among::new("šnjega", 6, 3, 86),
    Among::new("kega", 4, 3, 95),
    Among::new("skega", 5, 30, 1),
    Among::new("škega", 5, 30, 2),
    Among::new("elega", 5, 3, 83),
    Among::new("nega", 4, 3, 13),
    Among::new("anega", 5, 34, 10),
    Among::new("enega", 5, 34, 87),
    Among::new("snega", 5, 34, 159),
    Among::new("šnega", 5, 34, 88),
    Among::new("osega", 5, 3, 123),
    Among::new("atega", 5, 3, 120),
    Among::new("evitega", 7, 3, 92),
    Among::new("ovitega", 7, 3, 93),
    Among::new("astega", 6, 3, 94),
    Among::new("avega", 5, 3, 77),
    Among::new("evega", 5, 3, 78),
    Among::new("ivega", 5, 3, 79),
    Among::new("ovega", 5, 3, 80),
    Among::new("aćega", 5, 3, 14),
    Among::new("ećega", 5, 3, 15),
    Among::new("ućega", 5, 3, 16),
    Among::new("ošega", 5, 3, 91),
    Among::new("acoga", 5, 3, 124),
    Among::new("ecoga", 5, 3, 125),
    Among::new("ucoga", 5, 3, 126),
    Among::new("anjoga", 6, 3, 84),
    Among::new("enjoga", 6, 3, 85),
    Among::new("snjoga", 6, 3, 122),
    Among::new("šnjoga", 6, 3, 86),
    Among::new("koga", 4, 3, 95),
    Among::new("skoga", 5, 59, 1),
    Among::new("škoga", 5, 59, 2),
    Among::new("loga", 4, 3, 19),
    Among::new("eloga", 5, 62, 83),
    Among::new("noga", 4, 3, 13),
    Among::new("cinoga", 6, 64, 137),
    Among::new("činoga", 6, 64, 89),
    Among::new("osoga", 5, 3, 123),
    Among::new("atoga", 5, 3, 120),
    Among::new("evitoga", 7, 3, 92),
    Among::new("ovitoga", 7, 3, 93),
    Among::new("astoga", 6, 3, 94),
    Among::new("avoga", 5, 3, 77),
    Among::new("evoga", 5, 3, 78),
    Among::new("ivoga", 5, 3, 79),
    Among::new("ovoga", 5, 3, 80),
    Among::new("aćoga", 5, 3, 14),
    Among::new("ećoga", 5, 3, 15),
    Among::new("ućoga", 5, 3, 16),
    Among::new("ošoga", 5, 3, 91),
    Among::new("uga", 3, 3, 18),
    Among::new("aja", 3, -1, 109),
    Among::new("caja", 4, 81, 26),
    Among::new("laja", 4, 81, 30),
    Among::new("raja", 4, 81, 31),
    Among::new("ćaja", 4, 81, 28),
    Among::new("čaja", 4, 81, 27),
    Among::new("đaja", 4, 81, 29),
    Among::new("bija", 4, -1, 32),
    Among::new("cija", 4, -1, 33),
    Among::new("dija", 4, -1, 34),
    Among::new("fija", 4, -1, 40),
    Among::new("gija", 4, -1, 39),
    Among::new("anjija", 6, -1, 84),
    Among::new("enjija", 6, -1, 85),
    Among::new("snjija", 6, -1, 122),
    Among::new("šnjija", 6, -1, 86),
    Among::new("kija", 4, -1, 95),
    Among::new("skija", 5, 97, 1),
    Among::new("škija", 5, 97, 2),
    Among::new("lija", 4, -1, 24),
    Among::new("elija", 5, 100, 83),
    Among::new("mija", 4, -1, 37),
    Among::new("nija", 4, -1, 13),
    Among::new("ganija", 6, 103, 9),
    Among::new("manija", 6, 103, 6),
    Among::new("panija", 6, 103, 7),
    Among::new("ranija", 6, 103, 8),
    Among::new("tanija", 6, 103, 5),
    Among::new("pija", 4, -1, 41),
    Among::new("rija", 4, -1, 42),
    Among::new("rarija", 6, 110, 21),
    Among::new("sija", 4, -1, 23),
    Among::new("osija", 5, 112, 123),
    Among::new("tija", 4, -1, 44),
    Among::new("atija", 5, 114, 120),
    Among::new("evitija", 7, 114, 92),
    Among::new("ovitija", 7, 114, 93),
    Among::new("otija", 5, 114, 22),
    Among::new("astija", 6, 114, 94),
    Among::new("avija", 5, -1, 77),
    Among::new("evija", 5, -1, 78),
    Among::new("ivija", 5, -1, 79),
    Among::new("ovija", 5, -1, 80),
    Among::new("zija", 4, -1, 45),
    Among::new("ošija", 5, -1, 91),
    Among::new("žija", 4, -1, 38),
    Among::new("anja", 4, -1, 84),
    Among::new("enja", 4, -1, 85),
    Among::new("snja", 4, -1, 122),
    Among::new("šnja", 4, -1, 86),
    Among::new("ka", 2, -1, 95),
    Among::new("ska", 3, 131, 1),
    Among::new("ška", 3, 131, 2),
    Among::new("ala", 3, -1, 104),
    Among::new("acala", 5, 134, 128),
    Among::new("astajala", 8, 134, 106),
    Among::new("istajala", 8, 134, 107),
    Among::new("ostajala", 8, 134, 108),
    Among::new("ijala", 5, 134, 47),
    Among::new("injala", 6, 134, 114),
    Among::new("nala", 4, 134, 46),
    Among::new("irala", 5, 134, 100),
    Among::new("urala", 5, 134, 105),
    Among::new("tala", 4, 134, 113),
    Among::new("astala", 6, 144, 110),
    Among::new("istala", 6, 144, 111),
    Among::new("ostala", 6, 144, 112),
    Among::new("avala", 5, 134, 97),
    Among::new("evala", 5, 134, 96),
    Among::new("ivala", 5, 134, 98),
    Among::new("ovala", 5, 134, 76),
    Among::new("uvala", 5, 134, 99),
    Among::new("ačala", 5, 134, 102),
    Among::new("ela", 3, -1, 83),
    Among::new("ila", 3, -1, 116),
    Among::new("acila", 5, 155, 124),
    Among::new("lucila", 6, 155, 121),
    Among::new("nila", 4, 155, 103),
    Among::new("astanila", 8, 158, 110),
    Among::new("istanila", 8, 158, 111),
    Among::new("ostanila", 8, 158, 112),
    Among::new("rosila", 6, 155, 127),
    Among::new("jetila", 6, 155, 118),
    Among::new("ozila", 5, 155, 48),
    Among::new("ačila", 5, 155, 101),
    Among::new("lučila", 6, 155, 117),
    Among::new("rošila", 6, 155, 90),
    Among::new("ola", 3, -1, 50),
    Among::new("asla", 4, -1, 115),
    Among::new("nula", 4, -1, 13),
    Among::new("gama", 4, -1, 20),
    Among::new("logama", 6, 171, 19),
    Among::new("ugama", 5, 171, 18),
    Among::new("ajama", 5, -1, 109),
    Among::new("cajama", 6, 174, 26),
    Among::new("lajama", 6, 174, 30),
    Among::new("rajama", 6, 174, 31),
    Among::new("ćajama", 6, 174, 28),
    Among::new("čajama", 6, 174, 27),
    Among::new("đajama", 6, 174, 29),
    Among::new("bijama", 6, -1, 32),
    Among::new("cijama", 6, -1, 33),
    Among::new("dijama", 6, -1, 34),
    Among::new("fijama", 6, -1, 40),
    Among::new("gijama", 6, -1, 39),
    Among::new("lijama", 6, -1, 35),
    Among::new("mijama", 6, -1, 37),
    Among::new("nijama", 6, -1, 36),
    Among::new("ganijama", 8, 188, 9),
    Among::new("manijama", 8, 188, 6),
    Among::new("panijama", 8, 188, 7),
    Among::new("ranijama", 8, 188, 8),
    Among::new("tanijama", 8, 188, 5),
    Among::new("pijama", 6, -1, 41),
    Among::new("rijama", 6, -1, 42),
    Among::new("sijama", 6, -1, 43),
    Among::new("tijama", 6, -1, 44),
    Among::new("zijama", 6, -1, 45),
    Among::new("žijama", 6, -1, 38),
    Among::new("alama", 5, -1, 104),
    Among::new("ijalama", 7, 200, 47),
    Among::new("nalama", 6, 200, 46),
    Among::new("elama", 5, -1, 119),
    Among::new("ilama", 5, -1, 116),
    Among::new("ramama", 6, -1, 52),
    Among::new("lemama", 6, -1, 51),
    Among::new("inama", 5, -1, 11),
    Among::new("cinama", 6, 207, 137),
    Among::new("činama", 6, 207, 89),
    Among::new("rama", 4, -1, 52),
    Among::new("arama", 5, 210, 53),
    Among::new("drama", 5, 210, 54),
    Among::new("erama", 5, 210, 55),
    Among::new("orama", 5, 210, 56),
    Among::new("basama", 6, -1, 135),
    Among::new("gasama", 6, -1, 131),
    Among::new("jasama", 6, -1, 129),
    Among::new("kasama", 6, -1, 133),
    Among::new("nasama", 6, -1, 132),
    Among::new("tasama", 6, -1, 130),
    Among::new("vasama", 6, -1, 134),
    Among::new("esama", 5, -1, 152),
    Among::new("isama", 5, -1, 154),
    Among::new("etama", 5, -1, 70),
    Among::new("estama", 6, -1, 71),
    Among::new("istama", 6, -1, 72),
    Among::new("kstama", 6, -1, 73),
    Among::new("ostama", 6, -1, 74),
    Among::new("avama", 5, -1, 77),
    Among::new("evama", 5, -1, 78),
    Among::new("ivama", 5, -1, 79),
    Among::new("bašama", 6, -1, 63),
    Among::new("gašama", 6, -1, 64),
    Among::new("jašama", 6, -1, 61),
    Among::new("kašama", 6, -1, 62),
    Among::new("našama", 6, -1, 60),
    Among::new("tašama", 6, -1, 59),
    Among::new("vašama", 6, -1, 65),
    Among::new("ešama", 5, -1, 66),
    Among::new("išama", 5, -1, 67),
    Among::new("lema", 4, -1, 51),
    Among::new("acima", 5, -1, 124),
    Among::new("ecima", 5, -1, 125),
    Among::new("ucima", 5, -1, 126),
    Among::new("ajima", 5, -1, 109),
    Among::new("cajima", 6, 245, 26),
    Among::new("lajima", 6, 245, 30),
    Among::new("rajima", 6, 245, 31),
    Among::new("ćajima", 6, 245, 28),
    Among::new("čajima", 6, 245, 27),
    Among::new("đajima", 6, 245, 29),
    Among::new("bijima", 6, -1, 32),
    Among::new("cijima", 6, -1, 33),
    Among::new("dijima", 6, -1, 34),
    Among::new("fijima", 6, -1, 40),
    Among::new("gijima", 6, -1, 39),
    Among::new("anjijima", 8, -1, 84),
    Among::new("enjijima", 8, -1, 85),
    Among::new("snjijima", 8, -1, 122),
    Among::new("šnjijima", 8, -1, 86),
    Among::new("kijima", 6, -1, 95),
    Among::new("skijima", 7, 261, 1),
    Among::new("škijima", 7, 261, 2),
    Among::new("lijima", 6, -1, 35),
    Among::new("elijima", 7, 264, 83),
    Among::new("mijima", 6, -1, 37),
    Among::new("nijima", 6, -1, 13),
    Among::new("ganijima", 8, 267, 9),
    Among::new("manijima", 8, 267, 6),
    Among::new("panijima", 8, 267, 7),
    Among::new("ranijima", 8, 267, 8),
    Among::new("tanijima", 8, 267, 5),
    Among::new("pijima", 6, -1, 41),
    Among::new("rijima", 6, -1, 42),
    Among::new("sijima", 6, -1, 43),
    Among::new("osijima", 7, 275, 123),
    Among::new("tijima", 6, -1, 44),
    Among::new("atijima", 7, 277, 120),
    Among::new("evitijima", 9, 277, 92),
    Among::new("ovitijima", 9, 277, 93),
    Among::new("astijima", 8, 277, 94),
    Among::new("avijima", 7, -1, 77),
    Among::new("evijima", 7, -1, 78),
    Among::new("ivijima", 7, -1, 79),
    Among::new("ovijima", 7, -1, 80),
    Among::new("zijima", 6, -1, 45),
    Among::new("ošijima", 7, -1, 91),
    Among::new("žijima", 6, -1, 38),
    Among::new("anjima", 6, -1, 84),
    Among::new("enjima", 6, -1, 85),
    Among::new("snjima", 6, -1, 122),
    Among::new("šnjima", 6, -1, 86),
    Among::new("kima", 4, -1, 95),
    Among::new("skima", 5, 293, 1),
    Among::new("škima", 5, 293, 2),
    Among::new("alima", 5, -1, 104),
    Among::new("ijalima", 7, 296, 47),
    Among::new("nalima", 6, 296, 46),
    Among::new("elima", 5, -1, 83),
    Among::new("ilima", 5, -1, 116),
    Among::new("ozilima", 7, 300, 48),
    Among::new("olima", 5, -1, 50),
    Among::new("lemima", 6, -1, 51),
    Among::new("nima", 4, -1, 13),
    Among::new("anima", 5, 304, 10),
    Among::new("inima", 5, 304, 11),
    Among::new("cinima", 6, 306, 137),
    Among::new("činima", 6, 306, 89),
    Among::new("onima", 5, 304, 12),
    Among::new("arima", 5, -1, 53),
    Among::new("drima", 5, -1, 54),
    Among::new("erima", 5, -1, 55),
    Among::new("orima", 5, -1, 56),
    Among::new("basima", 6, -1, 135),
    Among::new("gasima", 6, -1, 131),
    Among::new("jasima", 6, -1, 129),
    Among::new("kasima", 6, -1, 133),
    Among::new("nasima", 6, -1, 132),
    Among::new("tasima", 6, -1, 130),
    Among::new("vasima", 6, -1, 134),
    Among::new("esima", 5, -1, 57),
    Among::new("isima", 5, -1, 58),
    Among::new("osima", 5, -1, 123),
    Among::new("atima", 5, -1, 120),
    Among::new("ikatima", 7, 324, 68),
    Among::new("latima", 6, 324, 69),
    Among::new("etima", 5, -1, 70),
    Among::new("evitima", 7, -1, 92),
    Among::new("ovitima", 7, -1, 93),
    Among::new("astima", 6, -1, 94),
    Among::new("estima", 6, -1, 71),
    Among::new("istima", 6, -1, 72),
    Among::new("kstima", 6, -1, 73),
    Among::new("ostima", 6, -1, 74),
    Among::new("ištima", 6, -1, 75),
    Among::new("avima", 5, -1, 77),
    Among::new("evima", 5, -1, 78),
    Among::new("ajevima", 7, 337, 109),
    Among::new("cajevima", 8, 338, 26),
    Among::new("lajevima", 8, 338, 30),
    Among::new("rajevima", 8, 338, 31),
    Among::new("ćajevima", 8, 338, 28),
    Among::new("čajevima", 8, 338, 27),
    Among::new("đajevima", 8, 338, 29),
    Among::new("ivima", 5, -1, 79),
    Among::new("ovima", 5, -1, 80),
    Among::new("govima", 6, 346, 20),
    Among::new("ugovima", 7, 347, 17),
    Among::new("lovima", 6, 346, 82),
    Among::new("olovima", 7, 349, 49),
    Among::new("movima", 6, 346, 81),
    Among::new("onovima", 7, 346, 12),
    Among::new("stvima", 6, -1, 3),
    Among::new("štvima", 6, -1, 4),
    Among::new("aćima", 5, -1, 14),
    Among::new("ećima", 5, -1, 15),
    Among::new("ućima", 5, -1, 16),
    Among::new("bašima", 6, -1, 63),
    Among::new("gašima", 6, -1, 64),
    Among::new("jašima", 6, -1, 61),
    Among::new("kašima", 6, -1, 62),
    Among::new("našima", 6, -1, 60),
    Among::new("tašima", 6, -1, 59),
    Among::new("vašima", 6, -1, 65),
    Among::new("ešima", 5, -1, 66),
    Among::new("išima", 5, -1, 67),
    Among::new("ošima", 5, -1, 91),
    Among::new("na", 2, -1, 13),
    Among::new("ana", 3, 368, 10),
    Among::new("acana", 5, 369, 128),
    Among::new("urana", 5, 369, 105),
    Among::new("tana", 4, 369, 113),
    Among::new("avana", 5, 369, 97),
    Among::new("evana", 5, 369, 96),
    Among::new("ivana", 5, 369, 98),
    Among::new("uvana", 5, 369, 99),
    Among::new("ačana", 5, 369, 102),
    Among::new("acena", 5, 368, 124),
    Among::new("lucena", 6, 368, 121),
    Among::new("ačena", 5, 368, 101),
    Among::new("lučena", 6, 368, 117),
    Among::new("ina", 3, 368, 11),
    Among::new("cina", 4, 382, 137),
    Among::new("anina", 5, 382, 10),
    Among::new("čina", 4, 382, 89),
    Among::new("ona", 3, 368, 12),
    Among::new("ara", 3, -1, 53),
    Among::new("dra", 3, -1, 54),
    Among::new("era", 3, -1, 55),
    Among::new("ora", 3, -1, 56),
    Among::new("basa", 4, -1, 135),
    Among::new("gasa", 4, -1, 131),
    Among::new("jasa", 4, -1, 129),
    Among::new("kasa", 4, -1, 133),
    Among::new("nasa", 4, -1, 132),
    Among::new("tasa", 4, -1, 130),
    Among::new("vasa", 4, -1, 134),
    Among::new("esa", 3, -1, 57),
    Among::new("isa", 3, -1, 58),
    Among::new("osa", 3, -1, 123),
    Among::new("ata", 3, -1, 120),
    Among::new("ikata", 5, 401, 68),
    Among::new("lata", 4, 401, 69),
    Among::new("eta", 3, -1, 70),
    Among::new("evita", 5, -1, 92),
    Among::new("ovita", 5, -1, 93),
    Among::new("asta", 4, -1, 94),
    Among::new("esta", 4, -1, 71),
    Among::new("ista", 4, -1, 72),
    Among::new("ksta", 4, -1, 73),
    Among::new("osta", 4, -1, 74),
    Among::new("nuta", 4, -1, 13),
    Among::new("išta", 4, -1, 75),
    Among::new("ava", 3, -1, 77),
    Among::new("eva", 3, -1, 78),
    Among::new("ajeva", 5, 415, 109),
    Among::new("cajeva", 6, 416, 26),
    Among::new("lajeva", 6, 416, 30),
    Among::new("rajeva", 6, 416, 31),
    Among::new("ćajeva", 6, 416, 28),
    Among::new("čajeva", 6, 416, 27),
    Among::new("đajeva", 6, 416, 29),
    Among::new("iva", 3, -1, 79),
    Among::new("ova", 3, -1, 80),
    Among::new("gova", 4, 424, 20),
    Among::new("ugova", 5, 425, 17),
    Among::new("lova", 4, 424, 82),
    Among::new("olova", 5, 427, 49),
    Among::new("mova", 4, 424, 81),
    Among::new("onova", 5, 424, 12),
    Among::new("stva", 4, -1, 3),
    Among::new("štva", 4, -1, 4),
    Among::new("aća", 3, -1, 14),
    Among::new("eća", 3, -1, 15),
    Among::new("uća", 3, -1, 16),
    Among::new("baša", 4, -1, 63),
    Among::new("gaša", 4, -1, 64),
    Among::new("jaša", 4, -1, 61),
    Among::new("kaša", 4, -1, 62),
    Among::new("naša", 4, -1, 60),
    Among::new("taša", 4, -1, 59),
    Among::new("vaša", 4, -1, 65),
    Among::new("eša", 3, -1, 66),
    Among::new("iša", 3, -1, 67),
    Among::new("oša", 3, -1, 91),
    Among::new("ace", 3, -1, 124),
    Among::new("ece", 3, -1, 125),
    Among::new("uce", 3, -1, 126),
    Among::new("luce", 4, 448, 121),
    Among::new("astade", 6, -1, 110),
    Among::new("istade", 6, -1, 111),
    Among::new("ostade", 6, -1, 112),
    Among::new("ge", 2, -1, 20),
    Among::new("loge", 4, 453, 19),
    Among::new("uge", 3, 453, 18),
    Among::new("aje", 3, -1, 104),
    Among::new("caje", 4, 456, 26),
    Among::new("laje", 4, 456, 30),
    Among::new("raje", 4, 456, 31),
    Among::new("astaje", 6, 456, 106),
    Among::new("istaje", 6, 456, 107),
    Among::new("ostaje", 6, 456, 108),
    Among::new("ćaje", 4, 456, 28),
    Among::new("čaje", 4, 456, 27),
    Among::new("đaje", 4, 456, 29),
    Among::new("ije", 3, -1, 116),
    Among::new("bije", 4, 466, 32),
    Among::new("cije", 4, 466, 33),
    Among::new("dije", 4, 466, 34),
    Among::new("fije", 4, 466, 40),
    Among::new("gije", 4, 466, 39),
    Among::new("anjije", 6, 466, 84),
    Among::new("enjije", 6, 466, 85),
    Among::new("snjije", 6, 466, 122),
    Among::new("šnjije", 6, 466, 86),
    Among::new("kije", 4, 466, 95),
    Among::new("skije", 5, 476, 1),
    Among::new("škije", 5, 476, 2),
    Among::new("lije", 4, 466, 35),
    Among::new("elije", 5, 479, 83),
    Among::new("mije", 4, 466, 37),
    Among::new("nije", 4, 466, 13),
    Among::new("ganije", 6, 482, 9),
    Among::new("manije", 6, 482, 6),
    Among::new("panije", 6, 482, 7),
    Among::new("ranije", 6, 482, 8),
    Among::new("tanije", 6, 482, 5),
    Among::new("pije", 4, 466, 41),
    Among::new("rije", 4, 466, 42),
    Among::new("sije", 4, 466, 43),
    Among::new("osije", 5, 490, 123),
    Among::new("tije", 4, 466, 44),
    Among::new("atije", 5, 492, 120),
    Among::new("evitije", 7, 492, 92),
    Among::new("ovitije", 7, 492, 93),
    Among::new("astije", 6, 492, 94),
    Among::new("avije", 5, 466, 77),
    Among::new("evije", 5, 466, 78),
    Among::new("ivije", 5, 466, 79),
    Among::new("ovije", 5, 466, 80),
    Among::new("zije", 4, 466, 45),
    Among::new("ošije", 5, 466, 91),
    Among::new("žije", 4, 466, 38),
    Among::new("anje", 4, -1, 84),
    Among::new("enje", 4, -1, 85),
    Among::new("snje", 4, -1, 122),
    Among::new("šnje", 4, -1, 86),
    Among::new("uje", 3, -1, 25),
    Among::new("lucuje", 6, 508, 121),
    Among::new("iruje", 5, 508, 100),
    Among::new("lučuje", 6, 508, 117),
    Among::new("ke", 2, -1, 95),
    Among::new("ske", 3, 512, 1),
    Among::new("ške", 3, 512, 2),
    Among::new("ale", 3, -1, 104),
    Among::new("acale", 5, 515, 128),
    Among::new("astajale", 8, 515, 106),
    Among::new("istajale", 8, 515, 107),
    Among::new("ostajale", 8, 515, 108),
    Among::new("ijale", 5, 515, 47),
    Among::new("injale", 6, 515, 114),
    Among::new("nale", 4, 515, 46),
    Among::new("irale", 5, 515, 100),
    Among::new("urale", 5, 515, 105),
    Among::new("tale", 4, 515, 113),
    Among::new("astale", 6, 525, 110),
    Among::new("istale", 6, 525, 111),
    Among::new("ostale", 6, 525, 112),
    Among::new("avale", 5, 515, 97),
    Among::new("evale", 5, 515, 96),
    Among::new("ivale", 5, 515, 98),
    Among::new("ovale", 5, 515, 76),
    Among::new("uvale", 5, 515, 99),
    Among::new("ačale", 5, 515, 102),
    Among::new("ele", 3, -1, 83),
    Among::new("ile", 3, -1, 116),
    Among::new("acile", 5, 536, 124),
    Among::new("lucile", 6, 536, 121),
    Among::new("nile", 4, 536, 103),
    Among::new("rosile", 6, 536, 127),
    Among::new("jetile", 6, 536, 118),
    Among::new("ozile", 5, 536, 48),
    Among::new("ačile", 5, 536, 101),
    Among::new("lučile", 6, 536, 117),
    Among::new("rošile", 6, 536, 90),
    Among::new("ole", 3, -1, 50),
    Among::new("asle", 4, -1, 115),
    Among::new("nule", 4, -1, 13),
    Among::new("rame", 4, -1, 52),
    Among::new("leme", 4, -1, 51),
    Among::new("acome", 5, -1, 124),
    Among::new("ecome", 5, -1, 125),
    Among::new("ucome", 5, -1, 126),
    Among::new("anjome", 6, -1, 84),
    Among::new("enjome", 6, -1, 85),
    Among::new("snjome", 6, -1, 122),
    Among::new("šnjome", 6, -1, 86),
    Among::new("kome", 4, -1, 95),
    Among::new("skome", 5, 558, 1),
    Among::new("škome", 5, 558, 2),
    Among::new("elome", 5, -1, 83),
    Among::new("nome", 4, -1, 13),
    Among::new("cinome", 6, 562, 137),
    Among::new("činome", 6, 562, 89),
    Among::new("osome", 5, -1, 123),
    Among::new("atome", 5, -1, 120),
    Among::new("evitome", 7, -1, 92),
    Among::new("ovitome", 7, -1, 93),
    Among::new("astome", 6, -1, 94),
    Among::new("avome", 5, -1, 77),
    Among::new("evome", 5, -1, 78),
    Among::new("ivome", 5, -1, 79),
    Among::new("ovome", 5, -1, 80),
    Among::new("aćome", 5, -1, 14),
    Among::new("ećome", 5, -1, 15),
    Among::new("ućome", 5, -1, 16),
    Among::new("ošome", 5, -1, 91),
    Among::new("ne", 2, -1, 13),
    Among::new("ane", 3, 578, 10),
    Among::new("acane", 5, 579, 128),
    Among::new("urane", 5, 579, 105),
    Among::new("tane", 4, 579, 113),
    Among::new("astane", 6, 582, 110),
    Among::new("istane", 6, 582, 111),
    Among::new("ostane", 6, 582, 112),
    Among::new("avane", 5, 579, 97),
    Among::new("evane", 5, 579, 96),
    Among::new("ivane", 5, 579, 98),
    Among::new("uvane", 5, 579, 99),
    Among::new("ačane", 5, 579, 102),
    Among::new("acene", 5, 578, 124),
    Among::new("lucene", 6, 578, 121),
    Among::new("ačene", 5, 578, 101),
    Among::new("lučene", 6, 578, 117),
    Among::new("ine", 3, 578, 11),
    Among::new("cine", 4, 595, 137),
    Among::new("anine", 5, 595, 10),
    Among::new("čine", 4, 595, 89),
    Among::new("one", 3, 578, 12),
    Among::new("are", 3, -1, 53),
    Among::new("dre", 3, -1, 54),
    Among::new("ere", 3, -1, 55),
    Among::new("ore", 3, -1, 56),
    Among::new("ase", 3, -1, 161),
    Among::new("base", 4, 604, 135),
    Among::new("acase", 5, 604, 128),
    Among::new("gase", 4, 604, 131),
    Among::new("jase", 4, 604, 129),
    Among::new("astajase", 8, 608, 138),
    Among::new("istajase", 8, 608, 139),
    Among::new("ostajase", 8, 608, 140),
    Among::new("injase", 6, 608, 150),
    Among::new("kase", 4, 604, 133),
    Among::new("nase", 4, 604, 132),
    Among::new("irase", 5, 604, 155),
    Among::new("urase", 5, 604, 156),
    Among::new("tase", 4, 604, 130),
    Among::new("vase", 4, 604, 134),
    Among::new("avase", 5, 618, 144),
    Among::new("evase", 5, 618, 145),
    Among::new("ivase", 5, 618, 146),
    Among::new("ovase", 5, 618, 148),
    Among::new("uvase", 5, 618, 147),
    Among::new("ese", 3, -1, 57),
    Among::new("ise", 3, -1, 58),
    Among::new("acise", 5, 625, 124),
    Among::new("lucise", 6, 625, 121),
    Among::new("rosise", 6, 625, 127),
    Among::new("jetise", 6, 625, 149),
    Among::new("ose", 3, -1, 123),
    Among::new("astadose", 8, 630, 141),
    Among::new("istadose", 8, 630, 142),
    Among::new("ostadose", 8, 630, 143),
    Among::new("ate", 3, -1, 104),
    Among::new("acate", 5, 634, 128),
    Among::new("ikate", 5, 634, 68),
    Among::new("late", 4, 634, 69),
    Among::new("irate", 5, 634, 100),
    Among::new("urate", 5, 634, 105),
    Among::new("tate", 4, 634, 113),
    Among::new("avate", 5, 634, 97),
    Among::new("evate", 5, 634, 96),
    Among::new("ivate", 5, 634, 98),
    Among::new("uvate", 5, 634, 99),
    Among::new("ačate", 5, 634, 102),
    Among::new("ete", 3, -1, 70),
    Among::new("astadete", 8, 646, 110),
    Among::new("istadete", 8, 646, 111),
    Among::new("ostadete", 8, 646, 112),
    Among::new("astajete", 8, 646, 106),
    Among::new("istajete", 8, 646, 107),
    Among::new("ostajete", 8, 646, 108),
    Among::new("ijete", 5, 646, 116),
    Among::new("injete", 6, 646, 114),
    Among::new("ujete", 5, 646, 25),
    Among::new("lucujete", 8, 655, 121),
    Among::new("irujete", 7, 655, 100),
    Among::new("lučujete", 8, 655, 117),
    Among::new("nete", 4, 646, 13),
    Among::new("astanete", 8, 659, 110),
    Among::new("istanete", 8, 659, 111),
    Among::new("ostanete", 8, 659, 112),
    Among::new("astete", 6, 646, 115),
    Among::new("ite", 3, -1, 116),
    Among::new("acite", 5, 664, 124),
    Among::new("lucite", 6, 664, 121),
    Among::new("nite", 4, 664, 13),
    Among::new("astanite", 8, 667, 110),
    Among::new("istanite", 8, 667, 111),
    Among::new("ostanite", 8, 667, 112),
    Among::new("rosite", 6, 664, 127),
    Among::new("jetite", 6, 664, 118),
    Among::new("astite", 6, 664, 115),
    Among::new("evite", 5, 664, 92),
    Among::new("ovite", 5, 664, 93),
    Among::new("ačite", 5, 664, 101),
    Among::new("lučite", 6, 664, 117),
    Among::new("rošite", 6, 664, 90),
    Among::new("ajte", 4, -1, 104),
    Among::new("urajte", 6, 679, 105),
    Among::new("tajte", 5, 679, 113),
    Among::new("astajte", 7, 681, 106),
    Among::new("istajte", 7, 681, 107),
    Among::new("ostajte", 7, 681, 108),
    Among::new("avajte", 6, 679, 97),
    Among::new("evajte", 6, 679, 96),
    Among::new("ivajte", 6, 679, 98),
    Among::new("uvajte", 6, 679, 99),
    Among::new("ijte", 4, -1, 116),
    Among::new("lucujte", 7, -1, 121),
    Among::new("irujte", 6, -1, 100),
    Among::new("lučujte", 7, -1, 117),
    Among::new("aste", 4, -1, 94),
    Among::new("acaste", 6, 693, 128),
    Among::new("astajaste", 9, 693, 106),
    Among::new("istajaste", 9, 693, 107),
    Among::new("ostajaste", 9, 693, 108),
    Among::new("injaste", 7, 693, 114),
    Among::new("iraste", 6, 693, 100),
    Among::new("uraste", 6, 693, 105),
    Among::new("taste", 5, 693, 113),
    Among::new("avaste", 6, 693, 97),
    Among::new("evaste", 6, 693, 96),
    Among::new("ivaste", 6, 693, 98),
    Among::new("ovaste", 6, 693, 76),
    Among::new("uvaste", 6, 693, 99),
    Among::new("ačaste", 6, 693, 102),
    Among::new("este", 4, -1, 71),
    Among::new("iste", 4, -1, 72),
    Among::new("aciste", 6, 709, 124),
    Among::new("luciste", 7, 709, 121),
    Among::new("niste", 5, 709, 103),
    Among::new("rosiste", 7, 709, 127),
    Among::new("jetiste", 7, 709, 118),
    Among::new("ačiste", 6, 709, 101),
    Among::new("lučiste", 7, 709, 117),
    Among::new("rošiste", 7, 709, 90),
    Among::new("kste", 4, -1, 73),
    Among::new("oste", 4, -1, 74),
    Among::new("astadoste", 9, 719, 110),
    Among::new("istadoste", 9, 719, 111),
    Among::new("ostadoste", 9, 719, 112),
    Among::new("nuste", 5, -1, 13),
    Among::new("ište", 4, -1, 75),
    Among::new("ave", 3, -1, 77),
    Among::new("eve", 3, -1, 78),
    Among::new("ajeve", 5, 726, 109),
    Among::new("cajeve", 6, 727, 26),
    Among::new("lajeve", 6, 727, 30),
    Among::new("rajeve", 6, 727, 31),
    Among::new("ćajeve", 6, 727, 28),
    Among::new("čajeve", 6, 727, 27),
    Among::new("đajeve", 6, 727, 29),
    Among::new("ive", 3, -1, 79),
    Among::new("ove", 3, -1, 80),
    Among::new("gove", 4, 735, 20),
    Among::new("ugove", 5, 736, 17),
    Among::new("love", 4, 735, 82),
    Among::new("olove", 5, 738, 49),
    Among::new("move", 4, 735, 81),
    Among::new("onove", 5, 735, 12),
    Among::new("aće", 3, -1, 14),
    Among::new("eće", 3, -1, 15),
    Among::new("uće", 3, -1, 16),
    Among::new("ače", 3, -1, 101),
    Among::new("luče", 4, -1, 117),
    Among::new("aše", 3, -1, 104),
    Among::new("baše", 4, 747, 63),
    Among::new("gaše", 4, 747, 64),
    Among::new("jaše", 4, 747, 61),
    Among::new("astajaše", 8, 750, 106),
    Among::new("istajaše", 8, 750, 107),
    Among::new("ostajaše", 8, 750, 108),
    Among::new("injaše", 6, 750, 114),
    Among::new("kaše", 4, 747, 62),
    Among::new("naše", 4, 747, 60),
    Among::new("iraše", 5, 747, 100),
    Among::new("uraše", 5, 747, 105),
    Among::new("taše", 4, 747, 59),
    Among::new("vaše", 4, 747, 65),
    Among::new("avaše", 5, 760, 97),
    Among::new("evaše", 5, 760, 96),
    Among::new("ivaše", 5, 760, 98),
    Among::new("ovaše", 5, 760, 76),
    Among::new("uvaše", 5, 760, 99),
    Among::new("ačaše", 5, 747, 102),
    Among::new("eše", 3, -1, 66),
    Among::new("iše", 3, -1, 67),
    Among::new("jetiše", 6, 768, 118),
    Among::new("ačiše", 5, 768, 101),
    Among::new("lučiše", 6, 768, 117),
    Among::new("rošiše", 6, 768, 90),
    Among::new("oše", 3, -1, 91),
    Among::new("astadoše", 8, 773, 110),
    Among::new("istadoše", 8, 773, 111),
    Among::new("ostadoše", 8, 773, 112),
    Among::new("aceg", 4, -1, 124),
    Among::new("eceg", 4, -1, 125),
    Among::new("uceg", 4, -1, 126),
    Among::new("anjijeg", 7, -1, 84),
    Among::new("enjijeg", 7, -1, 85),
    Among::new("snjijeg", 7, -1, 122),
    Among::new("šnjijeg", 7, -1, 86),
    Among::new("kijeg", 5, -1, 95),
    Among::new("skijeg", 6, 784, 1),
    Among::new("škijeg", 6, 784, 2),
    Among::new("elijeg", 6, -1, 83),
    Among::new("nijeg", 5, -1, 13),
    Among::new("osijeg", 6, -1, 123),
    Among::new("atijeg", 6, -1, 120),
    Among::new("evitijeg", 8, -1, 92),
    Among::new("ovitijeg", 8, -1, 93),
    Among::new("astijeg", 7, -1, 94),
    Among::new("avijeg", 6, -1, 77),
    Among::new("evijeg", 6, -1, 78),
    Among::new("ivijeg", 6, -1, 79),
    Among::new("ovijeg", 6, -1, 80),
    Among::new("ošijeg", 6, -1, 91),
    Among::new("anjeg", 5, -1, 84),
    Among::new("enjeg", 5, -1, 85),
    Among::new("snjeg", 5, -1, 122),
    Among::new("šnjeg", 5, -1, 86),
    Among::new("keg", 3, -1, 95),
    Among::new("eleg", 4, -1, 83),
    Among::new("neg", 3, -1, 13),
    Among::new("aneg", 4, 805, 10),
    Among::new("eneg", 4, 805, 87),
    Among::new("sneg", 4, 805, 159),
    Among::new("šneg", 4, 805, 88),
    Among::new("oseg", 4, -1, 123),
    Among::new("ateg", 4, -1, 120),
    Among::new("aveg", 4, -1, 77),
    Among::new("eveg", 4, -1, 78),
    Among::new("iveg", 4, -1, 79),
    Among::new("oveg", 4, -1, 80),
    Among::new("aćeg", 4, -1, 14),
    Among::new("ećeg", 4, -1, 15),
    Among::new("ućeg", 4, -1, 16),
    Among::new("ošeg", 4, -1, 91),
    Among::new("acog", 4, -1, 124),
    Among::new("ecog", 4, -1, 125),
    Among::new("ucog", 4, -1, 126),
    Among::new("anjog", 5, -1, 84),
    Among::new("enjog", 5, -1, 85),
    Among::new("snjog", 5, -1, 122),
    Among::new("šnjog", 5, -1, 86),
    Among::new("kog", 3, -1, 95),
    Among::new("skog", 4, 827, 1),
    Among::new("škog", 4, 827, 2),
    Among::new("elog", 4, -1, 83),
    Among::new("nog", 3, -1, 13),
    Among::new("cinog", 5, 831, 137),
    Among::new("činog", 5, 831, 89),
    Among::new("osog", 4, -1, 123),
    Among::new("atog", 4, -1, 120),
    Among::new("evitog", 6, -1, 92),
    Among::new("ovitog", 6, -1, 93),
    Among::new("astog", 5, -1, 94),
    Among::new("avog", 4, -1, 77),
    Among::new("evog", 4, -1, 78),
    Among::new("ivog", 4, -1, 79),
    Among::new("ovog", 4, -1, 80),
    Among::new("aćog", 4, -1, 14),
    Among::new("ećog", 4, -1, 15),
    Among::new("ućog", 4, -1, 16),
    Among::new("ošog", 4, -1, 91),
    Among::new("ah", 2, -1, 104),
    Among::new("acah", 4, 847, 128),
    Among::new("astajah", 7, 847, 106),
    Among::new("istajah", 7, 847, 107),
    Among::new("ostajah", 7, 847, 108),
    Among::new("injah", 5, 847, 114),
    Among::new("irah", 4, 847, 100),
    Among::new("urah", 4, 847, 105),
    Among::new("tah", 3, 847, 113),
    Among::new("avah", 4, 847, 97),
    Among::new("evah", 4, 847, 96),
    Among::new("ivah", 4, 847, 98),
    Among::new("ovah", 4, 847, 76),
    Among::new("uvah", 4, 847, 99),
    Among::new("ačah", 4, 847, 102),
    Among::new("ih", 2, -1, 116),
    Among::new("acih", 4, 862, 124),
    Among::new("ecih", 4, 862, 125),
    Among::new("ucih", 4, 862, 126),
    Among::new("lucih", 5, 865, 121),
    Among::new("anjijih", 7, 862, 84),
    Among::new("enjijih", 7, 862, 85),
    Among::new("snjijih", 7, 862, 122),
    Among::new("šnjijih", 7, 862, 86),
    Among::new("kijih", 5, 862, 95),
    Among::new("skijih", 6, 871, 1),
    Among::new("škijih", 6, 871, 2),
    Among::new("elijih", 6, 862, 83),
    Among::new("nijih", 5, 862, 13),
    Among::new("osijih", 6, 862, 123),
    Among::new("atijih", 6, 862, 120),
    Among::new("evitijih", 8, 862, 92),
    Among::new("ovitijih", 8, 862, 93),
    Among::new("astijih", 7, 862, 94),
    Among::new("avijih", 6, 862, 77),
    Among::new("evijih", 6, 862, 78),
    Among::new("ivijih", 6, 862, 79),
    Among::new("ovijih", 6, 862, 80),
    Among::new("ošijih", 6, 862, 91),
    Among::new("anjih", 5, 862, 84),
    Among::new("enjih", 5, 862, 85),
    Among::new("snjih", 5, 862, 122),
    Among::new("šnjih", 5, 862, 86),
    Among::new("kih", 3, 862, 95),
    Among::new("skih", 4, 890, 1),
    Among::new("ških", 4, 890, 2),
    Among::new("elih", 4, 862, 83),
    Among::new("nih", 3, 862, 13),
    Among::new("cinih", 5, 894, 137),
    Among::new("činih", 5, 894, 89),
    Among::new("osih", 4, 862, 123),
    Among::new("rosih", 5, 897, 127),
    Among::new("atih", 4, 862, 120),
    Among::new("jetih", 5, 862, 118),
    Among::new("evitih", 6, 862, 92),
    Among::new("ovitih", 6, 862, 93),
    Among::new("astih", 5, 862, 94),
    Among::new("avih", 4, 862, 77),
    Among::new("evih", 4, 862, 78),
    Among::new("ivih", 4, 862, 79),
    Among::new("ovih", 4, 862, 80),
    Among::new("aćih", 4, 862, 14),
    Among::new("ećih", 4, 862, 15),
    Among::new("ućih", 4, 862, 16),
    Among::new("ačih", 4, 862, 101),
    Among::new("lučih", 5, 862, 117),
    Among::new("oših", 4, 862, 91),
    Among::new("roših", 5, 913, 90),
    Among::new("astadoh", 7, -1, 110),
    Among::new("istadoh", 7, -1, 111),
    Among::new("ostadoh", 7, -1, 112),
    Among::new("acuh", 4, -1, 124),
    Among::new("ecuh", 4, -1, 125),
    Among::new("ucuh", 4, -1, 126),
    Among::new("aćuh", 4, -1, 14),
    Among::new("ećuh", 4, -1, 15),
    Among::new("ućuh", 4, -1, 16),
    Among::new("aci", 3, -1, 124),
    Among::new("aceci", 5, -1, 124),
    Among::new("ieci", 4, -1, 162),
    Among::new("ajuci", 5, -1, 161),
    Among::new("irajuci", 7, 927, 155),
    Among::new("urajuci", 7, 927, 156),
    Among::new("astajuci", 8, 927, 138),
    Among::new("istajuci", 8, 927, 139),
    Among::new("ostajuci", 8, 927, 140),
    Among::new("avajuci", 7, 927, 144),
    Among::new("evajuci", 7, 927, 145),
    Among::new("ivajuci", 7, 927, 146),
    Among::new("uvajuci", 7, 927, 147),
    Among::new("ujuci", 5, -1, 157),
    Among::new("lucujuci", 8, 937, 121),
    Among::new("irujuci", 7, 937, 155),
    Among::new("luci", 4, -1, 121),
    Among::new("nuci", 4, -1, 164),
    Among::new("etuci", 5, -1, 153),
    Among::new("astuci", 6, -1, 136),
    Among::new("gi", 2, -1, 20),
    Among::new("ugi", 3, 944, 18),
    Among::new("aji", 3, -1, 109),
    Among::new("caji", 4, 946, 26),
    Among::new("laji", 4, 946, 30),
    Among::new("raji", 4, 946, 31),
    Among::new("ćaji", 4, 946, 28),
    Among::new("čaji", 4, 946, 27),
    Among::new("đaji", 4, 946, 29),
    Among::new("biji", 4, -1, 32),
    Among::new("ciji", 4, -1, 33),
    Among::new("diji", 4, -1, 34),
    Among::new("fiji", 4, -1, 40),
    Among::new("giji", 4, -1, 39),
    Among::new("anjiji", 6, -1, 84),
    Among::new("enjiji", 6, -1, 85),
    Among::new("snjiji", 6, -1, 122),
    Among::new("šnjiji", 6, -1, 86),
    Among::new("kiji", 4, -1, 95),
    Among::new("skiji", 5, 962, 1),
    Among::new("škiji", 5, 962, 2),
    Among::new("liji", 4, -1, 35),
    Among::new("eliji", 5, 965, 83),
    Among::new("miji", 4, -1, 37),
    Among::new("niji", 4, -1, 13),
    Among::new("ganiji", 6, 968, 9),
    Among::new("maniji", 6, 968, 6),
    Among::new("paniji", 6, 968, 7),
    Among::new("raniji", 6, 968, 8),
    Among::new("taniji", 6, 968, 5),
    Among::new("piji", 4, -1, 41),
    Among::new("riji", 4, -1, 42),
    Among::new("siji", 4, -1, 43),
    Among::new("osiji", 5, 976, 123),
    Among::new("tiji", 4, -1, 44),
    Among::new("atiji", 5, 978, 120),
    Among::new("evitiji", 7, 978, 92),
    Among::new("ovitiji", 7, 978, 93),
    Among::new("astiji", 6, 978, 94),
    Among::new("aviji", 5, -1, 77),
    Among::new("eviji", 5, -1, 78),
    Among::new("iviji", 5, -1, 79),
    Among::new("oviji", 5, -1, 80),
    Among::new("ziji", 4, -1, 45),
    Among::new("ošiji", 5, -1, 91),
    Among::new("žiji", 4, -1, 38),
    Among::new("anji", 4, -1, 84),
    Among::new("enji", 4, -1, 85),
    Among::new("snji", 4, -1, 122),
    Among::new("šnji", 4, -1, 86),
    Among::new("ki", 2, -1, 95),
    Among::new("ski", 3, 994, 1),
    Among::new("ški", 3, 994, 2),
    Among::new("ali", 3, -1, 104),
    Among::new("acali", 5, 997, 128),
    Among::new("astajali", 8, 997, 106),
    Among::new("istajali", 8, 997, 107),
    Among::new("ostajali", 8, 997, 108),
    Among::new("ijali", 5, 997, 47),
    Among::new("injali", 6, 997, 114),
    Among::new("nali", 4, 997, 46),
    Among::new("irali", 5, 997, 100),
    Among::new("urali", 5, 997, 105),
    Among::new("tali", 4, 997, 113),
    Among::new("astali", 6, 1007, 110),
    Among::new("istali", 6, 1007, 111),
    Among::new("ostali", 6, 1007, 112),
    Among::new("avali", 5, 997, 97),
    Among::new("evali", 5, 997, 96),
    Among::new("ivali", 5, 997, 98),
    Among::new("ovali", 5, 997, 76),
    Among::new("uvali", 5, 997, 99),
    Among::new("ačali", 5, 997, 102),
    Among::new("eli", 3, -1, 83),
    Among::new("ili", 3, -1, 116),
    Among::new("acili", 5, 1018, 124),
    Among::new("lucili", 6, 1018, 121),
    Among::new("nili", 4, 1018, 103),
    Among::new("rosili", 6, 1018, 127),
    Among::new("jetili", 6, 1018, 118),
    Among::new("ozili", 5, 1018, 48),
    Among::new("ačili", 5, 1018, 101),
    Among::new("lučili", 6, 1018, 117),
    Among::new("rošili", 6, 1018, 90),
    Among::new("oli", 3, -1, 50),
    Among::new("asli", 4, -1, 115),
    Among::new("nuli", 4, -1, 13),
    Among::new("rami", 4, -1, 52),
    Among::new("lemi", 4, -1, 51),
    Among::new("ni", 2, -1, 13),
    Among::new("ani", 3, 1033, 10),
    Among::new("acani", 5, 1034, 128),
    Among::new("urani", 5, 1034, 105),
    Among::new("tani", 4, 1034, 113),
    Among::new("avani", 5, 1034, 97),
    Among::new("evani", 5, 1034, 96),
    Among::new("ivani", 5, 1034, 98),
    Among::new("uvani", 5, 1034, 99),
    Among::new("ačani", 5, 1034, 102),
    Among::new("aceni", 5, 1033, 124),
    Among::new("luceni", 6, 1033, 121),
    Among::new("ačeni", 5, 1033, 101),
    Among::new("lučeni", 6, 1033, 117),
    Among::new("ini", 3, 1033, 11),
    Among::new("cini", 4, 1047, 137),
    Among::new("čini", 4, 1047, 89),
    Among::new("oni", 3, 1033, 12),
    Among::new("ari", 3, -1, 53),
    Among::new("dri", 3, -1, 54),
    Among::new("eri", 3, -1, 55),
    Among::new("ori", 3, -1, 56),
    Among::new("basi", 4, -1, 135),
    Among::new("gasi", 4, -1, 131),
    Among::new("jasi", 4, -1, 129),
    Among::new("kasi", 4, -1, 133),
    Among::new("nasi", 4, -1, 132),
    Among::new("tasi", 4, -1, 130),
    Among::new("vasi", 4, -1, 134),
    Among::new("esi", 3, -1, 152),
    Among::new("isi", 3, -1, 154),
    Among::new("osi", 3, -1, 123),
    Among::new("avsi", 4, -1, 161),
    Among::new("acavsi", 6, 1065, 128),
    Among::new("iravsi", 6, 1065, 155),
    Among::new("tavsi", 5, 1065, 160),
    Among::new("etavsi", 6, 1068, 153),
    Among::new("astavsi", 7, 1068, 141),
    Among::new("istavsi", 7, 1068, 142),
    Among::new("ostavsi", 7, 1068, 143),
    Among::new("ivsi", 4, -1, 162),
    Among::new("nivsi", 5, 1073, 158),
    Among::new("rosivsi", 7, 1073, 127),
    Among::new("nuvsi", 5, -1, 164),
    Among::new("ati", 3, -1, 104),
    Among::new("acati", 5, 1077, 128),
    Among::new("astajati", 8, 1077, 106),
    Among::new("istajati", 8, 1077, 107),
    Among::new("ostajati", 8, 1077, 108),
    Among::new("injati", 6, 1077, 114),
    Among::new("ikati", 5, 1077, 68),
    Among::new("lati", 4, 1077, 69),
    Among::new("irati", 5, 1077, 100),
    Among::new("urati", 5, 1077, 105),
    Among::new("tati", 4, 1077, 113),
    Among::new("astati", 6, 1087, 110),
    Among::new("istati", 6, 1087, 111),
    Among::new("ostati", 6, 1087, 112),
    Among::new("avati", 5, 1077, 97),
    Among::new("evati", 5, 1077, 96),
    Among::new("ivati", 5, 1077, 98),
    Among::new("ovati", 5, 1077, 76),
    Among::new("uvati", 5, 1077, 99),
    Among::new("ačati", 5, 1077, 102),
    Among::new("eti", 3, -1, 70),
    Among::new("iti", 3, -1, 116),
    Among::new("aciti", 5, 1098, 124),
    Among::new("luciti", 6, 1098, 121),
    Among::new("niti", 4, 1098, 103),
    Among::new("rositi", 6, 1098, 127),
    Among::new("jetiti", 6, 1098, 118),
    Among::new("eviti", 5, 1098, 92),
    Among::new("oviti", 5, 1098, 93),
    Among::new("ačiti", 5, 1098, 101),
    Among::new("lučiti", 6, 1098, 117),
    Among::new("rošiti", 6, 1098, 90),
    Among::new("asti", 4, -1, 94),
    Among::new("esti", 4, -1, 71),
    Among::new("isti", 4, -1, 72),
    Among::new("ksti", 4, -1, 73),
    Among::new("osti", 4, -1, 74),
    Among::new("nuti", 4, -1, 13),
    Among::new("avi", 3, -1, 77),
    Among::new("evi", 3, -1, 78),
    Among::new("ajevi", 5, 1116, 109),
    Among::new("cajevi", 6, 1117, 26),
    Among::new("lajevi", 6, 1117, 30),
    Among::new("rajevi", 6, 1117, 31),
    Among::new("ćajevi", 6, 1117, 28),
    Among::new("čajevi", 6, 1117, 27),
    Among::new("đajevi", 6, 1117, 29),
    Among::new("ivi", 3, -1, 79),
    Among::new("ovi", 3, -1, 80),
    Among::new("govi", 4, 1125, 20),
    Among::new("ugovi", 5, 1126, 17),
    Among::new("lovi", 4, 1125, 82),
    Among::new("olovi", 5, 1128, 49),
    Among::new("movi", 4, 1125, 81),
    Among::new("onovi", 5, 1125, 12),
    Among::new("ieći", 4, -1, 116),
    Among::new("ačeći", 5, -1, 101),
    Among::new("ajući", 5, -1, 104),
    Among::new("irajući", 7, 1134, 100),
    Among::new("urajući", 7, 1134, 105),
    Among::new("astajući", 8, 1134, 106),
    Among::new("istajući", 8, 1134, 107),
    Among::new("ostajući", 8, 1134, 108),
    Among::new("avajući", 7, 1134, 97),
    Among::new("evajući", 7, 1134, 96),
    Among::new("ivajući", 7, 1134, 98),
    Among::new("uvajući", 7, 1134, 99),
    Among::new("ujući", 5, -1, 25),
    Among::new("irujući", 7, 1144, 100),
    Among::new("lučujući", 8, 1144, 117),
    Among::new("nući", 4, -1, 13),
    Among::new("etući", 5, -1, 70),
    Among::new("astući", 6, -1, 115),
    Among::new("ači", 3, -1, 101),
    Among::new("luči", 4, -1, 117),
    Among::new("baši", 4, -1, 63),
    Among::new("gaši", 4, -1, 64),
    Among::new("jaši", 4, -1, 61),
    Among::new("kaši", 4, -1, 62),
    Among::new("naši", 4, -1, 60),
    Among::new("taši", 4, -1, 59),
    Among::new("vaši", 4, -1, 65),
    Among::new("eši", 3, -1, 66),
    Among::new("iši", 3, -1, 67),
    Among::new("oši", 3, -1, 91),
    Among::new("avši", 4, -1, 104),
    Among::new("iravši", 6, 1162, 100),
    Among::new("tavši", 5, 1162, 113),
    Among::new("etavši", 6, 1164, 70),
    Among::new("astavši", 7, 1164, 110),
    Among::new("istavši", 7, 1164, 111),
    Among::new("ostavši", 7, 1164, 112),
    Among::new("ačavši", 6, 1162, 102),
    Among::new("ivši", 4, -1, 116),
    Among::new("nivši", 5, 1170, 103),
    Among::new("rošivši", 7, 1170, 90),
    Among::new("nuvši", 5, -1, 13),
    Among::new("aj", 2, -1, 104),
    Among::new("uraj", 4, 1174, 105),
    Among::new("taj", 3, 1174, 113),
    Among::new("avaj", 4, 1174, 97),
    Among::new("evaj", 4, 1174, 96),
    Among::new("ivaj", 4, 1174, 98),
    Among::new("uvaj", 4, 1174, 99),
    Among::new("ij", 2, -1, 116),
    Among::new("acoj", 4, -1, 124),
    Among::new("ecoj", 4, -1, 125),
    Among::new("ucoj", 4, -1, 126),
    Among::new("anjijoj", 7, -1, 84),
    Among::new("enjijoj", 7, -1, 85),
    Among::new("snjijoj", 7, -1, 122),
    Among::new("šnjijoj", 7, -1, 86),
    Among::new("kijoj", 5, -1, 95),
    Among::new("skijoj", 6, 1189, 1),
    Among::new("škijoj", 6, 1189, 2),
    Among::new("elijoj", 6, -1, 83),
    Among::new("nijoj", 5, -1, 13),
    Among::new("osijoj", 6, -1, 123),
    Among::new("evitijoj", 8, -1, 92),
    Among::new("ovitijoj", 8, -1, 93),
    Among::new("astijoj", 7, -1, 94),
    Among::new("avijoj", 6, -1, 77),
    Among::new("evijoj", 6, -1, 78),
    Among::new("ivijoj", 6, -1, 79),
    Among::new("ovijoj", 6, -1, 80),
    Among::new("ošijoj", 6, -1, 91),
    Among::new("anjoj", 5, -1, 84),
    Among::new("enjoj", 5, -1, 85),
    Among::new("snjoj", 5, -1, 122),
    Among::new("šnjoj", 5, -1, 86),
    Among::new("koj", 3, -1, 95),
    Among::new("skoj", 4, 1207, 1),
    Among::new("škoj", 4, 1207, 2),
    Among::new("aloj", 4, -1, 104),
    Among::new("eloj", 4, -1, 83),
    Among::new("noj", 3, -1, 13),
    Among::new("cinoj", 5, 1212, 137),
    Among::new("činoj", 5, 1212, 89),
    Among::new("osoj", 4, -1, 123),
    Among::new("atoj", 4, -1, 120),
    Among::new("evitoj", 6, -1, 92),
    Among::new("ovitoj", 6, -1, 93),
    Among::new("astoj", 5, -1, 94),
    Among::new("avoj", 4, -1, 77),
    Among::new("evoj", 4, -1, 78),
    Among::new("ivoj", 4, -1, 79),
    Among::new("ovoj", 4, -1, 80),
    Among::new("aćoj", 4, -1, 14),
    Among::new("ećoj", 4, -1, 15),
    Among::new("ućoj", 4, -1, 16),
    Among::new("ošoj", 4, -1, 91),
    Among::new("lucuj", 5, -1, 121),
    Among::new("iruj", 4, -1, 100),
    Among::new("lučuj", 5, -1, 117),
    Among::new("al", 2, -1, 104),
    Among::new("iral", 4, 1231, 100),
    Among::new("ural", 4, 1231, 105),
    Among::new("el", 2, -1, 119),
    Among::new("il", 2, -1, 116),
    Among::new("am", 2, -1, 104),
    Among::new("acam", 4, 1236, 128),
    Among::new("iram", 4, 1236, 100),
    Among::new("uram", 4, 1236, 105),
    Among::new("tam", 3, 1236, 113),
    Among::new("avam", 4, 1236, 97),
    Among::new("evam", 4, 1236, 96),
    Among::new("ivam", 4, 1236, 98),
    Among::new("uvam", 4, 1236, 99),
    Among::new("ačam", 4, 1236, 102),
    Among::new("em", 2, -1, 119),
    Among::new("acem", 4, 1246, 124),
    Among::new("ecem", 4, 1246, 125),
    Among::new("ucem", 4, 1246, 126),
    Among::new("astadem", 7, 1246, 110),
    Among::new("istadem", 7, 1246, 111),
    Among::new("ostadem", 7, 1246, 112),
    Among::new("ajem", 4, 1246, 104),
    Among::new("cajem", 5, 1253, 26),
    Among::new("lajem", 5, 1253, 30),
    Among::new("rajem", 5, 1253, 31),
    Among::new("astajem", 7, 1253, 106),
    Among::new("istajem", 7, 1253, 107),
    Among::new("ostajem", 7, 1253, 108),
    Among::new("ćajem", 5, 1253, 28),
    Among::new("čajem", 5, 1253, 27),
    Among::new("đajem", 5, 1253, 29),
    Among::new("ijem", 4, 1246, 116),
    Among::new("anjijem", 7, 1263, 84),
    Among::new("enjijem", 7, 1263, 85),
    Among::new("snjijem", 7, 1263, 123),
    Among::new("šnjijem", 7, 1263, 86),
    Among::new("kijem", 5, 1263, 95),
    Among::new("skijem", 6, 1268, 1),
    Among::new("škijem", 6, 1268, 2),
    Among::new("lijem", 5, 1263, 24),
    Among::new("elijem", 6, 1271, 83),
    Among::new("nijem", 5, 1263, 13),
    Among::new("rarijem", 7, 1263, 21),
    Among::new("sijem", 5, 1263, 23),
    Among::new("osijem", 6, 1275, 123),
    Among::new("atijem", 6, 1263, 120),
    Among::new("evitijem", 8, 1263, 92),
    Among::new("ovitijem", 8, 1263, 93),
    Among::new("otijem", 6, 1263, 22),
    Among::new("astijem", 7, 1263, 94),
    Among::new("avijem", 6, 1263, 77),
    Among::new("evijem", 6, 1263, 78),
    Among::new("ivijem", 6, 1263, 79),
    Among::new("ovijem", 6, 1263, 80),
    Among::new("ošijem", 6, 1263, 91),
    Among::new("anjem", 5, 1246, 84),
    Among::new("enjem", 5, 1246, 85),
    Among::new("injem", 5, 1246, 114),
    Among::new("snjem", 5, 1246, 122),
    Among::new("šnjem", 5, 1246, 86),
    Among::new("ujem", 4, 1246, 25),
    Among::new("lucujem", 7, 1292, 121),
    Among::new("irujem", 6, 1292, 100),
    Among::new("lučujem", 7, 1292, 117),
    Among::new("kem", 3, 1246, 95),
    Among::new("skem", 4, 1296, 1),
    Among::new("škem", 4, 1296, 2),
    Among::new("elem", 4, 1246, 83),
    Among::new("nem", 3, 1246, 13),
    Among::new("anem", 4, 1300, 10),
    Among::new("astanem", 7, 1301, 110),
    Among::new("istanem", 7, 1301, 111),
    Among::new("ostanem", 7, 1301, 112),
    Among::new("enem", 4, 1300, 87),
    Among::new("snem", 4, 1300, 159),
    Among::new("šnem", 4, 1300, 88),
    Among::new("basem", 5, 1246, 135),
    Among::new("gasem", 5, 1246, 131),
    Among::new("jasem", 5, 1246, 129),
    Among::new("kasem", 5, 1246, 133),
    Among::new("nasem", 5, 1246, 132),
    Among::new("tasem", 5, 1246, 130),
    Among::new("vasem", 5, 1246, 134),
    Among::new("esem", 4, 1246, 152),
    Among::new("isem", 4, 1246, 154),
    Among::new("osem", 4, 1246, 123),
    Among::new("atem", 4, 1246, 120),
    Among::new("etem", 4, 1246, 70),
    Among::new("evitem", 6, 1246, 92),
    Among::new("ovitem", 6, 1246, 93),
    Among::new("astem", 5, 1246, 94),
    Among::new("istem", 5, 1246, 151),
    Among::new("ištem", 5, 1246, 75),
    Among::new("avem", 4, 1246, 77),
    Among::new("evem", 4, 1246, 78),
    Among::new("ivem", 4, 1246, 79),
    Among::new("aćem", 4, 1246, 14),
    Among::new("ećem", 4, 1246, 15),
    Among::new("ućem", 4, 1246, 16),
    Among::new("bašem", 5, 1246, 63),
    Among::new("gašem", 5, 1246, 64),
    Among::new("jašem", 5, 1246, 61),
    Among::new("kašem", 5, 1246, 62),
    Among::new("našem", 5, 1246, 60),
    Among::new("tašem", 5, 1246, 59),
    Among::new("vašem", 5, 1246, 65),
    Among::new("ešem", 4, 1246, 66),
    Among::new("išem", 4, 1246, 67),
    Among::new("ošem", 4, 1246, 91),
    Among::new("im", 2, -1, 116),
    Among::new("acim", 4, 1341, 124),
    Among::new("ecim", 4, 1341, 125),
    Among::new("ucim", 4, 1341, 126),
    Among::new("lucim", 5, 1344, 121),
    Among::new("anjijim", 7, 1341, 84),
    Among::new("enjijim", 7, 1341, 85),
    Among::new("snjijim", 7, 1341, 122),
    Among::new("šnjijim", 7, 1341, 86),
    Among::new("kijim", 5, 1341, 95),
    Among::new("skijim", 6, 1350, 1),
    Among::new("škijim", 6, 1350, 2),
    Among::new("elijim", 6, 1341, 83),
    Among::new("nijim", 5, 1341, 13),
    Among::new("osijim", 6, 1341, 123),
    Among::new("atijim", 6, 1341, 120),
    Among::new("evitijim", 8, 1341, 92),
    Among::new("ovitijim", 8, 1341, 93),
    Among::new("astijim", 7, 1341, 94),
    Among::new("avijim", 6, 1341, 77),
    Among::new("evijim", 6, 1341, 78),
    Among::new("ivijim", 6, 1341, 79),
    Among::new("ovijim", 6, 1341, 80),
    Among::new("ošijim", 6, 1341, 91),
    Among::new("anjim", 5, 1341, 84),
    Among::new("enjim", 5, 1341, 85),
    Among::new("snjim", 5, 1341, 122),
    Among::new("šnjim", 5, 1341, 86),
    Among::new("kim", 3, 1341, 95),
    Among::new("skim", 4, 1369, 1),
    Among::new("škim", 4, 1369, 2),
    Among::new("elim", 4, 1341, 83),
    Among::new("nim", 3, 1341, 13),
    Among::new("cinim", 5, 1373, 137),
    Among::new("činim", 5, 1373, 89),
    Among::new("osim", 4, 1341, 123),
    Among::new("rosim", 5, 1376, 127),
    Among::new("atim", 4, 1341, 120),
    Among::new("jetim", 5, 1341, 118),
    Among::new("evitim", 6, 1341, 92),
    Among::new("ovitim", 6, 1341, 93),
    Among::new("astim", 5, 1341, 94),
    Among::new("avim", 4, 1341, 77),
    Among::new("evim", 4, 1341, 78),
    Among::new("ivim", 4, 1341, 79),
    Among::new("ovim", 4, 1341, 80),
    Among::new("aćim", 4, 1341, 14),
    Among::new("ećim", 4, 1341, 15),
    Among::new("ućim", 4, 1341, 16),
    Among::new("ačim", 4, 1341, 101),
    Among::new("lučim", 5, 1341, 117),
    Among::new("ošim", 4, 1341, 91),
    Among::new("rošim", 5, 1392, 90),
    Among::new("acom", 4, -1, 124),
    Among::new("ecom", 4, -1, 125),
    Among::new("ucom", 4, -1, 126),
    Among::new("gom", 3, -1, 20),
    Among::new("logom", 5, 1397, 19),
    Among::new("ugom", 4, 1397, 18),
    Among::new("bijom", 5, -1, 32),
    Among::new("cijom", 5, -1, 33),
    Among::new("dijom", 5, -1, 34),
    Among::new("fijom", 5, -1, 40),
    Among::new("gijom", 5, -1, 39),
    Among::new("lijom", 5, -1, 35),
    Among::new("mijom", 5, -1, 37),
    Among::new("nijom", 5, -1, 36),
    Among::new("ganijom", 7, 1407, 9),
    Among::new("manijom", 7, 1407, 6),
    Among::new("panijom", 7, 1407, 7),
    Among::new("ranijom", 7, 1407, 8),
    Among::new("tanijom", 7, 1407, 5),
    Among::new("pijom", 5, -1, 41),
    Among::new("rijom", 5, -1, 42),
    Among::new("sijom", 5, -1, 43),
    Among::new("tijom", 5, -1, 44),
    Among::new("zijom", 5, -1, 45),
    Among::new("žijom", 5, -1, 38),
    Among::new("anjom", 5, -1, 84),
    Among::new("enjom", 5, -1, 85),
    Among::new("snjom", 5, -1, 122),
    Among::new("šnjom", 5, -1, 86),
    Among::new("kom", 3, -1, 95),
    Among::new("skom", 4, 1423, 1),
    Among::new("škom", 4, 1423, 2),
    Among::new("alom", 4, -1, 104),
    Among::new("ijalom", 6, 1426, 47),
    Among::new("nalom", 5, 1426, 46),
    Among::new("elom", 4, -1, 83),
    Among::new("ilom", 4, -1, 116),
    Among::new("ozilom", 6, 1430, 48),
    Among::new("olom", 4, -1, 50),
    Among::new("ramom", 5, -1, 52),
    Among::new("lemom", 5, -1, 51),
    Among::new("nom", 3, -1, 13),
    Among::new("anom", 4, 1435, 10),
    Among::new("inom", 4, 1435, 11),
    Among::new("cinom", 5, 1437, 137),
    Among::new("aninom", 6, 1437, 10),
    Among::new("činom", 5, 1437, 89),
    Among::new("onom", 4, 1435, 12),
    Among::new("arom", 4, -1, 53),
    Among::new("drom", 4, -1, 54),
    Among::new("erom", 4, -1, 55),
    Among::new("orom", 4, -1, 56),
    Among::new("basom", 5, -1, 135),
    Among::new("gasom", 5, -1, 131),
    Among::new("jasom", 5, -1, 129),
    Among::new("kasom", 5, -1, 133),
    Among::new("nasom", 5, -1, 132),
    Among::new("tasom", 5, -1, 130),
    Among::new("vasom", 5, -1, 134),
    Among::new("esom", 4, -1, 57),
    Among::new("isom", 4, -1, 58),
    Among::new("osom", 4, -1, 123),
    Among::new("atom", 4, -1, 120),
    Among::new("ikatom", 6, 1456, 68),
    Among::new("latom", 5, 1456, 69),
    Among::new("etom", 4, -1, 70),
    Among::new("evitom", 6, -1, 92),
    Among::new("ovitom", 6, -1, 93),
    Among::new("astom", 5, -1, 94),
    Among::new("estom", 5, -1, 71),
    Among::new("istom", 5, -1, 72),
    Among::new("kstom", 5, -1, 73),
    Among::new("ostom", 5, -1, 74),
    Among::new("avom", 4, -1, 77),
    Among::new("evom", 4, -1, 78),
    Among::new("ivom", 4, -1, 79),
    Among::new("ovom", 4, -1, 80),
    Among::new("lovom", 5, 1470, 82),
    Among::new("movom", 5, 1470, 81),
    Among::new("stvom", 5, -1, 3),
    Among::new("štvom", 5, -1, 4),
    Among::new("aćom", 4, -1, 14),
    Among::new("ećom", 4, -1, 15),
    Among::new("ućom", 4, -1, 16),
    Among::new("bašom", 5, -1, 63),
    Among::new("gašom", 5, -1, 64),
    Among::new("jašom", 5, -1, 61),
    Among::new("kašom", 5, -1, 62),
    Among::new("našom", 5, -1, 60),
    Among::new("tašom", 5, -1, 59),
    Among::new("vašom", 5, -1, 65),
    Among::new("ešom", 4, -1, 66),
    Among::new("išom", 4, -1, 67),
    Among::new("ošom", 4, -1, 91),
    Among::new("an", 2, -1, 104),
    Among::new("acan", 4, 1488, 128),
    Among::new("iran", 4, 1488, 100),
    Among::new("uran", 4, 1488, 105),
    Among::new("tan", 3, 1488, 113),
    Among::new("avan", 4, 1488, 97),
    Among::new("evan", 4, 1488, 96),
    Among::new("ivan", 4, 1488, 98),
    Among::new("uvan", 4, 1488, 99),
    Among::new("ačan", 4, 1488, 102),
    Among::new("acen", 4, -1, 124),
    Among::new("lucen", 5, -1, 121),
    Among::new("ačen", 4, -1, 101),
    Among::new("lučen", 5, -1, 117),
    Among::new("anin", 4, -1, 10),
    Among::new("ao", 2, -1, 104),
    Among::new("acao", 4, 1503, 128),
    Among::new("astajao", 7, 1503, 106),
    Among::new("istajao", 7, 1503, 107),
    Among::new("ostajao", 7, 1503, 108),
    Among::new("injao", 5, 1503, 114),
    Among::new("irao", 4, 1503, 100),
    Among::new("urao", 4, 1503, 105),
    Among::new("tao", 3, 1503, 113),
    Among::new("astao", 5, 1511, 110),
    Among::new("istao", 5, 1511, 111),
    Among::new("ostao", 5, 1511, 112),
    Among::new("avao", 4, 1503, 97),
    Among::new("evao", 4, 1503, 96),
    Among::new("ivao", 4, 1503, 98),
    Among::new("ovao", 4, 1503, 76),
    Among::new("uvao", 4, 1503, 99),
    Among::new("ačao", 4, 1503, 102),
    Among::new("go", 2, -1, 20),
    Among::new("ugo", 3, 1521, 18),
    Among::new("io", 2, -1, 116),
    Among::new("acio", 4, 1523, 124),
    Among::new("lucio", 5, 1523, 121),
    Among::new("lio", 3, 1523, 24),
    Among::new("nio", 3, 1523, 103),
    Among::new("rario", 5, 1523, 21),
    Among::new("sio", 3, 1523, 23),
    Among::new("rosio", 5, 1529, 127),
    Among::new("jetio", 5, 1523, 118),
    Among::new("otio", 4, 1523, 22),
    Among::new("ačio", 4, 1523, 101),
    Among::new("lučio", 5, 1523, 117),
    Among::new("rošio", 5, 1523, 90),
    Among::new("bijo", 4, -1, 32),
    Among::new("cijo", 4, -1, 33),
    Among::new("dijo", 4, -1, 34),
    Among::new("fijo", 4, -1, 40),
    Among::new("gijo", 4, -1, 39),
    Among::new("lijo", 4, -1, 35),
    Among::new("mijo", 4, -1, 37),
    Among::new("nijo", 4, -1, 36),
    Among::new("pijo", 4, -1, 41),
    Among::new("rijo", 4, -1, 42),
    Among::new("sijo", 4, -1, 43),
    Among::new("tijo", 4, -1, 44),
    Among::new("zijo", 4, -1, 45),
    Among::new("žijo", 4, -1, 38),
    Among::new("anjo", 4, -1, 84),
    Among::new("enjo", 4, -1, 85),
    Among::new("snjo", 4, -1, 122),
    Among::new("šnjo", 4, -1, 86),
    Among::new("ko", 2, -1, 95),
    Among::new("sko", 3, 1554, 1),
    Among::new("ško", 3, 1554, 2),
    Among::new("alo", 3, -1, 104),
    Among::new("acalo", 5, 1557, 128),
    Among::new("astajalo", 8, 1557, 106),
    Among::new("istajalo", 8, 1557, 107),
    Among::new("ostajalo", 8, 1557, 108),
    Among::new("ijalo", 5, 1557, 47),
    Among::new("injalo", 6, 1557, 114),
    Among::new("nalo", 4, 1557, 46),
    Among::new("iralo", 5, 1557, 100),
    Among::new("uralo", 5, 1557, 105),
    Among::new("talo", 4, 1557, 113),
    Among::new("astalo", 6, 1567, 110),
    Among::new("istalo", 6, 1567, 111),
    Among::new("ostalo", 6, 1567, 112),
    Among::new("avalo", 5, 1557, 97),
    Among::new("evalo", 5, 1557, 96),
    Among::new("ivalo", 5, 1557, 98),
    Among::new("ovalo", 5, 1557, 76),
    Among::new("uvalo", 5, 1557, 99),
    Among::new("ačalo", 5, 1557, 102),
    Among::new("elo", 3, -1, 83),
    Among::new("ilo", 3, -1, 116),
    Among::new("acilo", 5, 1578, 124),
    Among::new("lucilo", 6, 1578, 121),
    Among::new("nilo", 4, 1578, 103),
    Among::new("rosilo", 6, 1578, 127),
    Among::new("jetilo", 6, 1578, 118),
    Among::new("ačilo", 5, 1578, 101),
    Among::new("lučilo", 6, 1578, 117),
    Among::new("rošilo", 6, 1578, 90),
    Among::new("aslo", 4, -1, 115),
    Among::new("nulo", 4, -1, 13),
    Among::new("amo", 3, -1, 104),
    Among::new("acamo", 5, 1589, 128),
    Among::new("ramo", 4, 1589, 52),
    Among::new("iramo", 5, 1591, 100),
    Among::new("uramo", 5, 1591, 105),
    Among::new("tamo", 4, 1589, 113),
    Among::new("avamo", 5, 1589, 97),
    Among::new("evamo", 5, 1589, 96),
    Among::new("ivamo", 5, 1589, 98),
    Among::new("uvamo", 5, 1589, 99),
    Among::new("ačamo", 5, 1589, 102),
    Among::new("emo", 3, -1, 119),
    Among::new("astademo", 8, 1600, 110),
    Among::new("istademo", 8, 1600, 111),
    Among::new("ostademo", 8, 1600, 112),
    Among::new("astajemo", 8, 1600, 106),
    Among::new("istajemo", 8, 1600, 107),
    Among::new("ostajemo", 8, 1600, 108),
    Among::new("ijemo", 5, 1600, 116),
    Among::new("injemo", 6, 1600, 114),
    Among::new("ujemo", 5, 1600, 25),
    Among::new("lucujemo", 8, 1609, 121),
    Among::new("irujemo", 7, 1609, 100),
    Among::new("lučujemo", 8, 1609, 117),
    Among::new("lemo", 4, 1600, 51),
    Among::new("nemo", 4, 1600, 13),
    Among::new("astanemo", 8, 1614, 110),
    Among::new("istanemo", 8, 1614, 111),
    Among::new("ostanemo", 8, 1614, 112),
    Among::new("etemo", 5, 1600, 70),
    Among::new("astemo", 6, 1600, 115),
    Among::new("imo", 3, -1, 116),
    Among::new("acimo", 5, 1620, 124),
    Among::new("lucimo", 6, 1620, 121),
    Among::new("nimo", 4, 1620, 13),
    Among::new("astanimo", 8, 1623, 110),
    Among::new("istanimo", 8, 1623, 111),
    Among::new("ostanimo", 8, 1623, 112),
    Among::new("rosimo", 6, 1620, 127),
    Among::new("etimo", 5, 1620, 70),
    Among::new("jetimo", 6, 1628, 118),
    Among::new("astimo", 6, 1620, 115),
    Among::new("ačimo", 5, 1620, 101),
    Among::new("lučimo", 6, 1620, 117),
    Among::new("rošimo", 6, 1620, 90),
    Among::new("ajmo", 4, -1, 104),
    Among::new("urajmo", 6, 1634, 105),
    Among::new("tajmo", 5, 1634, 113),
    Among::new("astajmo", 7, 1636, 106),
    Among::new("istajmo", 7, 1636, 107),
    Among::new("ostajmo", 7, 1636, 108),
    Among::new("avajmo", 6, 1634, 97),
    Among::new("evajmo", 6, 1634, 96),
    Among::new("ivajmo", 6, 1634, 98),
    Among::new("uvajmo", 6, 1634, 99),
    Among::new("ijmo", 4, -1, 116),
    Among::new("ujmo", 4, -1, 25),
    Among::new("lucujmo", 7, 1645, 121),
    Among::new("irujmo", 6, 1645, 100),
    Among::new("lučujmo", 7, 1645, 117),
    Among::new("asmo", 4, -1, 104),
    Among::new("acasmo", 6, 1649, 128),
    Among::new("astajasmo", 9, 1649, 106),
    Among::new("istajasmo", 9, 1649, 107),
    Among::new("ostajasmo", 9, 1649, 108),
    Among::new("injasmo", 7, 1649, 114),
    Among::new("irasmo", 6, 1649, 100),
    Among::new("urasmo", 6, 1649, 105),
    Among::new("tasmo", 5, 1649, 113),
    Among::new("avasmo", 6, 1649, 97),
    Among::new("evasmo", 6, 1649, 96),
    Among::new("ivasmo", 6, 1649, 98),
    Among::new("ovasmo", 6, 1649, 76),
    Among::new("uvasmo", 6, 1649, 99),
    Among::new("ačasmo", 6, 1649, 102),
    Among::new("ismo", 4, -1, 116),
    Among::new("acismo", 6, 1664, 124),
    Among::new("lucismo", 7, 1664, 121),
    Among::new("nismo", 5, 1664, 103),
    Among::new("rosismo", 7, 1664, 127),
    Among::new("jetismo", 7, 1664, 118),
    Among::new("ačismo", 6, 1664, 101),
    Among::new("lučismo", 7, 1664, 117),
    Among::new("rošismo", 7, 1664, 90),
    Among::new("astadosmo", 9, -1, 110),
    Among::new("istadosmo", 9, -1, 111),
    Among::new("ostadosmo", 9, -1, 112),
    Among::new("nusmo", 5, -1, 13),
    Among::new("no", 2, -1, 13),
    Among::new("ano", 3, 1677, 104),
    Among::new("acano", 5, 1678, 128),
    Among::new("urano", 5, 1678, 105),
    Among::new("tano", 4, 1678, 113),
    Among::new("avano", 5, 1678, 97),
    Among::new("evano", 5, 1678, 96),
    Among::new("ivano", 5, 1678, 98),
    Among::new("uvano", 5, 1678, 99),
    Among::new("ačano", 5, 1678, 102),
    Among::new("aceno", 5, 1677, 124),
    Among::new("luceno", 6, 1677, 121),
    Among::new("ačeno", 5, 1677, 101),
    Among::new("lučeno", 6, 1677, 117),
    Among::new("ino", 3, 1677, 11),
    Among::new("cino", 4, 1691, 137),
    Among::new("čino", 4, 1691, 89),
    Among::new("ato", 3, -1, 120),
    Among::new("ikato", 5, 1694, 68),
    Among::new("lato", 4, 1694, 69),
    Among::new("eto", 3, -1, 70),
    Among::new("evito", 5, -1, 92),
    Among::new("ovito", 5, -1, 93),
    Among::new("asto", 4, -1, 94),
    Among::new("esto", 4, -1, 71),
    Among::new("isto", 4, -1, 72),
    Among::new("ksto", 4, -1, 73),
    Among::new("osto", 4, -1, 74),
    Among::new("nuto", 4, -1, 13),
    Among::new("nuo", 3, -1, 13),
    Among::new("avo", 3, -1, 77),
    Among::new("evo", 3, -1, 78),
    Among::new("ivo", 3, -1, 79),
    Among::new("ovo", 3, -1, 80),
    Among::new("stvo", 4, -1, 3),
    Among::new("štvo", 4, -1, 4),
    Among::new("as", 2, -1, 161),
    Among::new("acas", 4, 1713, 128),
    Among::new("iras", 4, 1713, 155),
    Among::new("uras", 4, 1713, 156),
    Among::new("tas", 3, 1713, 160),
    Among::new("avas", 4, 1713, 144),
    Among::new("evas", 4, 1713, 145),
    Among::new("ivas", 4, 1713, 146),
    Among::new("uvas", 4, 1713, 147),
    Among::new("es", 2, -1, 163),
    Among::new("astades", 7, 1722, 141),
    Among::new("istades", 7, 1722, 142),
    Among::new("ostades", 7, 1722, 143),
    Among::new("astajes", 7, 1722, 138),
    Among::new("istajes", 7, 1722, 139),
    Among::new("ostajes", 7, 1722, 140),
    Among::new("ijes", 4, 1722, 162),
    Among::new("injes", 5, 1722, 150),
    Among::new("ujes", 4, 1722, 157),
    Among::new("lucujes", 7, 1731, 121),
    Among::new("irujes", 6, 1731, 155),
    Among::new("nes", 3, 1722, 164),
    Among::new("astanes", 7, 1734, 141),
    Among::new("istanes", 7, 1734, 142),
    Among::new("ostanes", 7, 1734, 143),
    Among::new("etes", 4, 1722, 153),
    Among::new("astes", 5, 1722, 136),
    Among::new("is", 2, -1, 162),
    Among::new("acis", 4, 1740, 124),
    Among::new("lucis", 5, 1740, 121),
    Among::new("nis", 3, 1740, 158),
    Among::new("rosis", 5, 1740, 127),
    Among::new("jetis", 5, 1740, 149),
    Among::new("at", 2, -1, 104),
    Among::new("acat", 4, 1746, 128),
    Among::new("astajat", 7, 1746, 106),
    Among::new("istajat", 7, 1746, 107),
    Among::new("ostajat", 7, 1746, 108),
    Among::new("injat", 5, 1746, 114),
    Among::new("irat", 4, 1746, 100),
    Among::new("urat", 4, 1746, 105),
    Among::new("tat", 3, 1746, 113),
    Among::new("astat", 5, 1754, 110),
    Among::new("istat", 5, 1754, 111),
    Among::new("ostat", 5, 1754, 112),
    Among::new("avat", 4, 1746, 97),
    Among::new("evat", 4, 1746, 96),
    Among::new("ivat", 4, 1746, 98),
    Among::new("irivat", 6, 1760, 100),
    Among::new("ovat", 4, 1746, 76),
    Among::new("uvat", 4, 1746, 99),
    Among::new("ačat", 4, 1746, 102),
    Among::new("it", 2, -1, 116),
    Among::new("acit", 4, 1765, 124),
    Among::new("lucit", 5, 1765, 121),
    Among::new("rosit", 5, 1765, 127),
    Among::new("jetit", 5, 1765, 118),
    Among::new("ačit", 4, 1765, 101),
    Among::new("lučit", 5, 1765, 117),
    Among::new("rošit", 5, 1765, 90),
    Among::new("nut", 3, -1, 13),
    Among::new("astadu", 6, -1, 110),
    Among::new("istadu", 6, -1, 111),
    Among::new("ostadu", 6, -1, 112),
    Among::new("gu", 2, -1, 20),
    Among::new("logu", 4, 1777, 19),
    Among::new("ugu", 3, 1777, 18),
    Among::new("ahu", 3, -1, 104),
    Among::new("acahu", 5, 1780, 128),
    Among::new("astajahu", 8, 1780, 106),
    Among::new("istajahu", 8, 1780, 107),
    Among::new("ostajahu", 8, 1780, 108),
    Among::new("injahu", 6, 1780, 114),
    Among::new("irahu", 5, 1780, 100),
    Among::new("urahu", 5, 1780, 105),
    Among::new("avahu", 5, 1780, 97),
    Among::new("evahu", 5, 1780, 96),
    Among::new("ivahu", 5, 1780, 98),
    Among::new("ovahu", 5, 1780, 76),
    Among::new("uvahu", 5, 1780, 99),
    Among::new("ačahu", 5, 1780, 102),
    Among::new("aju", 3, -1, 104),
    Among::new("caju", 4, 1794, 26),
    Among::new("acaju", 5, 1795, 128),
    Among::new("laju", 4, 1794, 30),
    Among::new("raju", 4, 1794, 31),
    Among::new("iraju", 5, 1798, 100),
    Among::new("uraju", 5, 1798, 105),
    Among::new("taju", 4, 1794, 113),
    Among::new("astaju", 6, 1801, 106),
    Among::new("istaju", 6, 1801, 107),
    Among::new("ostaju", 6, 1801, 108),
    Among::new("avaju", 5, 1794, 97),
    Among::new("evaju", 5, 1794, 96),
    Among::new("ivaju", 5, 1794, 98),
    Among::new("uvaju", 5, 1794, 99),
    Among::new("ćaju", 4, 1794, 28),
    Among::new("čaju", 4, 1794, 27),
    Among::new("ačaju", 5, 1810, 102),
    Among::new("đaju", 4, 1794, 29),
    Among::new("iju", 3, -1, 116),
    Among::new("biju", 4, 1813, 32),
    Among::new("ciju", 4, 1813, 33),
    Among::new("diju", 4, 1813, 34),
    Among::new("fiju", 4, 1813, 40),
    Among::new("giju", 4, 1813, 39),
    Among::new("anjiju", 6, 1813, 84),
    Among::new("enjiju", 6, 1813, 85),
    Among::new("snjiju", 6, 1813, 122),
    Among::new("šnjiju", 6, 1813, 86),
    Among::new("kiju", 4, 1813, 95),
    Among::new("liju", 4, 1813, 24),
    Among::new("eliju", 5, 1824, 83),
    Among::new("miju", 4, 1813, 37),
    Among::new("niju", 4, 1813, 13),
    Among::new("ganiju", 6, 1827, 9),
    Among::new("maniju", 6, 1827, 6),
    Among::new("paniju", 6, 1827, 7),
    Among::new("raniju", 6, 1827, 8),
    Among::new("taniju", 6, 1827, 5),
    Among::new("piju", 4, 1813, 41),
    Among::new("riju", 4, 1813, 42),
    Among::new("rariju", 6, 1834, 21),
    Among::new("siju", 4, 1813, 23),
    Among::new("osiju", 5, 1836, 123),
    Among::new("tiju", 4, 1813, 44),
    Among::new("atiju", 5, 1838, 120),
    Among::new("otiju", 5, 1838, 22),
    Among::new("aviju", 5, 1813, 77),
    Among::new("eviju", 5, 1813, 78),
    Among::new("iviju", 5, 1813, 79),
    Among::new("oviju", 5, 1813, 80),
    Among::new("ziju", 4, 1813, 45),
    Among::new("ošiju", 5, 1813, 91),
    Among::new("žiju", 4, 1813, 38),
    Among::new("anju", 4, -1, 84),
    Among::new("enju", 4, -1, 85),
    Among::new("snju", 4, -1, 122),
    Among::new("šnju", 4, -1, 86),
    Among::new("uju", 3, -1, 25),
    Among::new("lucuju", 6, 1852, 121),
    Among::new("iruju", 5, 1852, 100),
    Among::new("lučuju", 6, 1852, 117),
    Among::new("ku", 2, -1, 95),
    Among::new("sku", 3, 1856, 1),
    Among::new("šku", 3, 1856, 2),
    Among::new("alu", 3, -1, 104),
    Among::new("ijalu", 5, 1859, 47),
    Among::new("nalu", 4, 1859, 46),
    Among::new("elu", 3, -1, 83),
    Among::new("ilu", 3, -1, 116),
    Among::new("ozilu", 5, 1863, 48),
    Among::new("olu", 3, -1, 50),
    Among::new("ramu", 4, -1, 52),
    Among::new("acemu", 5, -1, 124),
    Among::new("ecemu", 5, -1, 125),
    Among::new("ucemu", 5, -1, 126),
    Among::new("anjijemu", 8, -1, 84),
    Among::new("enjijemu", 8, -1, 85),
    Among::new("snjijemu", 8, -1, 122),
    Among::new("šnjijemu", 8, -1, 86),
    Among::new("kijemu", 6, -1, 95),
    Among::new("skijemu", 7, 1874, 1),
    Among::new("škijemu", 7, 1874, 2),
    Among::new("elijemu", 7, -1, 83),
    Among::new("nijemu", 6, -1, 13),
    Among::new("osijemu", 7, -1, 123),
    Among::new("atijemu", 7, -1, 120),
    Among::new("evitijemu", 9, -1, 92),
    Among::new("ovitijemu", 9, -1, 93),
    Among::new("astijemu", 8, -1, 94),
    Among::new("avijemu", 7, -1, 77),
    Among::new("evijemu", 7, -1, 78),
    Among::new("ivijemu", 7, -1, 79),
    Among::new("ovijemu", 7, -1, 80),
    Among::new("ošijemu", 7, -1, 91),
    Among::new("anjemu", 6, -1, 84),
    Among::new("enjemu", 6, -1, 85),
    Among::new("snjemu", 6, -1, 122),
    Among::new("šnjemu", 6, -1, 86),
    Among::new("kemu", 4, -1, 95),
    Among::new("skemu", 5, 1893, 1),
    Among::new("škemu", 5, 1893, 2),
    Among::new("lemu", 4, -1, 51),
    Among::new("elemu", 5, 1896, 83),
    Among::new("nemu", 4, -1, 13),
    Among::new("anemu", 5, 1898, 10),
    Among::new("enemu", 5, 1898, 87),
    Among::new("snemu", 5, 1898, 159),
    Among::new("šnemu", 5, 1898, 88),
    Among::new("osemu", 5, -1, 123),
    Among::new("atemu", 5, -1, 120),
    Among::new("evitemu", 7, -1, 92),
    Among::new("ovitemu", 7, -1, 93),
    Among::new("astemu", 6, -1, 94),
    Among::new("avemu", 5, -1, 77),
    Among::new("evemu", 5, -1, 78),
    Among::new("ivemu", 5, -1, 79),
    Among::new("ovemu", 5, -1, 80),
    Among::new("aćemu", 5, -1, 14),
    Among::new("ećemu", 5, -1, 15),
    Among::new("ućemu", 5, -1, 16),
    Among::new("ošemu", 5, -1, 91),
    Among::new("acomu", 5, -1, 124),
    Among::new("ecomu", 5, -1, 125),
    Among::new("ucomu", 5, -1, 126),
    Among::new("anjomu", 6, -1, 84),
    Among::new("enjomu", 6, -1, 85),
    Among::new("snjomu", 6, -1, 122),
    Among::new("šnjomu", 6, -1, 86),
    Among::new("komu", 4, -1, 95),
    Among::new("skomu", 5, 1923, 1),
    Among::new("škomu", 5, 1923, 2),
    Among::new("elomu", 5, -1, 83),
    Among::new("nomu", 4, -1, 13),
    Among::new("cinomu", 6, 1927, 137),
    Among::new("činomu", 6, 1927, 89),
    Among::new("osomu", 5, -1, 123),
    Among::new("atomu", 5, -1, 120),
    Among::new("evitomu", 7, -1, 92),
    Among::new("ovitomu", 7, -1, 93),
    Among::new("astomu", 6, -1, 94),
    Among::new("avomu", 5, -1, 77),
    Among::new("evomu", 5, -1, 78),
    Among::new("ivomu", 5, -1, 79),
    Among::new("ovomu", 5, -1, 80),
    Among::new("aćomu", 5, -1, 14),
    Among::new("ećomu", 5, -1, 15),
    Among::new("ućomu", 5, -1, 16),
    Among::new("ošomu", 5, -1, 91),
    Among::new("nu", 2, -1, 13),
    Among::new("anu", 3, 1943, 10),
    Among::new("astanu", 6, 1944, 110),
    Among::new("istanu", 6, 1944, 111),
    Among::new("ostanu", 6, 1944, 112),
    Among::new("inu", 3, 1943, 11),
    Among::new("cinu", 4, 1948, 137),
    Among::new("aninu", 5, 1948, 10),
    Among::new("činu", 4, 1948, 89),
    Among::new("onu", 3, 1943, 12),
    Among::new("aru", 3, -1, 53),
    Among::new("dru", 3, -1, 54),
    Among::new("eru", 3, -1, 55),
    Among::new("oru", 3, -1, 56),
    Among::new("basu", 4, -1, 135),
    Among::new("gasu", 4, -1, 131),
    Among::new("jasu", 4, -1, 129),
    Among::new("kasu", 4, -1, 133),
    Among::new("nasu", 4, -1, 132),
    Among::new("tasu", 4, -1, 130),
    Among::new("vasu", 4, -1, 134),
    Among::new("esu", 3, -1, 57),
    Among::new("isu", 3, -1, 58),
    Among::new("osu", 3, -1, 123),
    Among::new("atu", 3, -1, 120),
    Among::new("ikatu", 5, 1967, 68),
    Among::new("latu", 4, 1967, 69),
    Among::new("etu", 3, -1, 70),
    Among::new("evitu", 5, -1, 92),
    Among::new("ovitu", 5, -1, 93),
    Among::new("astu", 4, -1, 94),
    Among::new("estu", 4, -1, 71),
    Among::new("istu", 4, -1, 72),
    Among::new("kstu", 4, -1, 73),
    Among::new("ostu", 4, -1, 74),
    Among::new("ištu", 4, -1, 75),
    Among::new("avu", 3, -1, 77),
    Among::new("evu", 3, -1, 78),
    Among::new("ivu", 3, -1, 79),
    Among::new("ovu", 3, -1, 80),
    Among::new("lovu", 4, 1982, 82),
    Among::new("movu", 4, 1982, 81),
    Among::new("stvu", 4, -1, 3),
    Among::new("štvu", 4, -1, 4),
    Among::new("bašu", 4, -1, 63),
    Among::new("gašu", 4, -1, 64),
    Among::new("jašu", 4, -1, 61),
    Among::new("kašu", 4, -1, 62),
    Among::new("našu", 4, -1, 60),
    Among::new("tašu", 4, -1, 59),
    Among::new("vašu", 4, -1, 65),
    Among::new("ešu", 3, -1, 66),
    Among::new("išu", 3, -1, 67),
    Among::new("ošu", 3, -1, 91),
    Among::new("avav", 4, -1, 97),
    Among::new("evav", 4, -1, 96),
    Among::new("ivav", 4, -1, 98),
    Among::new("uvav", 4, -1, 99),
    Among::new("kov", 3, -1, 95),
    Among::new("aš", 2, -1, 104),
    Among::new("iraš", 4, 2002, 100),
    Among::new("uraš", 4, 2002, 105),
    Among::new("taš", 3, 2002, 113),
    Among::new("avaš", 4, 2002, 97),
    Among::new("evaš", 4, 2002, 96),
    Among::new("ivaš", 4, 2002, 98),
    Among::new("uvaš", 4, 2002, 99),
    Among::new("ačaš", 4, 2002, 102),
    Among::new("eš", 2, -1, 119),
    Among::new("astadeš", 7, 2011, 110),
    Among::new("istadeš", 7, 2011, 111),
    Among::new("ostadeš", 7, 2011, 112),
    Among::new("astaješ", 7, 2011, 106),
    Among::new("istaješ", 7, 2011, 107),
    Among::new("ostaješ", 7, 2011, 108),
    Among::new("iješ", 4, 2011, 116),
    Among::new("inješ", 5, 2011, 114),
    Among::new("uješ", 4, 2011, 25),
    Among::new("iruješ", 6, 2020, 100),
    Among::new("lučuješ", 7, 2020, 117),
    Among::new("neš", 3, 2011, 13),
    Among::new("astaneš", 7, 2023, 110),
    Among::new("istaneš", 7, 2023, 111),
    Among::new("ostaneš", 7, 2023, 112),
    Among::new("eteš", 4, 2011, 70),
    Among::new("asteš", 5, 2011, 115),
    Among::new("iš", 2, -1, 116),
    Among::new("niš", 3, 2029, 103),
    Among::new("jetiš", 5, 2029, 118),
    Among::new("ačiš", 4, 2029, 101),
    Among::new("lučiš", 5, 2029, 117),
    Among::new("rošiš", 5, 2029, 90),
];

const A_3: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("oga", 3, 0, 1),
    Among::new("ama", 3, 0, 1),
    Among::new("ima", 3, 0, 1),
    Among::new("ena", 3, 0, 1),
    Among::new("e", 1, -1, 1),
    Among::new("og", 2, -1, 1),
    Among::new("anog", 4, 6, 1),
    Among::new("enog", 4, 6, 1),
    Among::new("anih", 4, -1, 1),
    Among::new("enih", 4, -1, 1),
    Among::new("i", 1, -1, 1),
    Among::new("ani", 3, 11, 1),
    Among::new("eni", 3, 11, 1),
    Among::new("anoj", 4, -1, 1),
    Among::new("enoj", 4, -1, 1),
    Among::new("anim", 4, -1, 1),
    Among::new("enim", 4, -1, 1),
    Among::new("om", 2, -1, 1),
    Among::new("enom", 4, 18, 1),
    Among::new("o", 1, -1, 1),
    Among::new("ano", 3, 20, 1),
    Among::new("eno", 3, 20, 1),
    Among::new("ost", 3, -1, 1),
    Among::new("u", 1, -1, 1),
    Among::new("enu", 3, 24, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut among_var: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut B_no_diacritics: bool;
    let mut v_13: isize;
    let mut I_p1: isize;
    let mut v_14: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    'lab0_1: {
        v_1 = m.cursor;
        'lab1_2: {
            'repeat3: loop {
                v_2 = m.cursor;
                'lab2_4: {
                    'repeat5: loop {
                        v_3 = m.cursor;
                        'lab3_6: {
                            m.bra = m.cursor;
                            among_var = m.find_among(A_0)?;
                            if among_var == 0 {
                                break 'lab3_6;
                            }
                            m.ket = m.cursor;
                            m.slice_from(pick(AS_0, among_var - 1)?)?;
                            m.cursor = v_3;
                            break 'repeat5;
                        }
                        m.cursor = v_3;
                        if m.cursor >= m.limit {
                            break 'lab2_4;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat3;
                }
                m.cursor = v_2;
                break 'repeat3;
            }
        }
        m.cursor = v_1;
    }
    'lab0_7: {
        v_4 = m.cursor;
        'lab1_8: {
            'repeat9: loop {
                v_5 = m.cursor;
                'lab2_10: {
                    'repeat11: loop {
                        v_6 = m.cursor;
                        'lab3_12: {
                            if !m.in_grouping(&G_CA)? {
                                break 'lab3_12;
                            }
                            m.bra = m.cursor;
                            if !m.eq_s("ije")? {
                                break 'lab3_12;
                            }
                            m.ket = m.cursor;
                            if !m.in_grouping(&G_CA)? {
                                break 'lab3_12;
                            }
                            m.slice_from("e")?;
                            m.cursor = v_6;
                            break 'repeat11;
                        }
                        m.cursor = v_6;
                        if m.cursor >= m.limit {
                            break 'lab2_10;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat9;
                }
                m.cursor = v_5;
                break 'repeat9;
            }
        }
        m.cursor = v_4;
        v_7 = m.cursor;
        'lab1_13: {
            'repeat14: loop {
                v_8 = m.cursor;
                'lab2_15: {
                    'repeat16: loop {
                        v_9 = m.cursor;
                        'lab3_17: {
                            if !m.in_grouping(&G_CA)? {
                                break 'lab3_17;
                            }
                            m.bra = m.cursor;
                            if !m.eq_s("je")? {
                                break 'lab3_17;
                            }
                            m.ket = m.cursor;
                            if !m.in_grouping(&G_CA)? {
                                break 'lab3_17;
                            }
                            m.slice_from("e")?;
                            m.cursor = v_9;
                            break 'repeat16;
                        }
                        m.cursor = v_9;
                        if m.cursor >= m.limit {
                            break 'lab2_15;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat14;
                }
                m.cursor = v_8;
                break 'repeat14;
            }
        }
        m.cursor = v_7;
        v_10 = m.cursor;
        'lab1_18: {
            'repeat19: loop {
                v_11 = m.cursor;
                'lab2_20: {
                    'repeat21: loop {
                        v_12 = m.cursor;
                        'lab3_22: {
                            m.bra = m.cursor;
                            if !m.eq_s("dj")? {
                                break 'lab3_22;
                            }
                            m.ket = m.cursor;
                            m.slice_from("đ")?;
                            m.cursor = v_12;
                            break 'repeat21;
                        }
                        m.cursor = v_12;
                        if m.cursor >= m.limit {
                            break 'lab2_20;
                        }
                        m.cursor += 1;
                    }
                    continue 'repeat19;
                }
                m.cursor = v_11;
                break 'repeat19;
            }
        }
        m.cursor = v_10;
    }
    'lab0_23: {
        B_no_diacritics = true;
        v_13 = m.cursor;
        'lab1_24: {
            if !m.go_out_grouping(&G_SA)? {
                break 'lab1_24;
            }
            m.cursor += 1;
            B_no_diacritics = false;
        }
        m.cursor = v_13;
        I_p1 = m.limit;
        v_14 = m.cursor;
        'lab1_25: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_25;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
            if I_p1 > 1 {
                break 'lab1_25;
            }
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_25;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
        }
        m.cursor = v_14;
        v_15 = m.cursor;
        'lab1_26: {
            'repeat27: loop {
                'lab2_28: {
                    if m.cursor == m.limit || m.char_at(m.cursor)? != 'r' {
                        break 'lab2_28;
                    }
                    m.cursor += 1;
                    break 'repeat27;
                }
                if m.cursor >= m.limit {
                    break 'lab1_26;
                }
                m.cursor += 1;
            }
            'repeat29: {
                'lab2_30: {
                    if m.cursor < 2 {
                        break 'lab2_30;
                    }
                    break 'repeat29;
                }
                if !m.go_in_grouping(&G_RG)? {
                    break 'lab1_26;
                }
                m.cursor += 1;
            }
            if I_p1 - m.cursor < 2 {
                break 'lab1_26;
            }
            I_p1 = m.cursor;
        }
        m.cursor = v_15;
    }
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_16 = m.limit - m.cursor;
    'lab0_31: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_1)?;
        if among_var == 0 {
            break 'lab0_31;
        }
        m.bra = m.cursor;
        match among_var {
            1 => {
                m.slice_from("loga")?;
            }
            2 => {
                m.slice_from("peh")?;
            }
            3 => {
                m.slice_from("vojka")?;
            }
            4 => {
                m.slice_from("bojka")?;
            }
            5 => {
                m.slice_from("jak")?;
            }
            6 => {
                m.slice_from("čajni")?;
            }
            7 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("cajni")?;
            }
            8 => {
                m.slice_from("erni")?;
            }
            9 => {
                m.slice_from("larni")?;
            }
            10 => {
                m.slice_from("esni")?;
            }
            11 => {
                m.slice_from("anjca")?;
            }
            12 => {
                m.slice_from("ajca")?;
            }
            13 => {
                m.slice_from("ljca")?;
            }
            14 => {
                m.slice_from("ejca")?;
            }
            15 => {
                m.slice_from("ojca")?;
            }
            16 => {
                m.slice_from("ajka")?;
            }
            17 => {
                m.slice_from("ojka")?;
            }
            18 => {
                m.slice_from("šca")?;
            }
            19 => {
                m.slice_from("ing")?;
            }
            20 => {
                m.slice_from("tvenik")?;
            }
            21 => {
                m.slice_from("tetika")?;
            }
            22 => {
                m.slice_from("nstva")?;
            }
            23 => {
                m.slice_from("nik")?;
            }
            24 => {
                m.slice_from("tik")?;
            }
            25 => {
                m.slice_from("zik")?;
            }
            26 => {
                m.slice_from("snik")?;
            }
            27 => {
                m.slice_from("kusi")?;
            }
            28 => {
                m.slice_from("kusni")?;
            }
            29 => {
                m.slice_from("kustva")?;
            }
            30 => {
                m.slice_from("dušni")?;
            }
            31 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("dusni")?;
            }
            32 => {
                m.slice_from("antni")?;
            }
            33 => {
                m.slice_from("bilni")?;
            }
            34 => {
                m.slice_from("tilni")?;
            }
            35 => {
                m.slice_from("avilni")?;
            }
            36 => {
                m.slice_from("silni")?;
            }
            37 => {
                m.slice_from("gilni")?;
            }
            38 => {
                m.slice_from("rilni")?;
            }
            39 => {
                m.slice_from("nilni")?;
            }
            40 => {
                m.slice_from("alni")?;
            }
            41 => {
                m.slice_from("ozni")?;
            }
            42 => {
                m.slice_from("ravi")?;
            }
            43 => {
                m.slice_from("stavni")?;
            }
            44 => {
                m.slice_from("pravni")?;
            }
            45 => {
                m.slice_from("tivni")?;
            }
            46 => {
                m.slice_from("sivni")?;
            }
            47 => {
                m.slice_from("atni")?;
            }
            48 => {
                m.slice_from("enta")?;
            }
            49 => {
                m.slice_from("tetni")?;
            }
            50 => {
                m.slice_from("pletni")?;
            }
            51 => {
                m.slice_from("šavi")?;
            }
            52 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("savi")?;
            }
            53 => {
                m.slice_from("anta")?;
            }
            54 => {
                m.slice_from("ačka")?;
            }
            55 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("acka")?;
            }
            56 => {
                m.slice_from("uška")?;
            }
            57 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("uska")?;
            }
            58 => {
                m.slice_from("atka")?;
            }
            59 => {
                m.slice_from("etka")?;
            }
            60 => {
                m.slice_from("itka")?;
            }
            61 => {
                m.slice_from("otka")?;
            }
            62 => {
                m.slice_from("utka")?;
            }
            63 => {
                m.slice_from("eskna")?;
            }
            64 => {
                m.slice_from("tični")?;
            }
            65 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("ticni")?;
            }
            66 => {
                m.slice_from("ojska")?;
            }
            67 => {
                m.slice_from("esma")?;
            }
            68 => {
                m.slice_from("metra")?;
            }
            69 => {
                m.slice_from("centra")?;
            }
            70 => {
                m.slice_from("istra")?;
            }
            71 => {
                m.slice_from("osti")?;
            }
            72 => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("osti")?;
            }
            73 => {
                m.slice_from("dba")?;
            }
            74 => {
                m.slice_from("čka")?;
            }
            75 => {
                m.slice_from("mca")?;
            }
            76 => {
                m.slice_from("nca")?;
            }
            77 => {
                m.slice_from("voljni")?;
            }
            78 => {
                m.slice_from("anki")?;
            }
            79 => {
                m.slice_from("vca")?;
            }
            80 => {
                m.slice_from("sca")?;
            }
            81 => {
                m.slice_from("rca")?;
            }
            82 => {
                m.slice_from("alca")?;
            }
            83 => {
                m.slice_from("elca")?;
            }
            84 => {
                m.slice_from("olca")?;
            }
            85 => {
                m.slice_from("njca")?;
            }
            86 => {
                m.slice_from("ekta")?;
            }
            87 => {
                m.slice_from("izma")?;
            }
            88 => {
                m.slice_from("jebi")?;
            }
            89 => {
                m.slice_from("baci")?;
            }
            90 => {
                m.slice_from("ašni")?;
            }
            _ => {
                if !B_no_diacritics {
                    break 'lab0_31;
                }
                m.slice_from("asni")?;
            }
        }
    }
    m.cursor = m.limit - v_16;
    v_17 = m.limit - m.cursor;
    'lab0_32: {
        'repeat33: {
            v_18 = m.limit - m.cursor;
            'lab1_34: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_2)?;
                if among_var == 0 {
                    break 'lab1_34;
                }
                m.bra = m.cursor;
                if I_p1 > m.cursor {
                    break 'lab1_34;
                }
                match among_var {
                    1 => {
                        m.slice_from("sk")?;
                    }
                    2 => {
                        m.slice_from("šk")?;
                    }
                    3 => {
                        m.slice_from("stv")?;
                    }
                    4 => {
                        m.slice_from("štv")?;
                    }
                    5 => {
                        m.slice_from("tanij")?;
                    }
                    6 => {
                        m.slice_from("manij")?;
                    }
                    7 => {
                        m.slice_from("panij")?;
                    }
                    8 => {
                        m.slice_from("ranij")?;
                    }
                    9 => {
                        m.slice_from("ganij")?;
                    }
                    10 => {
                        m.slice_from("an")?;
                    }
                    11 => {
                        m.slice_from("in")?;
                    }
                    12 => {
                        m.slice_from("on")?;
                    }
                    13 => {
                        m.slice_from("n")?;
                    }
                    14 => {
                        m.slice_from("ać")?;
                    }
                    15 => {
                        m.slice_from("eć")?;
                    }
                    16 => {
                        m.slice_from("uć")?;
                    }
                    17 => {
                        m.slice_from("ugov")?;
                    }
                    18 => {
                        m.slice_from("ug")?;
                    }
                    19 => {
                        m.slice_from("log")?;
                    }
                    20 => {
                        m.slice_from("g")?;
                    }
                    21 => {
                        m.slice_from("rari")?;
                    }
                    22 => {
                        m.slice_from("oti")?;
                    }
                    23 => {
                        m.slice_from("si")?;
                    }
                    24 => {
                        m.slice_from("li")?;
                    }
                    25 => {
                        m.slice_from("uj")?;
                    }
                    26 => {
                        m.slice_from("caj")?;
                    }
                    27 => {
                        m.slice_from("čaj")?;
                    }
                    28 => {
                        m.slice_from("ćaj")?;
                    }
                    29 => {
                        m.slice_from("đaj")?;
                    }
                    30 => {
                        m.slice_from("laj")?;
                    }
                    31 => {
                        m.slice_from("raj")?;
                    }
                    32 => {
                        m.slice_from("bij")?;
                    }
                    33 => {
                        m.slice_from("cij")?;
                    }
                    34 => {
                        m.slice_from("dij")?;
                    }
                    35 => {
                        m.slice_from("lij")?;
                    }
                    36 => {
                        m.slice_from("nij")?;
                    }
                    37 => {
                        m.slice_from("mij")?;
                    }
                    38 => {
                        m.slice_from("žij")?;
                    }
                    39 => {
                        m.slice_from("gij")?;
                    }
                    40 => {
                        m.slice_from("fij")?;
                    }
                    41 => {
                        m.slice_from("pij")?;
                    }
                    42 => {
                        m.slice_from("rij")?;
                    }
                    43 => {
                        m.slice_from("sij")?;
                    }
                    44 => {
                        m.slice_from("tij")?;
                    }
                    45 => {
                        m.slice_from("zij")?;
                    }
                    46 => {
                        m.slice_from("nal")?;
                    }
                    47 => {
                        m.slice_from("ijal")?;
                    }
                    48 => {
                        m.slice_from("ozil")?;
                    }
                    49 => {
                        m.slice_from("olov")?;
                    }
                    50 => {
                        m.slice_from("ol")?;
                    }
                    51 => {
                        m.slice_from("lem")?;
                    }
                    52 => {
                        m.slice_from("ram")?;
                    }
                    53 => {
                        m.slice_from("ar")?;
                    }
                    54 => {
                        m.slice_from("dr")?;
                    }
                    55 => {
                        m.slice_from("er")?;
                    }
                    56 => {
                        m.slice_from("or")?;
                    }
                    57 => {
                        m.slice_from("es")?;
                    }
                    58 => {
                        m.slice_from("is")?;
                    }
                    59 => {
                        m.slice_from("taš")?;
                    }
                    60 => {
                        m.slice_from("naš")?;
                    }
                    61 => {
                        m.slice_from("jaš")?;
                    }
                    62 => {
                        m.slice_from("kaš")?;
                    }
                    63 => {
                        m.slice_from("baš")?;
                    }
                    64 => {
                        m.slice_from("gaš")?;
                    }
                    65 => {
                        m.slice_from("vaš")?;
                    }
                    66 => {
                        m.slice_from("eš")?;
                    }
                    67 => {
                        m.slice_from("iš")?;
                    }
                    68 => {
                        m.slice_from("ikat")?;
                    }
                    69 => {
                        m.slice_from("lat")?;
                    }
                    70 => {
                        m.slice_from("et")?;
                    }
                    71 => {
                        m.slice_from("est")?;
                    }
                    72 => {
                        m.slice_from("ist")?;
                    }
                    73 => {
                        m.slice_from("kst")?;
                    }
                    74 => {
                        m.slice_from("ost")?;
                    }
                    75 => {
                        m.slice_from("išt")?;
                    }
                    76 => {
                        m.slice_from("ova")?;
                    }
                    77 => {
                        m.slice_from("av")?;
                    }
                    78 => {
                        m.slice_from("ev")?;
                    }
                    79 => {
                        m.slice_from("iv")?;
                    }
                    80 => {
                        m.slice_from("ov")?;
                    }
                    81 => {
                        m.slice_from("mov")?;
                    }
                    82 => {
                        m.slice_from("lov")?;
                    }
                    83 => {
                        m.slice_from("el")?;
                    }
                    84 => {
                        m.slice_from("anj")?;
                    }
                    85 => {
                        m.slice_from("enj")?;
                    }
                    86 => {
                        m.slice_from("šnj")?;
                    }
                    87 => {
                        m.slice_from("en")?;
                    }
                    88 => {
                        m.slice_from("šn")?;
                    }
                    89 => {
                        m.slice_from("čin")?;
                    }
                    90 => {
                        m.slice_from("roši")?;
                    }
                    91 => {
                        m.slice_from("oš")?;
                    }
                    92 => {
                        m.slice_from("evit")?;
                    }
                    93 => {
                        m.slice_from("ovit")?;
                    }
                    94 => {
                        m.slice_from("ast")?;
                    }
                    95 => {
                        m.slice_from("k")?;
                    }
                    96 => {
                        m.slice_from("eva")?;
                    }
                    97 => {
                        m.slice_from("ava")?;
                    }
                    98 => {
                        m.slice_from("iva")?;
                    }
                    99 => {
                        m.slice_from("uva")?;
                    }
                    100 => {
                        m.slice_from("ir")?;
                    }
                    101 => {
                        m.slice_from("ač")?;
                    }
                    102 => {
                        m.slice_from("ača")?;
                    }
                    103 => {
                        m.slice_from("ni")?;
                    }
                    104 => {
                        m.slice_from("a")?;
                    }
                    105 => {
                        m.slice_from("ur")?;
                    }
                    106 => {
                        m.slice_from("astaj")?;
                    }
                    107 => {
                        m.slice_from("istaj")?;
                    }
                    108 => {
                        m.slice_from("ostaj")?;
                    }
                    109 => {
                        m.slice_from("aj")?;
                    }
                    110 => {
                        m.slice_from("asta")?;
                    }
                    111 => {
                        m.slice_from("ista")?;
                    }
                    112 => {
                        m.slice_from("osta")?;
                    }
                    113 => {
                        m.slice_from("ta")?;
                    }
                    114 => {
                        m.slice_from("inj")?;
                    }
                    115 => {
                        m.slice_from("as")?;
                    }
                    116 => {
                        m.slice_from("i")?;
                    }
                    117 => {
                        m.slice_from("luč")?;
                    }
                    118 => {
                        m.slice_from("jeti")?;
                    }
                    119 => {
                        m.slice_from("e")?;
                    }
                    120 => {
                        m.slice_from("at")?;
                    }
                    121 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("luc")?;
                    }
                    122 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("snj")?;
                    }
                    123 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("os")?;
                    }
                    124 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ac")?;
                    }
                    125 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ec")?;
                    }
                    126 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("uc")?;
                    }
                    127 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("rosi")?;
                    }
                    128 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("aca")?;
                    }
                    129 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("jas")?;
                    }
                    130 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("tas")?;
                    }
                    131 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("gas")?;
                    }
                    132 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("nas")?;
                    }
                    133 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("kas")?;
                    }
                    134 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("vas")?;
                    }
                    135 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("bas")?;
                    }
                    136 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("as")?;
                    }
                    137 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("cin")?;
                    }
                    138 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("astaj")?;
                    }
                    139 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("istaj")?;
                    }
                    140 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ostaj")?;
                    }
                    141 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("asta")?;
                    }
                    142 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ista")?;
                    }
                    143 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("osta")?;
                    }
                    144 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ava")?;
                    }
                    145 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("eva")?;
                    }
                    146 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("iva")?;
                    }
                    147 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("uva")?;
                    }
                    148 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ova")?;
                    }
                    149 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("jeti")?;
                    }
                    150 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("inj")?;
                    }
                    151 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ist")?;
                    }
                    152 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("es")?;
                    }
                    153 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("et")?;
                    }
                    154 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("is")?;
                    }
                    155 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ir")?;
                    }
                    156 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ur")?;
                    }
                    157 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("uj")?;
                    }
                    158 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ni")?;
                    }
                    159 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("sn")?;
                    }
                    160 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("ta")?;
                    }
                    161 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("a")?;
                    }
                    162 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("i")?;
                    }
                    163 => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("e")?;
                    }
                    _ => {
                        if !B_no_diacritics {
                            break 'lab1_34;
                        }
                        m.slice_from("n")?;
                    }
                }
                break 'repeat33;
            }
            m.cursor = m.limit - v_18;
            m.ket = m.cursor;
            if m.find_among_b(A_3)? == 0 {
                break 'lab0_32;
            }
            m.bra = m.cursor;
            if I_p1 > m.cursor {
                break 'lab0_32;
            }
            m.slice_from("")?;
        }
    }
    m.cursor = m.limit - v_17;
    m.cursor = m.limit_backward;
    return Ok(true);
}
