//! How each language joins two neighbouring parts of a number.
//!
//! Every function mirrors the `merge` method of the original language class, including its
//! quirks. `None` means the original would fail or the result would not fit, and the caller
//! then runs the original code.

const MILLION: u128 = 1_000_000;
const BILLION: u128 = 1_000_000_000;

/// Words for a part of a number, and the value the original attaches to them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub value: u128,
}

impl Part {
    pub fn new(text: impl Into<String>, value: u128) -> Self {
        Self {
            text: text.into(),
            value,
        }
    }
}

/// The word Romanian uses for a digit in front of "hundred", "thousand" and so on.
pub enum Inflection {
    NotInflected,
    Word(String),
}

/// Converter state that the original changes between calls.
pub struct Live<'a> {
    pub ordinal: bool,
    pub gender_stem: &'a str,
    pub inflection: &'a dyn Fn(u128, u128) -> Option<Inflection>,
}

/// Word forms used by the Romanian rule.
#[derive(Debug)]
pub struct Suffixes {
    pub mega: String,
    pub mega_plural: String,
    pub giga_plural: String,
}

/// The merge rule of one language.
#[derive(Debug)]
pub enum Rule {
    Catalan,
    Danish,
    Dutch,
    English,
    Esperanto,
    French,
    FrenchRegional,
    German,
    Icelandic {
        words: Vec<u128>,
    },
    Indic {
        vowel_signs: Vec<String>,
        link: &'static str,
    },
    Korean,
    Norwegian,
    Portuguese {
        hundreds: Vec<(u128, String)>,
        brazilian: bool,
    },
    Romanian(Suffixes),
    Slovenian,
    Spanish,
    Swedish,
    Tajik {
        low_words: Vec<String>,
    },
}

impl Rule {
    pub fn merge(&self, left: Part, right: Part, live: &Live) -> Option<Part> {
        match self {
            Self::Catalan => catalan(left, right),
            Self::Danish => danish(left, right, live.ordinal),
            Self::Dutch => dutch(left, right),
            Self::English => english(left, right),
            Self::Esperanto => esperanto(left, right),
            Self::French => french(left, right),
            Self::FrenchRegional => french_regional(left, right),
            Self::German => german(left, right),
            Self::Icelandic { words } => icelandic(left, right, words),
            Self::Indic { vowel_signs, link } => indic(left, right, vowel_signs, link),
            Self::Korean => korean(left, right),
            Self::Norwegian => norwegian(left, right),
            Self::Portuguese {
                hundreds,
                brazilian,
            } => portuguese(left, right, hundreds, *brazilian),
            Self::Romanian(suffixes) => romanian(left, right, suffixes, live.inflection),
            Self::Slovenian => slovenian(left, right, live.ordinal),
            Self::Spanish => spanish(left, right, live.gender_stem),
            Self::Swedish => swedish(left, right),
            Self::Tajik { low_words } => tajik(left, right, low_words),
        }
    }
}

fn joined(left: &Part, between: &str, right: &Part, value: Option<u128>) -> Option<Part> {
    let mut text = String::with_capacity(left.text.len() + between.len() + right.text.len());
    text.push_str(&left.text);
    text.push_str(between);
    text.push_str(&right.text);
    Some(Part::new(text, value?))
}

fn sum(left: &Part, right: &Part) -> Option<u128> {
    left.value.checked_add(right.value)
}

fn product(left: &Part, right: &Part) -> Option<u128> {
    left.value.checked_mul(right.value)
}

fn drop_last(text: &mut String, count: usize) {
    for _ in 0..count {
        text.pop();
    }
}

fn english(left: Part, right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < 100 {
        Some(right)
    } else if 100 > l && l > r {
        joined(&left, "-", &right, sum(&left, &right))
    } else if l >= 100 && 100 > r {
        joined(&left, " and ", &right, sum(&left, &right))
    } else if r > l {
        joined(&left, " ", &right, product(&left, &right))
    } else {
        joined(&left, ", ", &right, sum(&left, &right))
    }
}

