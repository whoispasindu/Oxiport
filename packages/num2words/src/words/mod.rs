//! Whole numbers for languages that do not join their words with a shared rule.
//!
//! Each module has a `words` function that takes a number and a variant, such as another gender.
//! It returns `None` for numbers and variants that the original Python code has to write.

mod am;
mod ar;
mod az;
mod be;
mod bn;
mod ce;
mod cs;
mod cy;
mod fa;
mod fi;
mod he;
mod hu;
mod id;
mod it;
mod ja;
mod kz;
mod lt;
mod lv;
mod pl;
mod ru;
mod sk;
mod sr;
mod tet;
mod th;
mod tr;
mod uk;
mod vi;

/// Writes a whole number in one language.
pub type Words = fn(u128, u8) -> Option<String>;

/// Finds the function of a language by its code.
pub fn find(language: &str) -> Option<Words> {
    Some(match language {
        "am" => am::words,
        "ar" => ar::words,
        "az" => az::words,
        "be" => be::words,
        "bn" => bn::words,
        "ce" => ce::words,
        "cs" => cs::words,
        "cy" => cy::words,
        "fa" => fa::words,
        "fi" => fi::words,
        "he" => he::words,
        "hu" => hu::words,
        "id" => id::words,
        "it" => it::words,
        "ja" => ja::words,
        "kz" => kz::words,
        "lt" => lt::words,
        "lv" => lv::words,
        "pl" => pl::words,
        "ru" => ru::words,
        "sk" => sk::words,
        "sr" => sr::words,
        "tet" => tet::words,
        "th" => th::words,
        "tr" => tr::words,
        "uk" => uk::words,
        "vi" => vi::words,
        _ => return None,
    })
}

/// Splits a number into groups of three digits, the largest group first.
///
/// Each group comes with its position, which is 0 for the last three digits.
fn groups(number: u128) -> impl Iterator<Item = (usize, usize)> {
    let mut divisors = [0; 13];
    let mut count = 0;
    let mut rest = number;
    while rest > 0 && count < divisors.len() {
        divisors[count] = (rest % 1000) as usize;
        rest /= 1000;
        count += 1;
    }
    (0..count)
        .rev()
        .map(move |position| (position, divisors[position]))
}

/// The hundreds, tens and ones of a group of three digits.
fn digits(group: usize) -> (usize, usize, usize) {
    (group / 100, group / 10 % 10, group % 10)
}

/// Adds a word after a space.
fn push(text: &mut String, word: &str) {
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(word);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_numbers_into_groups() {
        assert_eq!(
            groups(1_020_003).collect::<Vec<_>>(),
            [(2, 1), (1, 20), (0, 3)]
        );
        assert_eq!(groups(0).count(), 0);
        assert_eq!(groups(u128::MAX).count(), 13);
    }

    #[test]
    fn unknown_languages_have_no_words() {
        assert!(find("xx").is_none());
    }
}
