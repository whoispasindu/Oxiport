//! Translated from `catalan_stemmer.py` by `generate/translate.py`. Do not edit.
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
    &['à', 'á', 'è', 'é', 'í', 'ï', 'ò', 'ó', 'ú', 'ü'],
);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 7),
    Among::new("·", 1, 0, 6),
    Among::new("à", 1, 0, 1),
    Among::new("á", 1, 0, 1),
    Among::new("è", 1, 0, 2),
    Among::new("é", 1, 0, 2),
    Among::new("ì", 1, 0, 3),
    Among::new("í", 1, 0, 3),
    Among::new("ï", 1, 0, 3),
    Among::new("ò", 1, 0, 4),
    Among::new("ó", 1, 0, 4),
    Among::new("ú", 1, 0, 5),
    Among::new("ü", 1, 0, 5),
];

const A_1: &[Among] = &[
    Among::new("la", 2, -1, 1),
    Among::new("-la", 3, 0, 1),
    Among::new("sela", 4, 0, 1),
    Among::new("le", 2, -1, 1),
    Among::new("me", 2, -1, 1),
    Among::new("-me", 3, 4, 1),
    Among::new("se", 2, -1, 1),
    Among::new("-te", 3, -1, 1),
    Among::new("hi", 2, -1, 1),
    Among::new("'hi", 3, 8, 1),
    Among::new("li", 2, -1, 1),
    Among::new("-li", 3, 10, 1),
    Among::new("'l", 2, -1, 1),
    Among::new("'m", 2, -1, 1),
    Among::new("-m", 2, -1, 1),
    Among::new("'n", 2, -1, 1),
    Among::new("-n", 2, -1, 1),
    Among::new("ho", 2, -1, 1),
    Among::new("'ho", 3, 17, 1),
    Among::new("lo", 2, -1, 1),
    Among::new("selo", 4, 19, 1),
    Among::new("'s", 2, -1, 1),
    Among::new("las", 3, -1, 1),
    Among::new("selas", 5, 22, 1),
    Among::new("les", 3, -1, 1),
    Among::new("-les", 4, 24, 1),
    Among::new("'ls", 3, -1, 1),
    Among::new("-ls", 3, -1, 1),
    Among::new("'ns", 3, -1, 1),
    Among::new("-ns", 3, -1, 1),
    Among::new("ens", 3, -1, 1),
    Among::new("los", 3, -1, 1),
    Among::new("selos", 5, 31, 1),
    Among::new("nos", 3, -1, 1),
    Among::new("-nos", 4, 33, 1),
    Among::new("vos", 3, -1, 1),
    Among::new("us", 2, -1, 1),
    Among::new("-us", 3, 36, 1),
    Among::new("'t", 2, -1, 1),
];