fn norwegian(left: Part, right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < 100 {
        Some(right)
    } else if 100 > l && l > r {
        joined(&left, "", &right, sum(&left, &right))
    } else if l >= 100 && 100 > r {
        joined(&left, " og ", &right, sum(&left, &right))
    } else if r > l {
        joined(&left, " ", &right, product(&left, &right))
    } else {
        joined(&left, " ", &right, sum(&left, &right))
    }
}

fn swedish(left: Part, mut right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < 100 {
        Some(right)
    } else if (100 > l && l > r) || (l >= 100 && 100 > r) {
        joined(&left, "", &right, sum(&left, &right))
    } else if r >= MILLION && l == 1 {
        drop_last(&mut right.text, 2);
        Some(Part::new(format!("en {}", right.text), l.checked_add(r)?))
    } else if r >= MILLION && l > 1 {
        joined(&left, " ", &right, sum(&left, &right))
    } else if r > l {
        joined(&left, "", &right, product(&left, &right))
    } else {
        joined(&left, " ", &right, sum(&left, &right))
    }
}

fn indic(mut left: Part, right: Part, vowel_signs: &[String], link: &str) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < 100 {
        Some(right)
    } else if 100 > l && l > r {
        joined(&left, "-", &right, sum(&left, &right))
    } else if l >= 100 && 100 > r {
        let last = left.text.chars().next_back()?;
        let value = sum(&left, &right);
        if vowel_signs.iter().any(|sign| sign.chars().eq([last])) {
            left.text.pop();
        } else {
            left.text.push_str(link);
        }
        joined(&left, " ", &right, value)
    } else if r > l {
        joined(&left, " ", &right, product(&left, &right))
    } else {
        joined(&left, " ", &right, sum(&left, &right))
    }
}

fn tajik(left: Part, right: Part, low_words: &[String]) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < 100 {
        Some(right)
    } else if 100 > l && l > r {
        match left.text.as_str() {
            "си" => joined(&left, "ю ", &right, sum(&left, &right)),
            "панҷоҳ" => Some(Part::new(
                format!("панҷову {}", right.text),
                l.checked_add(r)?,
            )),
            _ => joined(&left, "у ", &right, sum(&left, &right)),
        }
    } else if r > l {
        if left.text == "яксад" && !low_words.contains(&right.text) {
            Some(Part::new(format!("сад {}", right.text), l.checked_mul(r)?))
        } else if right.text == "сад" {
            joined(&left, "", &right, product(&left, &right))
        } else {
            joined(&left, " ", &right, product(&left, &right))
        }
    } else {
        joined(&left, "у ", &right, sum(&left, &right))
    }
}

fn korean(left: Part, right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r <= 10_000 {
        Some(right)
    } else if 10_000 > l && l > r {
        joined(&left, "", &right, sum(&left, &right))
    } else if l >= 10_000 && l > r {
        joined(&left, " ", &right, sum(&left, &right))
    } else {
        joined(&left, "", &right, product(&left, &right))
    }
}

fn esperanto(left: Part, right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < MILLION {
        return Some(right);
    }
    let value = sum(&left, &right);
    if r >= MILLION && l > 1 {
        return Some(Part::new(format!("{} {}j", left.text, right.text), value?));
    }
    joined(&left, if r == 100 { "" } else { " " }, &right, value)
}

fn joined_french(left: &Part, right: &Part, linked_by_et: bool) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if r < l && l < 100 {
        let between = if r % 10 == 1 && linked_by_et {
            " et "
        } else {
            "-"
        };
        joined(left, between, right, sum(left, right))
    } else if r > l {
        joined(left, " ", right, product(left, right))
    } else {
        joined(left, " ", right, sum(left, right))
    }
}

