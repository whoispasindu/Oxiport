//! The original's rule for which words are spell checked at all.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyFloat;

fn could_be_number(word: &[char]) -> bool {
    let mut has_digit = false;
    for &c in word {
        let allowed = match c {
            '0'..='9' => {
                has_digit = true;
                true
            }
            '+' | '-' | '.' | '_' | '\0'..=' ' | '\x7f' => true,
            _ if c.is_ascii() => "aefintyAEFINTY".contains(c),
            _ => {
                has_digit = true;
                !c.is_alphabetic()
            }
        };
        if !allowed {
            return false;
        }
    }
    has_digit || contains_ignore_case(word, "nan") || contains_ignore_case(word, "inf")
}

fn contains_ignore_case(word: &[char], needle: &str) -> bool {
    word.windows(needle.len())
        .any(|window| equals_ignore_case(window, needle))
}

fn equals_ignore_case(word: &[char], other: &str) -> bool {
    word.len() == other.len()
        && word
            .iter()
            .zip(other.chars())
            .all(|(c, o)| c.eq_ignore_ascii_case(&o))
}

/// Whether `word` should be spell checked: not punctuation, not too long and not a number.
pub fn should_check(py: Python<'_>, word: &[char], longest_word: usize) -> PyResult<bool> {
    if let [c] = word
        && c.is_ascii_punctuation()
    {
        return Ok(false);
    }
    if word.len() > longest_word.saturating_add(3) {
        return Ok(false);
    }
    if ["nan", "inf", "infinity"]
        .iter()
        .any(|name| equals_ignore_case(word, name))
        || !could_be_number(word)
    {
        return Ok(true);
    }
    let text: String = word.iter().collect();
    match py.get_type::<PyFloat>().call1((text,)) {
        Ok(_) => Ok(false),
        Err(error) if error.is_instance_of::<PyValueError>(py) => Ok(true),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_filter_keeps_everything_float_accepts() {
        for text in [
            "1",
            "1e5",
            " 1.5 ",
            "1_000",
            "-NaN",
            "+inf",
            "-Infinity",
            "١٢٣",
            "\u{a0}7",
        ] {
            assert!(could_be_number(&text.chars().collect::<Vec<_>>()), "{text}");
        }
        for text in ["", "fat", "hello", "1st", "naïve", "e", "-", "infant"] {
            let expected = text == "infant";
            assert_eq!(
                could_be_number(&text.chars().collect::<Vec<_>>()),
                expected,
                "{text}"
            );
        }
    }
}
