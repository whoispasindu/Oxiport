//! Inflection tables generated from `original.py` by `scripts/inflect_tables.py`.

use crate::table::{Map, Table};

#[rustfmt::skip]
pub static PLVERB_AMBIGUOUS_PRES: Map = Map(&[
    ("act", "act"),
    ("acts", "act"),
    ("blame", "blame"),
    ("blames", "blame"),
    ("can", "can"),
    ("copies", "copy"),
    ("copy", "copy"),
    ("drink", "drink"),
    ("drinks", "drink"),
    ("fight", "fight"),
    ("fights", "fight"),
    ("fire", "fire"),
    ("fires", "fire"),
    ("flies", "fly"),
    ("fly", "fly"),
    ("like", "like"),
    ("likes", "like"),
    ("look", "look"),
    ("looks", "look"),
    ("make", "make"),
    ("makes", "make"),
    ("must", "must"),
    ("reach", "reach"),
    ("reaches", "reach"),
    ("run", "run"),
    ("runs", "run"),
    ("sink", "sink"),
    ("sinks", "sink"),
    ("sleep", "sleep"),
    ("sleeps", "sleep"),
    ("view", "view"),
    ("views", "view"),
]);

#[rustfmt::skip]
pub static PLVERB_IRREGULAR_NON_PRES: Table = Table(&[
    (3, &["ate", "did", "had", "put"]),
    (4, &["gave", "made", "sank"]),
    (5, &["could", "ought", "shall", "spent"]),
    (6, &["fought", "should", "sought"]),
]);

#[rustfmt::skip]
pub static PLVERB_IRREGULAR_PRES: Map = Map(&[
    ("am", "are"),
    ("are", "are"),
    ("do", "do"),
    ("does", "do"),
    ("has", "have"),
    ("have", "have"),
    ("is", "are"),
    ("was", "were"),
    ("were", "were"),
]);

#[rustfmt::skip]
pub static PL_ADJ_POSS: Map = Map(&[
    ("her", "their"),
    ("his", "their"),
    ("its", "their"),
    ("my", "our"),
    ("their", "their"),
    ("your", "your"),
]);

#[rustfmt::skip]
pub static PL_ADJ_SPECIAL: Map = Map(&[
    ("a", "some"),
    ("an", "some"),
    ("that", "those"),
    ("this", "these"),
]);

#[rustfmt::skip]
pub static PL_PREP_BYSIZE: Table = Table(&[
    (2, &["at", "by", "da", "de", "du", "in", "of", "on", "to"]),
    (3, &["but", "for", "off", "out"]),
    (4, &["from", "into", "near", "onto", "over", "till", "unto", "upon", "with"]),
    (5, &["about", "above", "after", "among", "below", "since", "under", "until"]),
    (6, &["across", "around", "before", "behind", "beside", "beyond", "during", "except"]),
    (7, &["athwart", "beneath", "besides", "between", "betwixt"]),
]);

#[rustfmt::skip]
pub static PL_PRON_ACC: Map = Map(&[
    ("her", "them"),
    ("herself", "themselves"),
    ("him", "them"),
    ("himself", "themselves"),
    ("it", "them"),
    ("itself", "themselves"),
    ("me", "us"),
    ("myself", "ourselves"),
    ("them", "them"),
    ("themself", "themselves"),
    ("you", "you"),
    ("yourself", "yourselves"),
]);

#[rustfmt::skip]
pub static PL_PRON_NOM: Map = Map(&[
    ("he", "they"),
    ("hers", "theirs"),
    ("herself", "themselves"),
    ("himself", "themselves"),
    ("his", "theirs"),
    ("i", "we"),
    ("it", "they"),
    ("its", "theirs"),
    ("itself", "themselves"),
    ("mine", "ours"),
    ("myself", "ourselves"),
    ("she", "they"),
    ("theirs", "theirs"),
    ("themself", "themselves"),
    ("they", "they"),
    ("you", "you"),
    ("yours", "yours"),
    ("yourself", "yourselves"),
]);