const A_2: &[Among] = &[
    Among::new("ica", 3, -1, 4),
    Among::new("lógica", 6, 0, 3),
    Among::new("enca", 4, -1, 1),
    Among::new("ada", 3, -1, 2),
    Among::new("ancia", 5, -1, 1),
    Among::new("encia", 5, -1, 1),
    Among::new("ència", 5, -1, 1),
    Among::new("ícia", 4, -1, 1),
    Among::new("logia", 5, -1, 3),
    Among::new("inia", 4, -1, 1),
    Among::new("íinia", 5, 9, 1),
    Among::new("eria", 4, -1, 1),
    Among::new("ària", 4, -1, 1),
    Among::new("atòria", 6, -1, 1),
    Among::new("alla", 4, -1, 1),
    Among::new("ella", 4, -1, 1),
    Among::new("ívola", 5, -1, 1),
    Among::new("ima", 3, -1, 1),
    Among::new("íssima", 6, 17, 1),
    Among::new("quíssima", 8, 18, 5),
    Among::new("ana", 3, -1, 1),
    Among::new("ina", 3, -1, 1),
    Among::new("era", 3, -1, 1),
    Among::new("sfera", 5, 22, 1),
    Among::new("ora", 3, -1, 1),
    Among::new("dora", 4, 24, 1),
    Among::new("adora", 5, 25, 1),
    Among::new("adura", 5, -1, 1),
    Among::new("esa", 3, -1, 1),
    Among::new("osa", 3, -1, 1),
    Among::new("assa", 4, -1, 1),
    Among::new("essa", 4, -1, 1),
    Among::new("issa", 4, -1, 1),
    Among::new("eta", 3, -1, 1),
    Among::new("ita", 3, -1, 1),
    Among::new("ota", 3, -1, 1),
    Among::new("ista", 4, -1, 1),
    Among::new("ialista", 7, 36, 1),
    Among::new("ionista", 7, 36, 1),
    Among::new("iva", 3, -1, 1),
    Among::new("ativa", 5, 39, 1),
    Among::new("nça", 3, -1, 1),
    Among::new("logía", 5, -1, 3),
    Among::new("ic", 2, -1, 4),
    Among::new("ístic", 5, 43, 1),
    Among::new("enc", 3, -1, 1),
    Among::new("esc", 3, -1, 1),
    Among::new("ud", 2, -1, 1),
    Among::new("atge", 4, -1, 1),
    Among::new("ble", 3, -1, 1),
    Among::new("able", 4, 49, 1),
    Among::new("ible", 4, 49, 1),
    Among::new("isme", 4, -1, 1),
    Among::new("ialisme", 7, 52, 1),
    Among::new("ionisme", 7, 52, 1),
    Among::new("ivisme", 6, 52, 1),
    Among::new("aire", 4, -1, 1),
    Among::new("icte", 4, -1, 1),
    Among::new("iste", 4, -1, 1),
    Among::new("ici", 3, -1, 1),
    Among::new("íci", 3, -1, 1),
    Among::new("logi", 4, -1, 3),
    Among::new("ari", 3, -1, 1),
    Among::new("tori", 4, -1, 1),
    Among::new("al", 2, -1, 1),
    Among::new("il", 2, -1, 1),
    Among::new("all", 3, -1, 1),
    Among::new("ell", 3, -1, 1),
    Among::new("ívol", 4, -1, 1),
    Among::new("isam", 4, -1, 1),
    Among::new("issem", 5, -1, 1),
    Among::new("ìssem", 5, -1, 1),
    Among::new("íssem", 5, -1, 1),
    Among::new("íssim", 5, -1, 1),
    Among::new("quíssim", 7, 73, 5),
    Among::new("amen", 4, -1, 1),
    Among::new("ìssin", 5, -1, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("ificar", 6, 77, 1),
    Among::new("egar", 4, 77, 1),
    Among::new("ejar", 4, 77, 1),
    Among::new("itar", 4, 77, 1),
    Among::new("itzar", 5, 77, 1),
    Among::new("fer", 3, -1, 1),
    Among::new("or", 2, -1, 1),
    Among::new("dor", 3, 84, 1),
    Among::new("dur", 3, -1, 1),
    Among::new("doras", 5, -1, 1),
    Among::new("ics", 3, -1, 4),
    Among::new("lógics", 6, 88, 3),
    Among::new("uds", 3, -1, 1),
    Among::new("nces", 4, -1, 1),
    Among::new("ades", 4, -1, 2),
    Among::new("ancies", 6, -1, 1),
    Among::new("encies", 6, -1, 1),
    Among::new("ències", 6, -1, 1),
    Among::new("ícies", 5, -1, 1),
    Among::new("logies", 6, -1, 3),
    Among::new("inies", 5, -1, 1),
    Among::new("ínies", 5, -1, 1),
    Among::new("eries", 5, -1, 1),
    Among::new("àries", 5, -1, 1),
    Among::new("atòries", 7, -1, 1),
    Among::new("bles", 4, -1, 1),
    Among::new("ables", 5, 103, 1),
    Among::new("ibles", 5, 103, 1),
    Among::new("imes", 4, -1, 1),
    Among::new("íssimes", 7, 106, 1),
    Among::new("quíssimes", 9, 107, 5),
    Among::new("formes", 6, -1, 1),
    Among::new("ismes", 5, -1, 1),
    Among::new("ialismes", 8, 110, 1),
    Among::new("ines", 4, -1, 1),
    Among::new("eres", 4, -1, 1),
    Among::new("ores", 4, -1, 1),
    Among::new("dores", 5, 114, 1),
    Among::new("idores", 6, 115, 1),
    Among::new("dures", 5, -1, 1),
    Among::new("eses", 4, -1, 1),
    Among::new("oses", 4, -1, 1),
    Among::new("asses", 5, -1, 1),
    Among::new("ictes", 5, -1, 1),
    Among::new("ites", 4, -1, 1),
    Among::new("otes", 4, -1, 1),
    Among::new("istes", 5, -1, 1),
    Among::new("ialistes", 8, 124, 1),
    Among::new("ionistes", 8, 124, 1),
    Among::new("iques", 5, -1, 4),
    Among::new("lógiques", 8, 127, 3),
    Among::new("ives", 4, -1, 1),
    Among::new("atives", 6, 129, 1),
    Among::new("logíes", 6, -1, 3),
    Among::new("allengües", 9, -1, 1),
    Among::new("icis", 4, -1, 1),
    Among::new("ícis", 4, -1, 1),
    Among::new("logis", 5, -1, 3),
    Among::new("aris", 4, -1, 1),
    Among::new("toris", 5, -1, 1),
    Among::new("ls", 2, -1, 1),
    Among::new("als", 3, 138, 1),
    Among::new("ells", 4, 138, 1),
    Among::new("ims", 3, -1, 1),
    Among::new("íssims", 6, 141, 1),
    Among::new("quíssims", 8, 142, 5),
    Among::new("ions", 4, -1, 1),
    Among::new("cions", 5, 144, 1),
    Among::new("acions", 6, 145, 2),
    Among::new("esos", 4, -1, 1),
    Among::new("osos", 4, -1, 1),
    Among::new("assos", 5, -1, 1),
    Among::new("issos", 5, -1, 1),
    Among::new("ers", 3, -1, 1),
    Among::new("ors", 3, -1, 1),
    Among::new("dors", 4, 152, 1),
    Among::new("adors", 5, 153, 1),
    Among::new("idors", 5, 153, 1),
    Among::new("ats", 3, -1, 1),
    Among::new("itats", 5, 156, 1),
    Among::new("bilitats", 8, 157, 1),
    Among::new("ivitats", 7, 157, 1),
    Among::new("ativitats", 9, 159, 1),
    Among::new("ïtats", 5, 156, 1),
    Among::new("ets", 3, -1, 1),
    Among::new("ants", 4, -1, 1),
    Among::new("ents", 4, -1, 1),
    Among::new("ments", 5, 164, 1),
    Among::new("aments", 6, 165, 1),
    Among::new("ots", 3, -1, 1),
    Among::new("uts", 3, -1, 1),
    Among::new("ius", 3, -1, 1),
    Among::new("trius", 5, 169, 1),
    Among::new("atius", 5, 169, 1),
    Among::new("ès", 2, -1, 1),
    Among::new("és", 2, -1, 1),
    Among::new("ís", 2, -1, 1),
    Among::new("dís", 3, 174, 1),
    Among::new("ós", 2, -1, 1),
    Among::new("itat", 4, -1, 1),
    Among::new("bilitat", 7, 177, 1),
    Among::new("ivitat", 6, 177, 1),
    Among::new("ativitat", 8, 179, 1),
    Among::new("ïtat", 4, -1, 1),
    Among::new("et", 2, -1, 1),
    Among::new("ant", 3, -1, 1),
    Among::new("ent", 3, -1, 1),
    Among::new("ient", 4, 184, 1),
    Among::new("ment", 4, 184, 1),
    Among::new("ament", 5, 186, 1),
    Among::new("isament", 7, 187, 1),
    Among::new("ot", 2, -1, 1),
    Among::new("isseu", 5, -1, 1),
    Among::new("ìsseu", 5, -1, 1),
    Among::new("ísseu", 5, -1, 1),
    Among::new("triu", 4, -1, 1),
    Among::new("íssiu", 5, -1, 1),
    Among::new("atiu", 4, -1, 1),
    Among::new("ó", 1, -1, 1),
    Among::new("ió", 2, 196, 1),
    Among::new("ció", 3, 197, 1),
    Among::new("ació", 4, 198, 1),
];

const A_3: &[Among] = &[
    Among::new("aba", 3, -1, 1),
    Among::new("esca", 4, -1, 1),
    Among::new("isca", 4, -1, 1),
    Among::new("ïsca", 4, -1, 1),
    Among::new("ada", 3, -1, 1),
    Among::new("ida", 3, -1, 1),
    Among::new("uda", 3, -1, 1),
    Among::new("ïda", 3, -1, 1),
    Among::new("ia", 2, -1, 1),
    Among::new("aria", 4, 8, 1),
    Among::new("iria", 4, 8, 1),
    Among::new("ara", 3, -1, 1),
    Among::new("iera", 4, -1, 1),
    Among::new("ira", 3, -1, 1),
    Among::new("adora", 5, -1, 1),
    Among::new("ïra", 3, -1, 1),
    Among::new("ava", 3, -1, 1),
    Among::new("ixa", 3, -1, 1),
    Among::new("itza", 4, -1, 1),
    Among::new("ía", 2, -1, 1),
    Among::new("aría", 4, 19, 1),
    Among::new("ería", 4, 19, 1),
    Among::new("iría", 4, 19, 1),
    Among::new("ïa", 2, -1, 1),
    Among::new("isc", 3, -1, 1),
    Among::new("ïsc", 3, -1, 1),
    Among::new("ad", 2, -1, 1),
    Among::new("ed", 2, -1, 1),
    Among::new("id", 2, -1, 1),
    Among::new("ie", 2, -1, 1),
    Among::new("re", 2, -1, 1),
    Among::new("dre", 3, 30, 1),
    Among::new("ase", 3, -1, 1),
    Among::new("iese", 4, -1, 1),
    Among::new("aste", 4, -1, 1),
    Among::new("iste", 4, -1, 1),
    Among::new("ii", 2, -1, 1),
    Among::new("ini", 3, -1, 1),
    Among::new("esqui", 5, -1, 1),
    Among::new("eixi", 4, -1, 1),
    Among::new("itzi", 4, -1, 1),
    Among::new("am", 2, -1, 1),
    Among::new("em", 2, -1, 1),
    Among::new("arem", 4, 42, 1),
    Among::new("irem", 4, 42, 1),
    Among::new("àrem", 4, 42, 1),
    Among::new("írem", 4, 42, 1),
    Among::new("àssem", 5, 42, 1),
    Among::new("éssem", 5, 42, 1),
    Among::new("iguem", 5, 42, 1),
    Among::new("ïguem", 5, 42, 1),
    Among::new("avem", 4, 42, 1),
    Among::new("àvem", 4, 42, 1),
    Among::new("ávem", 4, 42, 1),
    Among::new("irìem", 5, 42, 1),
    Among::new("íem", 3, 42, 1),
    Among::new("aríem", 5, 55, 1),
    Among::new("iríem", 5, 55, 1),
    Among::new("assim", 5, -1, 1),
    Among::new("essim", 5, -1, 1),
    Among::new("issim", 5, -1, 1),
    Among::new("àssim", 5, -1, 1),
    Among::new("èssim", 5, -1, 1),
    Among::new("éssim", 5, -1, 1),
    Among::new("íssim", 5, -1, 1),
    Among::new("ïm", 2, -1, 1),
    Among::new("an", 2, -1, 1),
    Among::new("aban", 4, 66, 1),
    Among::new("arian", 5, 66, 1),
    Among::new("aran", 4, 66, 1),
    Among::new("ieran", 5, 66, 1),
    Among::new("iran", 4, 66, 1),
    Among::new("ían", 3, 66, 1),
    Among::new("arían", 5, 72, 1),
    Among::new("erían", 5, 72, 1),
    Among::new("irían", 5, 72, 1),
    Among::new("en", 2, -1, 1),
    Among::new("ien", 3, 76, 1),
    Among::new("arien", 5, 77, 1),
    Among::new("irien", 5, 77, 1),
    Among::new("aren", 4, 76, 1),
    Among::new("eren", 4, 76, 1),
    Among::new("iren", 4, 76, 1),
    Among::new("àren", 4, 76, 1),
    Among::new("ïren", 4, 76, 1),
    Among::new("asen", 4, 76, 1),
    Among::new("iesen", 5, 76, 1),
    Among::new("assen", 5, 76, 1),
    Among::new("essen", 5, 76, 1),
    Among::new("issen", 5, 76, 1),
    Among::new("éssen", 5, 76, 1),
    Among::new("ïssen", 5, 76, 1),
    Among::new("esquen", 6, 76, 1),
    Among::new("isquen", 6, 76, 1),
    Among::new("ïsquen", 6, 76, 1),
    Among::new("aven", 4, 76, 1),
    Among::new("ixen", 4, 76, 1),
    Among::new("eixen", 5, 96, 1),
    Among::new("ïxen", 4, 76, 1),
    Among::new("ïen", 3, 76, 1),
    Among::new("in", 2, -1, 1),
    Among::new("inin", 4, 100, 1),
    Among::new("sin", 3, 100, 1),
    Among::new("isin", 4, 102, 1),
    Among::new("assin", 5, 102, 1),
    Among::new("essin", 5, 102, 1),
    Among::new("issin", 5, 102, 1),
    Among::new("ïssin", 5, 102, 1),
    Among::new("esquin", 6, 100, 1),
    Among::new("eixin", 5, 100, 1),
    Among::new("aron", 4, -1, 1),
    Among::new("ieron", 5, -1, 1),
    Among::new("arán", 4, -1, 1),
    Among::new("erán", 4, -1, 1),
    Among::new("irán", 4, -1, 1),
    Among::new("iïn", 3, -1, 1),
    Among::new("ado", 3, -1, 1),
    Among::new("ido", 3, -1, 1),
    Among::new("ando", 4, -1, 2),
    Among::new("iendo", 5, -1, 1),
    Among::new("io", 2, -1, 1),
    Among::new("ixo", 3, -1, 1),
    Among::new("eixo", 4, 121, 1),
    Among::new("ïxo", 3, -1, 1),
    Among::new("itzo", 4, -1, 1),
    Among::new("ar", 2, -1, 1),
    Among::new("tzar", 4, 125, 1),
    Among::new("er", 2, -1, 1),
    Among::new("eixer", 5, 127, 1),
    Among::new("ir", 2, -1, 1),
    Among::new("ador", 4, -1, 1),
    Among::new("as", 2, -1, 1),
    Among::new("abas", 4, 131, 1),
    Among::new("adas", 4, 131, 1),
    Among::new("idas", 4, 131, 1),
    Among::new("aras", 4, 131, 1),
    Among::new("ieras", 5, 131, 1),
    Among::new("ías", 3, 131, 1),
    Among::new("arías", 5, 137, 1),
    Among::new("erías", 5, 137, 1),
    Among::new("irías", 5, 137, 1),
    Among::new("ids", 3, -1, 1),
    Among::new("es", 2, -1, 1),
    Among::new("ades", 4, 142, 1),
    Among::new("ides", 4, 142, 1),
    Among::new("udes", 4, 142, 1),
    Among::new("ïdes", 4, 142, 1),
    Among::new("atges", 5, 142, 1),
    Among::new("ies", 3, 142, 1),
    Among::new("aries", 5, 148, 1),
    Among::new("iries", 5, 148, 1),
    Among::new("ares", 4, 142, 1),
    Among::new("ires", 4, 142, 1),
    Among::new("adores", 6, 142, 1),
    Among::new("ïres", 4, 142, 1),
    Among::new("ases", 4, 142, 1),
    Among::new("ieses", 5, 142, 1),
    Among::new("asses", 5, 142, 1),
    Among::new("esses", 5, 142, 1),
    Among::new("isses", 5, 142, 1),
    Among::new("ïsses", 5, 142, 1),
    Among::new("ques", 4, 142, 1),
    Among::new("esques", 6, 161, 1),
    Among::new("ïsques", 6, 161, 1),
    Among::new("aves", 4, 142, 1),
    Among::new("ixes", 4, 142, 1),
    Among::new("eixes", 5, 165, 1),
    Among::new("ïxes", 4, 142, 1),
    Among::new("ïes", 3, 142, 1),
    Among::new("abais", 5, -1, 1),
    Among::new("arais", 5, -1, 1),
    Among::new("ierais", 6, -1, 1),
    Among::new("íais", 4, -1, 1),
    Among::new("aríais", 6, 172, 1),
    Among::new("eríais", 6, 172, 1),
    Among::new("iríais", 6, 172, 1),
    Among::new("aseis", 5, -1, 1),
    Among::new("ieseis", 6, -1, 1),
    Among::new("asteis", 6, -1, 1),
    Among::new("isteis", 6, -1, 1),
    Among::new("inis", 4, -1, 1),
    Among::new("sis", 3, -1, 1),
    Among::new("isis", 4, 181, 1),
    Among::new("assis", 5, 181, 1),
    Among::new("essis", 5, 181, 1),
    Among::new("issis", 5, 181, 1),
    Among::new("ïssis", 5, 181, 1),
    Among::new("esquis", 6, -1, 1),
    Among::new("eixis", 5, -1, 1),
    Among::new("itzis", 5, -1, 1),
    Among::new("áis", 3, -1, 1),
    Among::new("aréis", 5, -1, 1),
    Among::new("eréis", 5, -1, 1),
    Among::new("iréis", 5, -1, 1),
    Among::new("ams", 3, -1, 1),
    Among::new("ados", 4, -1, 1),
    Among::new("idos", 4, -1, 1),
    Among::new("amos", 4, -1, 1),
    Among::new("ábamos", 6, 197, 1),
    Among::new("áramos", 6, 197, 1),
    Among::new("iéramos", 7, 197, 1),
    Among::new("íamos", 5, 197, 1),
    Among::new("aríamos", 7, 201, 1),
    Among::new("eríamos", 7, 201, 1),
    Among::new("iríamos", 7, 201, 1),
    Among::new("aremos", 6, -1, 1),
    Among::new("eremos", 6, -1, 1),
    Among::new("iremos", 6, -1, 1),
    Among::new("ásemos", 6, -1, 1),
    Among::new("iésemos", 7, -1, 1),
    Among::new("imos", 4, -1, 1),
    Among::new("adors", 5, -1, 1),
    Among::new("ass", 3, -1, 1),
    Among::new("erass", 5, 212, 1),
    Among::new("ess", 3, -1, 1),
    Among::new("ats", 3, -1, 1),
    Among::new("its", 3, -1, 1),
    Among::new("ents", 4, -1, 1),
    Among::new("às", 2, -1, 1),
    Among::new("aràs", 4, 218, 1),
    Among::new("iràs", 4, 218, 1),
    Among::new("arás", 4, -1, 1),
    Among::new("erás", 4, -1, 1),
    Among::new("irás", 4, -1, 1),
    Among::new("és", 2, -1, 1),
    Among::new("arés", 4, 224, 1),
    Among::new("ís", 2, -1, 1),
    Among::new("iïs", 3, -1, 1),
    Among::new("at", 2, -1, 1),
    Among::new("it", 2, -1, 1),
    Among::new("ant", 3, -1, 1),
    Among::new("ent", 3, -1, 1),
    Among::new("int", 3, -1, 1),
    Among::new("ut", 2, -1, 1),
    Among::new("ït", 2, -1, 1),
    Among::new("au", 2, -1, 1),
    Among::new("erau", 4, 235, 1),
    Among::new("ieu", 3, -1, 1),
    Among::new("ineu", 4, -1, 1),
    Among::new("areu", 4, -1, 1),
    Among::new("ireu", 4, -1, 1),
    Among::new("àreu", 4, -1, 1),
    Among::new("íreu", 4, -1, 1),
    Among::new("asseu", 5, -1, 1),
    Among::new("esseu", 5, -1, 1),
    Among::new("eresseu", 7, 244, 1),
    Among::new("àsseu", 5, -1, 1),
    Among::new("ésseu", 5, -1, 1),
    Among::new("igueu", 5, -1, 1),
    Among::new("ïgueu", 5, -1, 1),
    Among::new("àveu", 4, -1, 1),
    Among::new("áveu", 4, -1, 1),
    Among::new("itzeu", 5, -1, 1),
    Among::new("ìeu", 3, -1, 1),
    Among::new("irìeu", 5, 253, 1),
    Among::new("íeu", 3, -1, 1),
    Among::new("aríeu", 5, 255, 1),
    Among::new("iríeu", 5, 255, 1),
    Among::new("assiu", 5, -1, 1),
    Among::new("issiu", 5, -1, 1),
    Among::new("àssiu", 5, -1, 1),
    Among::new("èssiu", 5, -1, 1),
    Among::new("éssiu", 5, -1, 1),
    Among::new("íssiu", 5, -1, 1),
    Among::new("ïu", 2, -1, 1),
    Among::new("ix", 2, -1, 1),
    Among::new("eix", 3, 265, 1),
    Among::new("ïx", 2, -1, 1),
    Among::new("itz", 3, -1, 1),
    Among::new("ià", 2, -1, 1),
    Among::new("arà", 3, -1, 1),
    Among::new("irà", 3, -1, 1),
    Among::new("itzà", 4, -1, 1),
    Among::new("ará", 3, -1, 1),
    Among::new("erá", 3, -1, 1),
    Among::new("irá", 3, -1, 1),
    Among::new("irè", 3, -1, 1),
    Among::new("aré", 3, -1, 1),
    Among::new("eré", 3, -1, 1),
    Among::new("iré", 3, -1, 1),
    Among::new("í", 1, -1, 1),
    Among::new("iï", 2, -1, 1),
    Among::new("ió", 2, -1, 1),
];

const A_4: &[Among] = &[
    Among::new("a", 1, -1, 1),
    Among::new("e", 1, -1, 1),
    Among::new("i", 1, -1, 1),
    Among::new("ïn", 2, -1, 1),
    Among::new("o", 1, -1, 1),
    Among::new("ir", 2, -1, 1),
    Among::new("s", 1, -1, 1),
    Among::new("is", 2, 6, 1),
    Among::new("os", 2, 6, 1),
    Among::new("ïs", 2, 6, 1),
    Among::new("it", 2, -1, 1),
    Among::new("eu", 2, -1, 1),
    Among::new("iu", 2, -1, 1),
    Among::new("iqu", 3, -1, 2),
    Among::new("itz", 3, -1, 1),
    Among::new("à", 1, -1, 1),
    Among::new("á", 1, -1, 1),
    Among::new("é", 1, -1, 1),
    Among::new("ì", 1, -1, 1),
    Among::new("í", 1, -1, 1),
    Among::new("ï", 1, -1, 1),
    Among::new("ó", 1, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut I_p1: isize;
    let mut I_p2: isize;
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut among_var: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    'lab0_1: {
        I_p1 = m.limit;
        I_p2 = m.limit;
        v_1 = m.cursor;
        'lab1_2: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab1_2;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab1_2;
            }
            m.cursor += 1;
            I_p1 = m.cursor;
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
    v_2 = m.limit - m.cursor;
    'lab0_3: {
        m.ket = m.cursor;
        if m.find_among_b(A_1)? == 0 {
            break 'lab0_3;
        }
        m.bra = m.cursor;
        if I_p1 > m.cursor {
            break 'lab0_3;
        }
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_2;
    v_3 = m.limit - m.cursor;
    'lab0_4: {
        'repeat5: {
            v_4 = m.limit - m.cursor;
            'lab1_6: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_2)?;
                if among_var == 0 {
                    break 'lab1_6;
                }
                m.bra = m.cursor;
                if among_var == 1 {
                    if I_p1 > m.cursor {
                        break 'lab1_6;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 2 {
                        if I_p2 > m.cursor {
                            break 'lab1_6;
                        }
                        m.slice_from("")?;
                    } else {
                        if among_var == 3 {
                            if I_p2 > m.cursor {
                                break 'lab1_6;
                            }
                            m.slice_from("log")?;
                        } else {
                            if among_var == 4 {
                                if I_p2 > m.cursor {
                                    break 'lab1_6;
                                }
                                m.slice_from("ic")?;
                            } else {
                                if I_p1 > m.cursor {
                                    break 'lab1_6;
                                }
                                m.slice_from("c")?;
                            }
                        }
                    }
                }
                break 'repeat5;
            }
            m.cursor = m.limit - v_4;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_3)?;
            if among_var == 0 {
                break 'lab0_4;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if I_p1 > m.cursor {
                    break 'lab0_4;
                }
                m.slice_from("")?;
            } else {
                if I_p2 > m.cursor {
                    break 'lab0_4;
                }
                m.slice_from("")?;
            }
        }
    }
    m.cursor = m.limit - v_3;
    v_5 = m.limit - m.cursor;
    'lab0_7: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_4)?;
        if among_var == 0 {
            break 'lab0_7;
        }
        m.bra = m.cursor;
        if among_var == 1 {
            if I_p1 > m.cursor {
                break 'lab0_7;
            }
            m.slice_from("")?;
        } else {
            if I_p1 > m.cursor {
                break 'lab0_7;
            }
            m.slice_from("ic")?;
        }
    }
    m.cursor = m.limit - v_5;
    m.cursor = m.limit_backward;
    v_6 = m.cursor;
    'lab0_8: {
        'repeat9: loop {
            v_7 = m.cursor;
            'lab1_10: {
                m.bra = m.cursor;
                among_var = m.find_among(A_0)?;
                m.ket = m.cursor;
                if among_var == 1 {
                    m.slice_from("a")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("e")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("i")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("o")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("u")?;
                                } else {
                                    if among_var == 6 {
                                        m.slice_from(".")?;
                                    } else {
                                        if m.cursor >= m.limit {
                                            break 'lab1_10;
                                        }
                                        m.cursor += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'repeat9;
            }
            m.cursor = v_7;
            break 'repeat9;
        }
    }
    m.cursor = v_6;
    return Ok(true);
}
