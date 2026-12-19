//! Tetum.

use super::push;

const MAXVAL: u128 = 1_000_000_000_000_000_000_000_000_000;

const LOW: [&str; 11] = [
    "mamuk", "ida", "rua", "tolu", "haat", "lima", "neen", "hitu", "ualu", "sia", "sanulu",
];

const TENS: [&str; 10] = [
    "", "sanulu", "ruanulu", "tolunulu", "haatnulu", "limanulu", "neenulu", "hitunulu", "ualunulu",
    "sianulu",
];

const SCALES: [(u128, &str); 6] = [
    (1_000_000_000_000_000_000_000_000, "kuatriliaun"),
    (1_000_000_000_000_000_000, "triliaun"),
    (1_000_000_000_000, "biliaun"),
    (1_000_000, "miliaun"),
    (1_000, "rihun"),
    (100, "atus"),
];

const HO_SCALES: [(&str, &str); 4] = [
    ("kuatriliaun ho", "ho kuatriliaun"),
    ("triliaun ho", "ho triliaun"),
    ("biliaun ho", "ho biliaun"),
    ("miliaun ho", "ho miliaun"),
];

fn is_ho_sum(cnum: u128, nnum: u128) -> bool {
    let sum = cnum + nnum;
    if nnum >= 10 || sum <= 100 {
        return false;
    }
    let mut inner = sum / 10;
    while inner >= 10 {
        if !inner.is_multiple_of(10) {
            return false;
        }
        inner /= 10;
    }
    true
}

fn write_raw(value: u128, text: &mut String, may_use_ho: bool) -> Option<()> {
    if value <= 10 {
        push(text, LOW.get(value as usize)?);
        return Some(());
    }
    if value < 100 {
        let tens = (value / 10) as usize;
        let ones = (value % 10) as usize;
        push(text, TENS.get(tens)?);
        if ones > 0 {
            push(text, "resin");
            push(text, LOW.get(ones)?);
        }
        return Some(());
    }
    let &(scale, word) = SCALES.iter().find(|&&(scale, _)| scale <= value)?;
    let div = value / scale;
    let rem = value % scale;
    let ho = rem > 0 && is_ho_sum(div * scale, rem);
    if ho && !may_use_ho {
        return None;
    }
    if ho {
        push(text, "ho");
    }
    push(text, word);
    write_raw(div, text, may_use_ho)?;
    if rem > 0 {
        if rem < 10 {
            if !ho {
                push(text, "resin");
            }
            push(text, LOW.get(rem as usize)?);
        } else {
            write_raw(rem, text, may_use_ho)?;
        }
    }
    Some(())
}

fn ho_result(mut result: String, value: u128) -> String {
    if result.contains("ho") {
        if value >= 10_000_000 && result.contains("rihun ho") {
            result = result.replace("rihun ho", "ho rihun");
        }
        for (from, to) in HO_SCALES {
            if result.contains(from) {
                result = result.replace(from, to);
            }
        }
        if let Some(rest) = result.strip_prefix("ho ") {
            result = rest.to_owned();
        }
    }
    result
}

fn remove_ho(mut result: String, value: u128) -> String {
    result = ho_result(result, value);
    if value > 100
        && !value.is_multiple_of(10)
        && (value / 10).is_multiple_of(10)
        && (value < 10_000 || !(value / 10_000).is_multiple_of(10))
        && result.contains("ho")
    {
        result = result.replace("ho", "").replace("  ", " ");
    }
    result
}

/// Variant 1 is for a converter that has not used "ho" yet, which Python has to note.
pub fn words(number: u128, variant: u8) -> Option<String> {
    if variant > 1 || number >= MAXVAL {
        return None;
    }
    if number == 0 {
        return Some("mamuk".to_owned());
    }
    let mut text = String::with_capacity(96);
    write_raw(number, &mut text, variant == 0)?;
    Some(remove_ho(text, number))
}