fn french(mut left: Part, mut right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r < MILLION {
            return Some(right);
        }
    } else {
        let takes_plural = l % 100 == 80 || (l.is_multiple_of(100) && l < 1000);
        if takes_plural && r < MILLION && left.text.ends_with('s') {
            left.text.pop();
        }
        if l < 1000 && r != 1000 && !right.text.ends_with('s') && r.is_multiple_of(100) {
            right.text.push('s');
        }
    }
    joined_french(&left, &right, l != 80)
}

fn french_regional(left: Part, mut right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < MILLION {
        return Some(right);
    }
    if l < 1000 && r != 1000 && !right.text.ends_with('s') && r.is_multiple_of(100) {
        right.text.push('s');
    }
    joined_french(&left, &right, true)
}

fn german(mut left: Part, mut right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r == 100 || r == 1000 {
            return Some(Part::new(format!("ein{}", right.text), r));
        } else if r < MILLION {
            return Some(right);
        }
        left.text = "eine".into();
    }
    if r > l {
        if r >= MILLION {
            if l > 1 {
                right
                    .text
                    .push_str(if right.text.ends_with('e') { "n" } else { "en" });
            }
            left.text.push(' ');
        }
        return joined(&left, "", &right, product(&left, &right));
    }
    let value = sum(&left, &right);
    if r < 10 && 10 < l && l < 100 {
        let unit = if r == 1 { "ein" } else { &right.text };
        return Some(Part::new(format!("{unit}und{}", left.text), value?));
    } else if l >= MILLION {
        left.text.push(' ');
    }
    joined(&left, "", &right, value)
}

fn dutch(mut left: Part, right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r < MILLION {
            return Some(right);
        }
        left.text = "een".into();
    }
    if r > l {
        let between = if r >= MILLION { " " } else { "" };
        return joined(&left, between, &right, product(&left, &right));
    }
    let value = sum(&left, &right);
    if r < 10 && 10 < l && l < 100 {
        let unit = if r == 1 { "een" } else { &right.text };
        let link = if unit.ends_with('e') { "ën" } else { "en" };
        return Some(Part::new(format!("{unit}{link}{}", left.text), value?));
    }
    joined(&left, if l >= MILLION { " " } else { "" }, &right, value)
}

fn danish(mut left: Part, right: Part, ordinal: bool) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r < MILLION || ordinal {
            return Some(if r == 100 || r == 1000 {
                Part::new(format!("et{}", right.text), r)
            } else {
                right
            });
        }
        left.text = "en".into();
    }
    if r > l {
        let between = if r >= MILLION { " " } else { "" };
        return joined(&left, between, &right, product(&left, &right));
    }
    let value = sum(&left, &right);
    if (100..1000).contains(&l) {
        left.text.push_str(" og ");
    } else if (1000..=100_000).contains(&l) {
        left.text.push_str("e og ");
    }
    if r < 10 && 10 < l && l < 100 {
        let unit = if r == 1 { "en" } else { &right.text };
        return Some(Part::new(format!("{unit}og{}", left.text), value?));
    } else if l >= MILLION {
        left.text.push(' ');
    }
    joined(&left, "", &right, value)
}

fn catalan(mut left: Part, mut right: Part) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r < MILLION {
            return Some(right);
        }
        left.text = "un".into();
    }
    if r < l {
        let between = if l < 100 { "-" } else { " " };
        return joined(&left, between, &right, sum(&left, &right));
    }
    if r.is_multiple_of(MILLION) && l > 1 {
        drop_last(&mut right.text, 3);
        right.text.push_str("lions");
    }
    if r == 100 {
        right.text.push('s');
        joined(&left, "-", &right, product(&left, &right))
    } else {
        joined(&left, " ", &right, product(&left, &right))
    }
}

