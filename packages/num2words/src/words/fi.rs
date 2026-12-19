//! Finnish.

const CARD_LOW: [&str; 20] = [
    "nolla",
    "yksi",
    "kaksi",
    "kolme",
    "neljä",
    "viisi",
    "kuusi",
    "seitsemän",
    "kahdeksan",
    "yhdeksän",
    "kymmenen",
    "yksitoista",
    "kaksitoista",
    "kolmetoista",
    "neljätoista",
    "viisitoista",
    "kuusitoista",
    "seitsemäntoista",
    "kahdeksantoista",
    "yhdeksäntoista",
];
const CARD_TENS: [&str; 10] = [
    "",
    "",
    "kaksikymmentä",
    "kolmekymmentä",
    "neljäkymmentä",
    "viisikymmentä",
    "kuusikymmentä",
    "seitsemänkymmentä",
    "kahdeksankymmentä",
    "yhdeksänkymmentä",
];
const ORD_LOW: [&str; 20] = [
    "nollas",
    "ensimmäinen",
    "toinen",
    "kolmas",
    "neljäs",
    "viides",
    "kuudes",
    "seitsemäs",
    "kahdeksas",
    "yhdeksäs",
    "kymmenes",
    "yhdestoista",
    "kahdestoista",
    "kolmastoista",
    "neljästoista",
    "viidestoista",
    "kuudestoista",
    "seitsemästoista",
    "kahdeksastoista",
    "yhdeksästoista",
];
const ORD_TENS: [&str; 10] = [
    "",
    "",
    "kahdeskymmenes",
    "kolmaskymmenes",
    "neljäskymmenes",
    "viideskymmenes",
    "kuudeskymmenes",
    "seitsemäskymmenes",
    "kahdeksaskymmenes",
    "yhdeksäskymmenes",
];
const SCALES: [(u128, &str, &str, &str); 8] = [
    (
        10u128.pow(36),
        "sekstiljoona",
        "sekstiljoonaa",
        "sekstiljoonas",
    ),
    (
        10u128.pow(30),
        "kvintiljoona",
        "kvintiljoonaa",
        "kvintiljoonas",
    ),
    (
        10u128.pow(24),
        "kvadriljoona",
        "kvadriljoonaa",
        "kvadriljoonas",
    ),
    (10u128.pow(18), "triljoona", "triljoonaa", "triljoonas"),
    (10u128.pow(12), "biljoona", "biljoonaa", "biljoonas"),
    (10u128.pow(9), "miljardi", "miljardia", "miljardis"),
    (10u128.pow(6), "miljoona", "miljoonaa", "miljoonas"),
    (10u128.pow(3), "tuhat", "tuhatta", "tuhannes"),
];

fn write_under_1000(text: &mut String, value: usize, ordinal: bool) {
    let hundreds = value / 100;
    let rem = value % 100;
    if hundreds == 1 {
        text.push_str(if ordinal { "sadas" } else { "sata" });
    } else if hundreds > 1 {
        if ordinal && hundreds == 2 {
            text.push_str("kahdes");
        } else {
            text.push_str(if ordinal {
                ORD_LOW[hundreds]
            } else {
                CARD_LOW[hundreds]
            });
        }
        text.push_str(if ordinal { "sadas" } else { "sataa" });
    }
    if rem == 0 {
        return;
    }
    if rem < 20 {
        text.push_str(if ordinal { ORD_LOW[rem] } else { CARD_LOW[rem] });
    } else {
        text.push_str(if ordinal {
            ORD_TENS[rem / 10]
        } else {
            CARD_TENS[rem / 10]
        });
        let ones = rem % 10;
        if ones > 0 {
            text.push_str(if ordinal {
                ORD_LOW[ones]
            } else {
                CARD_LOW[ones]
            });
        }
    }
}

fn write_value(text: &mut String, mut value: u128, ordinal: bool) {
    for (unit, nom, ptv, ord) in SCALES {
        if value < unit {
            continue;
        }
        let div = value / unit;
        value %= unit;
        if div == 1 {
            text.push_str(if ordinal { ord } else { nom });
        } else {
            if ordinal && div == 2 {
                text.push_str("kahdes");
            } else {
                write_value(text, div, ordinal);
            }
            text.push_str(if ordinal { ord } else { ptv });
        }
        if value > 0 {
            text.push(' ');
        }
    }
    if value > 0 {
        write_under_1000(text, value as usize, ordinal);
    }
}

pub fn words(number: u128, variant: u8) -> Option<String> {
    let ordinal = match variant {
        0 => false,
        1 => true,
        _ => return None,
    };
    if number == 0 {
        return Some(if ordinal { "nollas" } else { "nolla" }.to_owned());
    }
    let mut text = String::with_capacity(96);
    write_value(&mut text, number, ordinal);
    Some(text)
}
