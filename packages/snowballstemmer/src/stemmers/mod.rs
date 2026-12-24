//! Every stemmer. Written by `generate/translate.py`. Do not edit.

mod arabic;
mod armenian;
mod basque;
mod catalan;
mod czech;
mod danish;
mod dutch;
mod dutch_porter;
mod earlymodernenglish;
mod english;
mod esperanto;
mod estonian;
mod finnish;
mod french;
mod german;
mod greek;
mod hindi;
mod hungarian;
mod indonesian;
mod irish;
mod italian;
mod lithuanian;
mod nepali;
mod norwegian;
mod persian;
mod polish;
mod porter;
mod portuguese;
mod romanian;
mod russian;
mod serbian;
mod sesotho;
mod spanish;
mod swedish;
mod tamil;
mod turkish;
mod ukrainian;
mod yiddish;

use crate::language::Language;

/// The stemmers in the order of their names.
pub const LANGUAGES: &[Language] = &[
    Language {
        module: "arabic_stemmer",
        run: arabic::stem,
        variables: &[],
    },
    Language {
        module: "armenian_stemmer",
        run: armenian::stem,
        variables: &[],
    },
    Language {
        module: "basque_stemmer",
        run: basque::stem,
        variables: &[],
    },
    Language {
        module: "catalan_stemmer",
        run: catalan::stem,
        variables: &[],
    },
    Language {
        module: "czech_stemmer",
        run: czech::stem,
        variables: &[],
    },
    Language {
        module: "danish_stemmer",
        run: danish::stem,
        variables: &["I_p1"],
    },
    Language {
        module: "dutch_porter_stemmer",
        run: dutch_porter::stem,
        variables: &["I_p1", "B_e_found"],
    },
    Language {
        module: "dutch_stemmer",
        run: dutch::stem,
        variables: &["I_p2", "I_p1"],
    },
    Language {
        module: "earlymodernenglish_stemmer",
        run: earlymodernenglish::stem,
        variables: &[],
    },
    Language {
        module: "english_stemmer",
        run: english::stem,
        variables: &[],
    },
    Language {
        module: "esperanto_stemmer",
        run: esperanto::stem,
        variables: &[],
    },
    Language {
        module: "estonian_stemmer",
        run: estonian::stem,
        variables: &[],
    },
    Language {
        module: "finnish_stemmer",
        run: finnish::stem,
        variables: &[],
    },
    Language {
        module: "french_stemmer",
        run: french::stem,
        variables: &[],
    },
    Language {
        module: "german_stemmer",
        run: german::stem,
        variables: &[],
    },
    Language {
        module: "greek_stemmer",
        run: greek::stem,
        variables: &[],
    },
    Language {
        module: "hindi_stemmer",
        run: hindi::stem,
        variables: &[],
    },
    Language {
        module: "hungarian_stemmer",
        run: hungarian::stem,
        variables: &[],
    },
    Language {
        module: "indonesian_stemmer",
        run: indonesian::stem,
        variables: &["I_prefix", "I_measure"],
    },
    Language {
        module: "irish_stemmer",
        run: irish::stem,
        variables: &[],
    },
    Language {
        module: "italian_stemmer",
        run: italian::stem,
        variables: &[],
    },
    Language {
        module: "lithuanian_stemmer",
        run: lithuanian::stem,
        variables: &[],
    },
    Language {
        module: "nepali_stemmer",
        run: nepali::stem,
        variables: &[],
    },
    Language {
        module: "norwegian_stemmer",
        run: norwegian::stem,
        variables: &[],
    },
    Language {
        module: "persian_stemmer",
        run: persian::stem,
        variables: &[],
    },
    Language {
        module: "polish_stemmer",
        run: polish::stem,
        variables: &["I_p1"],
    },
    Language {
        module: "porter_stemmer",
        run: porter::stem,
        variables: &[],
    },
    Language {
        module: "portuguese_stemmer",
        run: portuguese::stem,
        variables: &[],
    },
    Language {
        module: "romanian_stemmer",
        run: romanian::stem,
        variables: &[],
    },
    Language {
        module: "russian_stemmer",
        run: russian::stem,
        variables: &[],
    },
    Language {
        module: "serbian_stemmer",
        run: serbian::stem,
        variables: &[],
    },
    Language {
        module: "sesotho_stemmer",
        run: sesotho::stem,
        variables: &[],
    },
    Language {
        module: "spanish_stemmer",
        run: spanish::stem,
        variables: &[],
    },
    Language {
        module: "swedish_stemmer",
        run: swedish::stem,
        variables: &[],
    },
    Language {
        module: "tamil_stemmer",
        run: tamil::stem,
        variables: &["B_found_vetrumai_urupu"],
    },
    Language {
        module: "turkish_stemmer",
        run: turkish::stem,
        variables: &[],
    },
    Language {
        module: "ukrainian_stemmer",
        run: ukrainian::stem,
        variables: &[],
    },
    Language {
        module: "yiddish_stemmer",
        run: yiddish::stem,
        variables: &[],
    },
];