fn spanish(mut left: Part, mut right: Part, gender_stem: &str) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r < MILLION {
            return Some(right);
        }
        left.text = "un".into();
    } else if l == 100 && !r.is_multiple_of(1000) {
        left.text.push('t');
        left.text.push_str(gender_stem);
    }
    if r < l {
        let between = if l < 100 { " y " } else { " " };
        return joined(&left, between, &right, sum(&left, &right));
    }
    if r.is_multiple_of(MILLION) && l > 1 {
        drop_last(&mut right.text, 3);
        right.text.push_str("lones");
    }
    if r != 100 {
        return joined(&left, " ", &right, product(&left, &right));
    }
    match l {
        5 => {
            left.text = "quinien".into();
            right.text.clear();
        }
        7 => left.text = "sete".into(),
        9 => left.text = "nove".into(),
        _ => {}
    }
    right.text.push('t');
    right.text.push_str(gender_stem);
    right.text.push('s');
    joined(&left, "", &right, product(&left, &right))
}

fn portuguese(
    mut left: Part,
    mut right: Part,
    hundreds: &[(u128, String)],
    brazilian: bool,
) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 {
        if r < MILLION {
            return Some(right);
        }
        left.text = "um".into();
    } else if l == 100 && !r.is_multiple_of(1000) {
        left.text = "cento".into();
    }
    if r < l {
        return joined(&left, " e ", &right, sum(&left, &right));
    }
    if l > 1 && r.is_multiple_of(MILLION) {
        drop_last(&mut right.text, 4);
        right
            .text
            .push_str(if !brazilian && r.is_multiple_of(BILLION) {
                "liões"
            } else {
                "lhões"
            });
    }
    if !brazilian && right.text == "milião" {
        right.text = "milhão".into();
    }
    let value = product(&left, &right);
    if r == 100 {
        let (_, word) = hundreds.iter().find(|(digit, _)| *digit == l)?;
        return Some(Part::new(word.as_str(), value?));
    }
    joined(&left, " ", &right, value)
}

fn romanian(
    left: Part,
    right: Part,
    suffixes: &Suffixes,
    inflection: &dyn Fn(u128, u128) -> Option<Inflection>,
) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    let inflected = romanian_noun(&right.text, l, suffixes)?;
    if (1..10).contains(&l) {
        return Some(match inflection(r, l)? {
            Inflection::NotInflected => right,
            Inflection::Word(digit) => Part::new(format!("{digit} {inflected}"), r),
        });
    }
    if 10 < l && l < 100 {
        if l.is_multiple_of(10) {
            if matches!(inflection(r, 0)?, Inflection::NotInflected) {
                return joined(&left, " și ", &right, sum(&left, &right));
            }
        } else if l % 10 == 2 {
            let feminine = left.text.replace("doi", "două");
            return Some(Part::new(
                format!("{feminine} {inflected}"),
                l.checked_mul(r)?,
            ));
        }
    }
    Some(Part::new(
        format!("{} {inflected}", left.text),
        l.checked_mul(r)?,
    ))
}

fn romanian_noun(text: &str, count: u128, suffixes: &Suffixes) -> Option<String> {
    let mut forms = text.split('/');
    let singular = forms.next()?;
    let mut noun = match forms.next() {
        None => singular.to_owned(),
        Some(_) if count == 1 => singular.to_owned(),
        Some(ending) => {
            let mut plural = singular.to_owned();
            plural.pop();
            plural.push_str(ending);
            if count == 0 || (1..20).contains(&(count % 100)) {
                plural
            } else {
                format!("de {plural}")
            }
        }
    };
    if count > 1 {
        if noun.ends_with(&suffixes.mega) {
            noun = noun.replace(&suffixes.mega, &suffixes.mega_plural);
        } else if noun.ends_with("iliare") {
            noun = noun.replace("iliare", &suffixes.giga_plural);
        }
    }
    Some(noun)
}