#[rustfmt::skip]
pub static PL_SB_C_A_AE_BYSIZE: Table = Table(&[
    (4, &["nova"]),
    (5, &["fauna", "flora", "hydra", "umbra"]),
    (6, &["amoeba", "aurora", "lacuna", "medusa", "nebula"]),
    (7, &["antenna", "formula"]),
    (8, &["abscissa", "parabola"]),
    (9, &["hyperbola"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_A_ATA_BYSIZE: Table = Table(&[
    (4, &["bema", "soma"]),
    (5, &["dogma", "drama", "edema", "enema", "gumma", "lemma", "magma", "stoma"]),
    (6, &["enigma", "miasma", "oedema", "pragma", "schema", "stigma", "trauma"]),
    (7, &["diploma", "melisma", "sarcoma"]),
    (8, &["anathema", "charisma", "lymphoma"]),
    (9, &["carcinoma"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_EN_INA_BYSIZE: Table = Table(&[
    (5, &["lumen"]),
    (6, &["stamen"]),
    (7, &["foramen"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_EX_ICES_BYSIZE: Table = Table(&[
    (4, &["apex"]),
    (5, &["index", "latex"]),
    (6, &["cortex", "vertex", "vortex"]),
    (7, &["simplex"]),
    (8, &["pontifex"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_IM_BYSIZE: Table = Table(&[
    (3, &["goy"]),
    (6, &["cherub", "seraph"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_IS_IDES_BYSIZE: Table = Table(&[
    (4, &["iris", "itis"]),
    (8, &["clitoris"]),
    (9, &["chrysalis", "ephemeris"]),
    (10, &["epididymis"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_IS_IDES_COMPLETE: Table = Table(&[
    (4, &["iris"]),
    (8, &["clitoris"]),
    (9, &["chrysalis", "ephemeris"]),
    (10, &["epididymis"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_IS_IDES_ENDINGS: Table = Table(&[
    (4, &["itis"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_IX_ICES_BYSIZE: Table = Table(&[
    (8, &["appendix"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_I_BYSIZE: Table = Table(&[
    (5, &["afrit"]),
    (6, &["afreet", "efreet"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_ON_A_BYSIZE: Table = Table(&[
    (8, &["oxymoron"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_O_I_BYSIZE: Table = Table(&[
    (4, &["alto", "solo"]),
    (5, &["basso", "piano", "tempo"]),
    (7, &["soprano"]),
    (8, &["virtuoso"]),
    (9, &["contralto"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_UM_A_BYSIZE: Table = Table(&[
    (5, &["velum"]),
    (6, &["dictum", "medium", "phylum", "vacuum"]),
    (7, &["cranium", "lustrum", "maximum", "minimum", "optimum", "quantum", "rostrum", "stadium"]),
    (8, &["aquarium", "emporium", "encomium", "momentum", "spectrum", "speculum"]),
    (9, &["arboretum", "gymnasium", "trapezium", "ultimatum"]),
    (10, &["compendium", "consortium", "curriculum", "honorarium", "memorandum", "millennium"]),
    (11, &["interregnum"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_US_I_BYSIZE: Table = Table(&[
    (5, &["focus", "torus"]),
    (6, &["cactus", "fungus", "genius", "nimbus", "radius", "stylus", "uterus"]),
    (7, &["incubus"]),
    (8, &["succubus"]),
    (9, &["nucleolus", "umbilicus"]),
    (12, &["hippopotamus"]),
]);

#[rustfmt::skip]
pub static PL_SB_C_US_US_BYSIZE: Table = Table(&[
    (5, &["sinus"]),
    (6, &["hiatus", "plexus", "status"]),
    (7, &["impetus"]),
    (9, &["apparatus"]),
    (10, &["prospectus"]),
]);

#[rustfmt::skip]
pub static PL_SB_IRREGULAR: Map = Map(&[
    ("atlas", "atlases|atlantes"),
    ("atman", "atmas"),
    ("beef", "beefs|beeves"),
    ("brother", "brothers|brethren"),
    ("carmen", "carmina"),
    ("child", "children"),
    ("chili", "chilis|chilies"),
    ("corpus", "corpuses|corpora"),
    ("cow", "cows|kine"),
    ("flatfoot", "flatfoots"),
    ("ganglion", "ganglions|ganglia"),
    ("genie", "genies|genii"),
    ("genus", "genera"),
    ("graffito", "graffiti"),
    ("hoof", "hoofs|hooves"),
    ("infinity", "infinities|infinity"),
    ("jerry", "jerries"),
    ("loaf", "loaves"),
    ("lore", "lores|lore"),
    ("lowlife", "lowlifes"),
    ("mary", "maries"),
    ("money", "monies"),
    ("mongoose", "mongooses"),
    ("mythos", "mythoi"),
    ("numen", "numina"),
    ("occiput", "occiputs|occipita"),
    ("octopus", "octopuses|octopodes"),
    ("opus", "opuses|opera"),
    ("ox", "oxen"),
    ("penis", "penises|penes"),
    ("rom", "roma"),
    ("romany", "romanies"),
    ("sabertooth", "sabertooths"),
    ("sabretooth", "sabretooths"),
    ("talouse", "talouses"),
    ("tenderfoot", "tenderfoots"),
    ("testis", "testes"),
    ("thief", "thiefs|thieves"),
    ("trilby", "trilbys"),
    ("turf", "turfs|turves"),
    ("yes", "yeses"),
]);

#[rustfmt::skip]
pub static PL_SB_IRREGULAR_CAPS: Map = Map(&[
    ("Jerry", "Jerrys"),
    ("Mary", "Marys"),
    ("Rom", "Roma"),
    ("Romany", "Romanies"),
]);

#[rustfmt::skip]
pub static PL_SB_IRREGULAR_COMPOUND: Map = Map(&[
    ("prima donna", "prima donnas|prime donne"),
]);

#[rustfmt::skip]
pub static PL_SB_IRREGULAR_S: Map = Map(&[
    ("atlas", "atlases|atlantes"),
    ("corpus", "corpuses|corpora"),
    ("genus", "genera"),
    ("mythos", "mythoi"),
    ("opus", "opuses|opera"),
    ("penis", "penises|penes"),
    ("testis", "testes"),
    ("yes", "yeses"),
]);

#[rustfmt::skip]
pub static PL_SB_SINGULAR_S_BYSIZE: Table = Table(&[
    (2, &["ss", "us"]),
    (4, &["itis"]),
]);

#[rustfmt::skip]
pub static PL_SB_SINGULAR_S_COMPLETE: Table = Table(&[
    (3, &["gas"]),
    (4, &["bias", "dais", "eyas", "ibis", "iris", "lens"]),
    (5, &["aegis", "alias", "chaos", "ethos", "polis"]),
    (6, &["bathos", "caddis", "canvas", "cosmos", "hubris", "mantis", "pathos", "pelvis"]),
    (7, &["glottis", "marquis", "trellis"]),
    (8, &["asbestos", "bursitis", "cannabis", "clitoris"]),
    (9, &["acropolis", "chrysalis", "digitalis", "ephemeris", "epidermis", "sassafras"]),
    (10, &["bronchitis", "epididymis", "metropolis", "rhinoceros"]),
]);

#[rustfmt::skip]
pub static PL_SB_UNINFLECTED_BYSIZE: Table = Table(&[
    (3, &["ois", "pox"]),
    (4, &["cash", "deer", "fish", "lese", "mese", "nese", "rese"]),
    (5, &["craft", "sheep"]),
    (6, &["butter"]),
    (7, &["baggage", "cutlery", "jewelry", "luggage", "measles"]),
    (9, &["equipment", "furniture", "livestock", "machinery"]),
    (11, &["information"]),
]);

#[rustfmt::skip]
pub static PL_SB_UNINFLECTED_CAPS: Table = Table(&[
    (7, &["Amoyese", "Faroese", "Genoese", "Maltese", "Niasese", "Shavese"]),
    (8, &["Borghese", "Congoese", "Genevese", "Kongoese", "Lucchese", "Yengeese"]),
    (9, &["Pekingese", "Pistoiese"]),
    (10, &["Foochowese", "Gilbertese", "Kiplingese", "Nankingese", "Portuguese", "Sarawakese", "Vermontese", "Wenchowese"]),
    (11, &["Piedmontese"]),
    (12, &["Hottentotese"]),
]);

#[rustfmt::skip]
pub static PL_SB_UNINFLECTED_COMPLETE: Table = Table(&[
    (3, &["cod"]),
    (4, &["carp", "mews", "news", "quid", "tuna"]),
    (5, &["bream", "corps", "djinn", "hertz", "moose", "mumps", "nexus", "pence", "trout"]),
    (6, &["cantus", "coitus", "debris", "haggis", "herpes", "pliers", "rabies", "salmon", "samuri", "series", "shears", "testes"]),
    (7, &["chassis", "gallows", "hijinks", "innings", "pajamas", "pincers", "pyjamas", "siemens", "species", "whiting"]),
    (8, &["breeches", "britches", "clippers", "diabetes", "flounder", "graffiti", "mackerel", "scissors", "sea bass", "sea-bass", "trousers"]),
    (9, &["offspring"]),
    (10, &["jackanapes", "subspecies"]),
    (11, &["contretemps", "proceedings"]),
    (12, &["headquarters"]),
]);

#[rustfmt::skip]
pub static PL_SB_UNINFLECTED_HERD: Table = Table(&[
    (3, &["elk", "roe"]),
    (4, &["dace", "hake", "pike", "seed", "shad", "teal"]),
    (5, &["bison", "eland", "snipe", "swine"]),
    (6, &["cattle", "grouse", "turbot"]),
    (7, &["buffalo", "caribou", "haddock", "halibut", "herring"]),
    (8, &["mackerel", "pickerel", "zucchini"]),
    (10, &["rhinoceros", "water fowl", "water-fowl", "wildebeest"]),
    (11, &["guinea fowl", "guinea-fowl"]),
]);

#[rustfmt::skip]
pub static PL_SB_UNINFLECTED_S_COMPLETE: Table = Table(&[
    (4, &["mews", "news"]),
    (5, &["corps", "mumps", "nexus"]),
    (6, &["cantus", "coitus", "debris", "haggis", "herpes", "pliers", "rabies", "series", "shears", "testes"]),
    (7, &["chassis", "gallows", "hijinks", "innings", "pajamas", "pincers", "pyjamas", "siemens", "species"]),
    (8, &["breeches", "britches", "clippers", "diabetes", "scissors", "trousers"]),
    (10, &["jackanapes", "subspecies"]),
    (11, &["contretemps", "proceedings"]),
    (12, &["headquarters"]),
]);

#[rustfmt::skip]
pub static PL_SB_UNINFLECTED_S_ENDINGS: Table = Table(&[
    (3, &["ois"]),
    (7, &["measles"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_A_AE_BYSIZE: Table = Table(&[
    (4, &["alga", "vita"]),
    (6, &["alumna"]),
    (7, &["persona"]),
    (8, &["vertebra"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_CH_CHS_BYSIZE: Table = Table(&[
    (5, &["czech"]),
    (6, &["eunuch"]),
    (7, &["stomach"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_EX_ICES_BYSIZE: Table = Table(&[
    (5, &["codex", "murex", "silex"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_IX_ICES_BYSIZE: Table = Table(&[
    (5, &["helix", "radix"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_LOUSE_LICE_BYSIZE: Table = Table(&[
    (5, &["louse"]),
    (9, &["booklouse", "woodlouse"]),
    (10, &["grapelouse"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_MAN_MANS_BYSIZE: Table = Table(&[
    (5, &["human", "leman"]),
    (6, &["ataman", "caiman", "cayman", "desman", "dolman", "farman", "harman", "hetman", "shaman"]),
    (7, &["ceriman", "ottoman"]),
    (8, &["talisman"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_MAN_MANS_CAPS_BYSIZE: Table = Table(&[
    (5, &["Liman", "Roman", "Yuman"]),
    (6, &["Burman", "German", "Norman", "Selman"]),
    (7, &["Bahaman", "Panaman", "Sonaman", "Tacoman", "Yakiman"]),
    (8, &["Alabaman"]),
    (9, &["Nakayaman", "Oklahoman", "Yokohaman"]),
    (10, &["Hiroshiman"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_ON_A_BYSIZE: Table = Table(&[
    (7, &["organon"]),
    (8, &["aphelion", "noumenon"]),
    (9, &["asyndeton", "criterion"]),
    (10, &["hyperbaton", "perihelion", "phenomenon"]),
    (12, &["prolegomenon"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_O_OS_BYSIZE: Table = Table(&[
    (3, &["WHO", "WTO", "myo", "pro", "ufo"]),
    (4, &["Biro", "Boto", "Faro", "Lilo", "Oslo", "Togo", "Zibo", "alto", "ammo", "auto", "coco", "demo", "euro", "gyro", "info", "kilo", "lido", "limo", "lino", "loco", "logo", "memo", "mono", "pogo", "polo", "repo", "sago", "silo", "solo", "sumo", "tiro", "typo", "tyro", "zero"]),
    (5, &["Cairo", "Draco", "Idaho", "Pluto", "Porto", "Quito", "Taiko", "Tokyo", "Virgo", "aggro", "basso", "bimbo", "bingo", "bongo", "burro", "canto", "cello", "credo", "cyano", "ditto", "gizmo", "guano", "gumbo", "hippo", "jumbo", "junto", "limbo", "lingo", "macho", "macro", "metro", "micro", "panto", "photo", "piano", "pinto", "pleco", "rhino", "rondo", "saddo", "salvo", "stylo", "tempo", "torso", "verso", "yo-yo"]),
    (6, &["Bamako", "Iquico", "Kakapo", "Kokako", "Kosovo", "Majuro", "Malabo", "Maputo", "Mexico", "Milano", "Monaco", "Ningbo", "Torino", "UNESCO", "albino", "bolero", "casino", "dynamo", "embryo", "fiasco", "ghetto", "gigolo", "gringo", "hairdo", "libero", "libido", "lineno", "livedo", "medico", "octavo", "pedalo", "poncho", "psycho", "pueblo", "quarto", "rococo", "sterno", "stucco", "techno", "torero", "weirdo"]),
    (7, &["Bolzano", "Chicago", "Colombo", "Gestapo", "Lesotho", "Morocco", "Orinoco", "Orlando", "Sapporo", "Toronto", "allegro", "avocado", "cochito", "furioso", "inferno", "lumbago", "mafioso", "magneto", "oregano", "pimento", "risotto", "scherzo", "sirocco", "soprano", "testudo", "timpano", "tobacco", "tremolo", "vaquero", "vibrato"]),
    (8, &["Chimango", "Colorado", "Filipino", "Muqdisho", "Pardusco", "Santiago", "Sarajevo", "cilantro", "commando", "contango", "espresso", "falsetto", "flamenco", "impetigo", "libretto", "neutrino", "sombrero", "staccato", "terrazzo", "virtuoso"]),
    (9, &["Esperanto", "Guaiabero", "Kinkimavo", "Maracaibo", "armadillo", "contralto", "crescendo", "magnifico", "manifesto"]),
    (10, &["Greensboro", "Montenegro", "Paramaribo", "Porto-Novo", "Sacramento", "aficionado", "cappuccino", "concertino", "intermezzo", "intertrigo", "scherzando", "vermicello"]),
    (11, &["archipelago", "violoncello"]),
    (12, &["Antananarivo", "Barquisimeto", "Yamoussoukro"]),
    (13, &["generalissimo"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_O_OS_COMPLETE: Table = Table(&[
    (3, &["ISO", "NCO", "NGO", "ado", "oto"]),
    (4, &["NATO"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_UM_A_BYSIZE: Table = Table(&[
    (4, &["ovum"]),
    (5, &["datum"]),
    (7, &["agendum", "erratum", "stratum"]),
    (8, &["extremum"]),
    (9, &["bacterium"]),
    (11, &["candelabrum", "desideratum"]),
]);

#[rustfmt::skip]
pub static PL_SB_U_US_I_BYSIZE: Table = Table(&[
    (5, &["locus"]),
    (7, &["alumnus", "nucleus"]),
    (8, &["alveolus", "bacillus", "bronchus", "meniscus", "stimulus"]),
    (11, &["sarcophagus"]),
]);

#[rustfmt::skip]
pub static PL_SB_ZE_ZES_BYSIZE: Table = Table(&[
    (6, &["snooze"]),
]);

#[rustfmt::skip]
pub static PL_SB_Z_ZES_BYSIZE: Table = Table(&[
    (5, &["topaz"]),
    (6, &["quartz"]),
]);

#[rustfmt::skip]
pub static PL_V_OES_OE: Table = Table(&[
    (4, &["roes", "woes"]),
    (5, &["floes", "oboes"]),
    (6, &["canoes", "throes"]),
]);

#[rustfmt::skip]
pub static PL_V_OES_OE_ENDINGS_SIZE4: Table = Table(&[
    (4, &["hoes", "toes"]),
]);

#[rustfmt::skip]
pub static PL_V_OES_OE_ENDINGS_SIZE5: Table = Table(&[
    (5, &["shoes"]),
]);

#[rustfmt::skip]
pub static SINGULAR_PRONOUN_GENDERS: Table = Table(&[
    (6, &["neuter"]),
    (8, &["feminine"]),
    (9, &["masculine"]),
    (14, &["gender-neutral"]),
    (21, &["feminine or masculine", "masculine or feminine"]),
]);

#[rustfmt::skip]
pub static SI_PRON: Map = Map(&[
    ("acc:ourselves", "myself"),
    ("acc:them:feminine", "her"),
    ("acc:them:feminine or masculine", "her or him"),
    ("acc:them:gender-neutral", "them"),
    ("acc:them:masculine", "him"),
    ("acc:them:masculine or feminine", "him or her"),
    ("acc:them:neuter", "it"),
    ("acc:themselves:feminine", "herself"),
    ("acc:themselves:feminine or masculine", "herself or himself"),
    ("acc:themselves:gender-neutral", "themself"),
    ("acc:themselves:masculine", "himself"),
    ("acc:themselves:masculine or feminine", "himself or herself"),
    ("acc:themselves:neuter", "itself"),
    ("acc:us", "me"),
    ("acc:you", "you"),
    ("acc:yourselves", "yourself"),
    ("nom:ours", "mine"),
    ("nom:ourselves", "myself"),
    ("nom:theirs:feminine", "hers"),
    ("nom:theirs:feminine or masculine", "hers or his"),
    ("nom:theirs:gender-neutral", "theirs"),
    ("nom:theirs:masculine", "his"),
    ("nom:theirs:masculine or feminine", "his or hers"),
    ("nom:theirs:neuter", "its"),
    ("nom:themselves:feminine", "herself"),
    ("nom:themselves:feminine or masculine", "herself or himself"),
    ("nom:themselves:gender-neutral", "themself"),
    ("nom:themselves:masculine", "himself"),
    ("nom:themselves:masculine or feminine", "himself or herself"),
    ("nom:themselves:neuter", "itself"),
    ("nom:they:feminine", "she"),
    ("nom:they:feminine or masculine", "she or he"),
    ("nom:they:gender-neutral", "they"),
    ("nom:they:masculine", "he"),
    ("nom:they:masculine or feminine", "he or she"),
    ("nom:they:neuter", "it"),
    ("nom:we", "I"),
    ("nom:you", "you"),
    ("nom:yours", "yours"),
    ("nom:yourselves", "yourself"),
]);

#[rustfmt::skip]
pub static SI_SB_CHES_CHE: Table = Table(&[
    (5, &["aches"]),
    (6, &["caches", "fiches", "niches"]),
    (7, &["cloches", "creches", "douches", "psyches", "quiches"]),
    (8, &["earaches", "tranches"]),
    (9, &["backaches", "headaches", "pastiches"]),
    (10, &["avalanches", "bellyaches", "heartaches", "toothaches"]),
    (11, &["microfiches"]),
    (12, &["stomachaches"]),
]);

#[rustfmt::skip]
pub static SI_SB_CHES_CHE_CASE: Table = Table(&[
    (6, &["Roches"]),
    (7, &["Apaches"]),
    (8, &["Blanches", "Porsches"]),
    (9, &["Comanches"]),
    (10, &["Nietzsches"]),
    (11, &["Andromaches"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_A_AE_BYSIZE: Table = Table(&[
    (5, &["novae"]),
    (6, &["faunae", "florae", "hydrae", "umbrae"]),
    (7, &["amoebae", "aurorae", "lacunae", "medusae", "nebulae"]),
    (8, &["antennae", "formulae"]),
    (9, &["abscissae", "parabolae"]),
    (10, &["hyperbolae"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_A_ATA_BYSIZE: Table = Table(&[
    (6, &["bemata", "somata"]),
    (7, &["dogmata", "dramata", "edemata", "enemata", "gummata", "lemmata", "magmata", "stomata"]),
    (8, &["enigmata", "miasmata", "oedemata", "pragmata", "schemata", "stigmata", "traumata"]),
    (9, &["diplomata", "melismata", "sarcomata"]),
    (10, &["anathemata", "charismata", "lymphomata"]),
    (11, &["carcinomata"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_EN_INA_BYSIZE: Table = Table(&[
    (6, &["lumina"]),
    (7, &["stamina"]),
    (8, &["foramina"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_EX_ICES_BYSIZE: Table = Table(&[
    (6, &["apices"]),
    (7, &["indices", "latices"]),
    (8, &["cortices", "vertices", "vortices"]),
    (9, &["simplices"]),
    (10, &["pontifices"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_IM_BYSIZE: Table = Table(&[
    (5, &["goyim"]),
    (8, &["cherubim", "seraphim"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_IS_IDES_BYSIZE: Table = Table(&[
    (6, &["irides", "itides"]),
    (10, &["clitorides"]),
    (11, &["chrysalides", "ephemerides"]),
    (12, &["epididymides"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_IX_ICES_BYSIZE: Table = Table(&[
    (10, &["appendices"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_I_BYSIZE: Table = Table(&[
    (6, &["afriti"]),
    (7, &["afreeti", "efreeti"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_ON_A_BYSIZE: Table = Table(&[
    (7, &["oxymora"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_O_I_BYSIZE: Table = Table(&[
    (4, &["alti", "soli"]),
    (5, &["bassi", "piani", "tempi"]),
    (7, &["soprani"]),
    (8, &["virtuosi"]),
    (9, &["contralti"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_UM_A_BYSIZE: Table = Table(&[
    (4, &["vela"]),
    (5, &["dicta", "media", "phyla", "vacua"]),
    (6, &["crania", "lustra", "maxima", "minima", "optima", "quanta", "rostra", "stadia"]),
    (7, &["aquaria", "emporia", "encomia", "momenta", "spectra", "specula"]),
    (8, &["arboreta", "gymnasia", "trapezia", "ultimata"]),
    (9, &["compendia", "consortia", "curricula", "honoraria", "memoranda", "millennia"]),
    (10, &["interregna"]),
]);

#[rustfmt::skip]
pub static SI_SB_C_US_I_BYSIZE: Table = Table(&[
    (4, &["foci", "tori"]),
    (5, &["cacti", "fungi", "genii", "nimbi", "radii", "styli", "uteri"]),
    (6, &["incubi"]),
    (7, &["succubi"]),
    (8, &["nucleoli", "umbilici"]),
    (11, &["hippopotami"]),
]);

#[rustfmt::skip]
pub static SI_SB_ES_IS: Table = Table(&[
    (4, &["axes"]),
    (5, &["oases", "taxes"]),
    (6, &["cocces", "crises", "preces", "sepses", "theses"]),
    (7, &["chasses", "geneses", "mitoses", "nemeses", "osmoses"]),
    (8, &["analyses", "dialyses", "diereses", "emphases", "exegeses", "hypnoses", "narcoses", "necroses", "neuroses", "synopses"]),
    (9, &["catalyses", "catharses", "cirrhoses", "diagnoses", "halitoses", "paralyses", "probosces", "prognoses", "psoriases", "psychoses", "scleroses", "scolioses", "silicoses", "symbioses", "syntheses"]),
    (10, &["amanuenses", "antitheses", "apotheoses", "hydrolyses", "hypotheses", "hystereses", "metastases", "prostheses", "thromboses", "urinalyses"]),
    (11, &["parentheses", "periphrases", "prophylaxes", "telekineses"]),
    (12, &["electrolyses", "misdiagnoses", "osteoporoses", "tuberculoses"]),
    (13, &["amniocenteses", "metamorphoses", "mononucleoses", "psychokineses"]),
    (14, &["photosyntheses", "psychoanalyses"]),
    (15, &["atheroscleroses", "parthenogeneses"]),
    (16, &["arterioscleroses"]),
]);

#[rustfmt::skip]
pub static SI_SB_IES_IE: Table = Table(&[
    (4, &["hies", "lies", "pies", "ties", "vies"]),
    (6, &["aeries", "belies", "bogies", "curies", "dogies", "eyries", "genies", "movies", "oldies", "pixies", "unties"]),
    (7, &["baggies", "biggies", "birdies", "bonnies", "boogies", "bookies", "budgies", "caddies", "collies", "cookies", "coolies", "cooties", "goalies", "junkies", "kiddies", "laddies", "lassies", "magpies", "mommies", "newbies", "pinkies", "potpies", "rookies", "softies", "sorties", "species", "stymies", "veggies", "yuppies", "zombies"]),
    (8, &["brownies", "calories", "coteries", "crappies", "cutesies", "floozies", "footsies", "freebies", "groupies", "neckties", "nighties", "overlies", "prairies", "quickies", "reveries", "sweeties"]),
    (9, &["jalousies", "lingeries", "organdies", "underlies"]),
    (10, &["menageries"]),
    (11, &["cockamamies", "rotisseries"]),
    (12, &["bourgeoisies", "camaraderies"]),
]);

#[rustfmt::skip]
pub static SI_SB_IES_IE_CASE: Table = Table(&[
    (5, &["Amies", "Bries", "Eries"]),
    (6, &["Addies", "Aggies", "Allies", "Angies", "Annies", "Arties", "Basies", "Bowies", "Curies", "Dixies", "Eddies", "Effies", "Ellies", "Elsies", "Ernies", "Essies", "Jamies", "Janies", "Jodies", "Josies", "Julies", "Katies", "Lories", "Louies", "Mamies", "Maries", "Ollies", "Ozzies", "Rosies", "Roxies", "Sadies", "Susies", "Wylies"]),
    (7, &["Archies", "Aussies", "Barbies", "Barries", "Bennies", "Bernies", "Berties", "Bessies", "Betties", "Billies", "Bobbies", "Bonnies", "Callies", "Carries", "Cassies", "Cheries", "Connies", "Dannies", "Debbies", "Dollies", "Donnies", "Fannies", "Goldies", "Gracies", "Hallies", "Hatties", "Hetties", "Hollies", "Jackies", "Jannies", "Jeanies", "Jennies", "Jessies", "Jimmies", "Johnies", "Kathies", "Kellies", "Kewpies", "Lassies", "Lauries", "Leslies", "Lessies", "Lillies", "Lizzies", "Lonnies", "Lorries", "Lotties", "Maggies", "Maisies", "Marcies", "Margies", "Matties", "Mickies", "Millies", "Minnies", "Mollies", "Nannies", "Nellies", "Netties", "Reggies", "Richies", "Rickies", "Robbies", "Ronnies", "Ruthies", "Sallies", "Sammies", "Sophies", "Stacies", "Stevies", "Sylvies", "Tammies", "Terries", "Tessies", "Tommies", "Tracies", "Vickies", "Virgies", "Willies", "Winnies", "Yorkies"]),
    (8, &["Blondies", "Brandies", "Brownies", "Charlies", "Eugenies", "Flossies", "Frankies", "Freddies", "Guthries", "Jeannies", "Johnnies", "Kristies", "Laramies", "Melanies", "Mounties", "Natalies", "Pearlies", "Rosalies", "Rushdies", "Scotties", "Sherries", "Trekkies", "Valaries", "Valeries"]),
    (9, &["Annmaries", "Carnegies", "Christies", "Drambuies", "Marjories", "McKenzies", "Selassies", "Stefanies", "Valkyries"]),
    (10, &["Gillespies", "Mackenzies", "Rosemaries", "Stephanies"]),
    (11, &["Kalgoorlies"]),
    (13, &["Pottawatomies"]),
]);

#[rustfmt::skip]
pub static SI_SB_IRREGULAR: Map = Map(&[
    ("atlantes", "atlas"),
    ("atlases", "atlas"),
    ("atmas", "atman"),
    ("beefs", "beef"),
    ("beeves", "beef"),
    ("brethren", "brother"),
    ("brothers", "brother"),
    ("carmina", "carmen"),
    ("children", "child"),
    ("chilies", "chili"),
    ("chilis", "chili"),
    ("corpora", "corpus"),
    ("corpuses", "corpus"),
    ("cows", "cow"),
    ("flatfoots", "flatfoot"),
    ("ganglia", "ganglion"),
    ("ganglions", "ganglion"),
    ("genera", "genus"),
    ("genies", "genie"),
    ("genii", "genie"),
    ("graffiti", "graffito"),
    ("hoofs", "hoof"),
    ("hooves", "hoof"),
    ("infinities", "infinity"),
    ("infinity", "infinity"),
    ("jerries", "jerry"),
    ("kine", "cow"),
    ("loaves", "loaf"),
    ("lore", "lore"),
    ("lores", "lore"),
    ("lowlifes", "lowlife"),
    ("maries", "mary"),
    ("mongooses", "mongoose"),
    ("monies", "money"),
    ("mythoi", "mythos"),
    ("numina", "numen"),
    ("occipita", "occiput"),
    ("occiputs", "occiput"),
    ("octopodes", "octopus"),
    ("octopuses", "octopus"),
    ("opera", "opus"),
    ("opuses", "opus"),
    ("oxen", "ox"),
    ("penes", "penis"),
    ("penises", "penis"),
    ("roma", "rom"),
    ("romanies", "romany"),
    ("sabertooths", "sabertooth"),
    ("sabretooths", "sabretooth"),
    ("talouses", "talouse"),
    ("tenderfoots", "tenderfoot"),
    ("testes", "testis"),
    ("thiefs", "thief"),
    ("thieves", "thief"),
    ("trilbys", "trilby"),
    ("turfs", "turf"),
    ("turves", "turf"),
    ("yeses", "yes"),
]);

#[rustfmt::skip]
pub static SI_SB_IRREGULAR_CAPS: Map = Map(&[
    ("Jerrys", "Jerry"),
    ("Marys", "Mary"),
    ("Roma", "Rom"),
    ("Romanies", "Romany"),
]);

#[rustfmt::skip]
pub static SI_SB_IRREGULAR_COMPOUND: Map = Map(&[
    ("prima donnas", "prima donna"),
    ("prime donne", "prima donna"),
]);

#[rustfmt::skip]
pub static SI_SB_OES_OE: Table = Table(&[
    (4, &["does", "foes", "hoes", "roes", "toes", "woes"]),
    (5, &["aloes", "floes", "oboes", "sloes"]),
    (6, &["canoes", "pekoes", "throes"]),
    (7, &["tiptoes"]),
    (8, &["backhoes"]),
    (10, &["mistletoes"]),
]);

#[rustfmt::skip]
pub static SI_SB_OES_OE_CASE: Table = Table(&[
    (4, &["Joes", "Moes", "Noes", "Poes", "Zoes"]),
    (6, &["Chloes", "Defoes", "Tahoes"]),
    (7, &["Crusoes", "Faeroes", "Monroes", "Roscoes"]),
    (8, &["Ivanhoes", "McEnroes"]),
    (11, &["Tippecanoes"]),
]);

#[rustfmt::skip]
pub static SI_SB_OIS_OI_CASE: Table = Table(&[
    (6, &["Hanois"]),
    (8, &["Bolshois"]),
]);

#[rustfmt::skip]
pub static SI_SB_SINGULAR_S_BYSIZE: Table = Table(&[
    (4, &["sses", "uses"]),
    (6, &["itises"]),
]);

#[rustfmt::skip]
pub static SI_SB_SINGULAR_S_COMPLETE: Table = Table(&[
    (5, &["gases"]),
    (6, &["biases", "daises", "eyases", "ibises", "irises", "lenses"]),
    (7, &["aegises", "aliases", "chaoses", "ethoses", "polises"]),
    (8, &["bathoses", "caddises", "canvases", "cosmoses", "hubrises", "mantises", "pathoses", "pelvises"]),
    (9, &["glottises", "marquises", "trellises"]),
    (10, &["asbestoses", "bursitises", "cannabises", "clitorises"]),
    (11, &["acropolises", "chrysalises", "digitalises", "ephemerises", "epidermises", "sassafrases"]),
    (12, &["bronchitises", "epididymises", "metropolises", "rhinoceroses"]),
]);

#[rustfmt::skip]
pub static SI_SB_SSES_SSE: Table = Table(&[
    (6, &["posses"]),
    (7, &["mousses"]),
    (8, &["impasses"]),
    (9, &["crevasses"]),
    (10, &["demitasses"]),
    (14, &["bouillabaisses"]),
]);

#[rustfmt::skip]
pub static SI_SB_SSES_SSE_CASE: Table = Table(&[
    (6, &["Hesses", "Jesses"]),
    (8, &["Matisses"]),
    (9, &["Larousses"]),
]);

#[rustfmt::skip]
pub static SI_SB_USES_USE: Table = Table(&[
    (4, &["uses"]),
    (5, &["fuses", "muses", "ruses"]),
    (6, &["abuses", "causes", "douses", "pauses", "reuses", "souses"]),
    (7, &["blouses", "clauses", "excuses", "grouses", "misuses", "peruses", "spouses"]),
    (8, &["carouses", "contuses", "overuses", "profuses", "recluses", "suffuses"]),
    (9, &["applauses", "masseuses"]),
    (10, &["menopauses", "transfuses"]),
    (11, &["chartreuses", "hypotenuses"]),
]);

#[rustfmt::skip]
pub static SI_SB_USES_USE_CASE: Table = Table(&[
    (5, &["Duses"]),
    (6, &["Meuses"]),
    (9, &["Syracuses", "Toulouses"]),
    (11, &["Betelgeuses"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_A_AE_BYSIZE: Table = Table(&[
    (5, &["algae", "vitae"]),
    (7, &["alumnae"]),
    (8, &["personae"]),
    (9, &["vertebrae"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_CH_CHS_BYSIZE: Table = Table(&[
    (6, &["czechs"]),
    (7, &["eunuchs"]),
    (8, &["stomachs"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_EX_ICES_BYSIZE: Table = Table(&[
    (7, &["codices", "murices", "silices"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_IX_ICES_BYSIZE: Table = Table(&[
    (7, &["helices", "radices"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_LOUSE_LICE_BYSIZE: Table = Table(&[
    (4, &["lice"]),
    (8, &["booklice", "woodlice"]),
    (9, &["grapelice"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_MAN_MANS_BYSIZE: Table = Table(&[
    (6, &["humans", "lemans"]),
    (7, &["atamans", "caimans", "caymans", "desmans", "dolmans", "farmans", "harmans", "hetmans", "shamans"]),
    (8, &["cerimans", "ottomans"]),
    (9, &["talismans"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_MAN_MANS_CAPS_BYSIZE: Table = Table(&[
    (6, &["Limans", "Romans", "Yumans"]),
    (7, &["Burmans", "Germans", "Normans", "Selmans"]),
    (8, &["Bahamans", "Panamans", "Sonamans", "Tacomans", "Yakimans"]),
    (9, &["Alabamans"]),
    (10, &["Nakayamans", "Oklahomans", "Yokohamans"]),
    (11, &["Hiroshimans"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_ON_A_BYSIZE: Table = Table(&[
    (6, &["organa"]),
    (7, &["aphelia", "noumena"]),
    (8, &["asyndeta", "criteria"]),
    (9, &["hyperbata", "perihelia", "phenomena"]),
    (11, &["prolegomena"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_O_OS_BYSIZE: Table = Table(&[
    (4, &["WHOs", "WTOs", "myos", "pros", "ufos"]),
    (5, &["Biros", "Botos", "Faros", "Lilos", "Oslos", "Togos", "Zibos", "altos", "ammos", "autos", "cocos", "demos", "euros", "gyros", "infos", "kilos", "lidos", "limos", "linos", "locos", "logos", "memos", "monos", "pogos", "polos", "repos", "sagos", "silos", "solos", "sumos", "tiros", "typos", "tyros", "zeros"]),
    (6, &["Cairos", "Dracos", "Idahos", "Plutos", "Portos", "Quitos", "Taikos", "Tokyos", "Virgos", "aggros", "bassos", "bimbos", "bingos", "bongos", "burros", "cantos", "cellos", "credos", "cyanos", "dittos", "gizmos", "guanos", "gumbos", "hippos", "jumbos", "juntos", "limbos", "lingos", "machos", "macros", "metros", "micros", "pantos", "photos", "pianos", "pintos", "plecos", "rhinos", "rondos", "saddos", "salvos", "stylos", "tempos", "torsos", "versos", "yo-yos"]),
    (7, &["Bamakos", "Iquicos", "Kakapos", "Kokakos", "Kosovos", "Majuros", "Malabos", "Maputos", "Mexicos", "Milanos", "Monacos", "Ningbos", "Torinos", "UNESCOs", "albinos", "boleros", "casinos", "dynamos", "embryos", "fiascos", "ghettos", "gigolos", "gringos", "hairdos", "liberos", "libidos", "linenos", "livedos", "medicos", "octavos", "pedalos", "ponchos", "psychos", "pueblos", "quartos", "rococos", "sternos", "stuccos", "technos", "toreros", "weirdos"]),
    (8, &["Bolzanos", "Chicagos", "Colombos", "Gestapos", "Lesothos", "Moroccos", "Orinocos", "Orlandos", "Sapporos", "Torontos", "allegros", "avocados", "cochitos", "furiosos", "infernos", "lumbagos", "mafiosos", "magnetos", "oreganos", "pimentos", "risottos", "scherzos", "siroccos", "sopranos", "testudos", "timpanos", "tobaccos", "tremolos", "vaqueros", "vibratos"]),
    (9, &["Chimangos", "Colorados", "Filipinos", "Muqdishos", "Parduscos", "Santiagos", "Sarajevos", "cilantros", "commandos", "contangos", "espressos", "falsettos", "flamencos", "impetigos", "librettos", "neutrinos", "sombreros", "staccatos", "terrazzos", "virtuosos"]),
    (10, &["Esperantos", "Guaiaberos", "Kinkimavos", "Maracaibos", "armadillos", "contraltos", "crescendos", "magnificos", "manifestos"]),
    (11, &["Greensboros", "Montenegros", "Paramaribos", "Porto-Novos", "Sacramentos", "aficionados", "cappuccinos", "concertinos", "intermezzos", "intertrigos", "scherzandos", "vermicellos"]),
    (12, &["archipelagos", "violoncellos"]),
    (13, &["Antananarivos", "Barquisimetos", "Yamoussoukros"]),
    (14, &["generalissimos"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_O_OS_COMPLETE: Table = Table(&[
    (4, &["ISOs", "NCOs", "NGOs", "ados", "otos"]),
    (5, &["NATOs"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_UM_A_BYSIZE: Table = Table(&[
    (3, &["ova"]),
    (4, &["data"]),
    (6, &["agenda", "errata", "strata"]),
    (7, &["extrema"]),
    (8, &["bacteria"]),
    (10, &["candelabra", "desiderata"]),
]);

#[rustfmt::skip]
pub static SI_SB_U_US_I_BYSIZE: Table = Table(&[
    (4, &["loci"]),
    (6, &["alumni", "nuclei"]),
    (7, &["alveoli", "bacilli", "bronchi", "menisci", "stimuli"]),
    (10, &["sarcophagi"]),
]);

#[rustfmt::skip]
pub static SI_SB_VES_VE: Table = Table(&[
    (6, &["olives", "salves", "valves", "weaves"]),
    (7, &["twelves"]),
    (8, &["bivalves", "resolves"]),
    (9, &["dissolves"]),
    (11, &["interweaves"]),
]);

#[rustfmt::skip]
pub static SI_SB_VES_VE_CASE: Table = Table(&[
    (6, &["Clives"]),
    (10, &["Palmolives"]),
]);

#[rustfmt::skip]
pub static SI_SB_XES_XE: Table = Table(&[
    (4, &["axes"]),
    (7, &["annexes", "deluxes"]),
    (8, &["pickaxes"]),
]);

#[rustfmt::skip]
pub static SI_SB_ZZES_ZZ: Table = Table(&[
    (6, &["buzzes", "fizzes", "razzes"]),
    (7, &["frizzes"]),
]);

#[rustfmt::skip]
pub static SI_SB_Z_ZES: Table = Table(&[
    (7, &["topazes"]),
    (8, &["quartzes"]),
]);