fn slovenian(mut left: Part, mut right: Part, ordinal: bool) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    let count = &mut left.text;
    if ordinal && count.ends_with("dve") && r <= MILLION {
        count.pop();
        count.push('a');
    }
    if !ordinal && count == "dve" && r < BILLION {
        *count = "dva".into();
    }
    if !ordinal && r == MILLION && (count.ends_with("tri") || count.ends_with("štiri")) {
        if count.ends_with("štiri") {
            count.pop();
        }
        count.push_str("je");
    }
    if (20..100).contains(&l) && r == 2 {
        right.text = "dva".into();
    }
    if count.ends_with("ena") && r >= 1000 {
        count.pop();
    }
    if l == 1 {
        if r < MILLION || ordinal {
            return Some(right);
        }
        count.clear();
    }
    if r > l {
        if r >= MILLION {
            slovenian_million(count, &mut right.text, l, ordinal);
        }
        if r >= 100 && !ordinal && !count.is_empty() {
            count.push(' ');
        }
        return joined(&left, "", &right, product(&left, &right));
    }
    let value = sum(&left, &right);
    if r < 10 && 10 < l && l < 100 {
        return Some(Part::new(format!("{}in{}", right.text, left.text), value?));
    }
    let between = if l >= 100 && !ordinal { " " } else { "" };
    joined(&left, between, &right, value)
}

fn slovenian_million(count: &mut String, noun: &mut String, value: u128, ordinal: bool) {
    let masculine = noun.ends_with('n');
    let ends_in_d = noun.ends_with('d');
    if ordinal {
        noun.push('t');
    } else if value == 2 {
        noun.push(if ends_in_d { 'i' } else { 'a' });
    } else if 2 < value && value < 5 {
        noun.push(if ends_in_d { 'e' } else { 'i' });
    } else if count.ends_with("en") {
    } else if count.ends_with("dve") && masculine {
        count.pop();
        count.push('a');
        noun.push('a');
    } else if count.ends_with("je") && masculine {
        noun.push('i');
    } else if ends_in_d {
        noun.push('a');
    } else if !masculine {
        noun.push_str("ov");
    }
}

fn icelandic(left: Part, right: Part, words: &[u128]) -> Option<Part> {
    let (l, r) = (left.value, right.value);
    if l == 1 && r < 100 {
        return Some(right);
    }
    let multiplied = l < r;
    if !multiplied && (l == r || !words.contains(&r)) {
        return joined(&left, " ", &right, sum(&left, &right));
    }
    let noun = icelandic_noun(&right.text, l);
    let count = icelandic_count(&left.text, &noun)?;
    Some(if multiplied {
        Part::new(format!("{count} {noun}"), l.checked_mul(r)?)
    } else {
        Part::new(format!("{count} og {noun}"), l.checked_add(r)?)
    })
}

fn icelandic_noun(noun: &str, count: u128) -> String {
    if count % 10 == 1 && count % 100 != 11 {
        noun.to_owned()
    } else if noun.contains("illjarður") {
        noun.replace("illjarður", "illjarðar")
    } else if noun.contains("illjón") {
        noun.replace("illjón", "illjónir")
    } else if noun == "hundrað" {
        "hundruð".to_owned()
    } else {
        noun.to_owned()
    }
}

fn icelandic_count(count: &str, noun: &str) -> Option<String> {
    let last = count.split_whitespace().next_back()?;
    let [masculine, feminine, neuter] = match last {
        "einn" => ["einn", "ein", "eitt"],
        "tveir" => ["tveir", "tvær", "tvö"],
        "þrír" => ["þrír", "þrjár", "þrjú"],
        "fjórir" => ["fjórir", "fjórar", "fjögur"],
        _ => return Some(count.to_owned()),
    };
    let form = if noun.contains("hund") || noun.contains("þús") {
        neuter
    } else if !noun.contains("illjarð") && noun.contains("illjón") {
        feminine
    } else {
        masculine
    };
    Some(count.replace(last, form))
}
