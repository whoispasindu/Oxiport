//! Constant word tables matching the default `parserinfo` class.

/// Returns whether `word` is in the default `parserinfo.JUMP` table.
pub fn is_jump(word: &str) -> bool {
    match word.len() {
        1 => matches!(
            word.as_bytes().first(),
            Some(b' ' | b'.' | b',' | b';' | b'-' | b'/' | b'\'' | b'm' | b'M' | b't' | b'T')
        ),
        2 => {
            word.eq_ignore_ascii_case("at")
                || word.eq_ignore_ascii_case("on")
                || word.eq_ignore_ascii_case("ad")
                || word.eq_ignore_ascii_case("of")
                || word.eq_ignore_ascii_case("st")
                || word.eq_ignore_ascii_case("nd")
                || word.eq_ignore_ascii_case("rd")
                || word.eq_ignore_ascii_case("th")
        }
        3 => word.eq_ignore_ascii_case("and"),
        _ => false,
    }
}

/// Returns the weekday index (0 = Mon .. 6 = Sun) if `word` names a weekday.
pub fn lookup_weekday(word: &str) -> Option<u8> {
    if word.eq_ignore_ascii_case("mon") || word.eq_ignore_ascii_case("monday") {
        Some(0)
    } else if word.eq_ignore_ascii_case("tue") || word.eq_ignore_ascii_case("tuesday") {
        Some(1)
    } else if word.eq_ignore_ascii_case("wed") || word.eq_ignore_ascii_case("wednesday") {
        Some(2)
    } else if word.eq_ignore_ascii_case("thu") || word.eq_ignore_ascii_case("thursday") {
        Some(3)
    } else if word.eq_ignore_ascii_case("fri") || word.eq_ignore_ascii_case("friday") {
        Some(4)
    } else if word.eq_ignore_ascii_case("sat") || word.eq_ignore_ascii_case("saturday") {
        Some(5)
    } else if word.eq_ignore_ascii_case("sun") || word.eq_ignore_ascii_case("sunday") {
        Some(6)
    } else {
        None
    }
}

/// Returns the month number (1..=12) if `word` names a month.
pub fn lookup_month(word: &str) -> Option<u8> {
    if word.eq_ignore_ascii_case("jan") || word.eq_ignore_ascii_case("january") {
        Some(1)
    } else if word.eq_ignore_ascii_case("feb") || word.eq_ignore_ascii_case("february") {
        Some(2)
    } else if word.eq_ignore_ascii_case("mar") || word.eq_ignore_ascii_case("march") {
        Some(3)
    } else if word.eq_ignore_ascii_case("apr") || word.eq_ignore_ascii_case("april") {
        Some(4)
    } else if word.eq_ignore_ascii_case("may") {
        Some(5)
    } else if word.eq_ignore_ascii_case("jun") || word.eq_ignore_ascii_case("june") {
        Some(6)
    } else if word.eq_ignore_ascii_case("jul") || word.eq_ignore_ascii_case("july") {
        Some(7)
    } else if word.eq_ignore_ascii_case("aug") || word.eq_ignore_ascii_case("august") {
        Some(8)
    } else if word.eq_ignore_ascii_case("sep")
        || word.eq_ignore_ascii_case("sept")
        || word.eq_ignore_ascii_case("september")
    {
        Some(9)
    } else if word.eq_ignore_ascii_case("oct") || word.eq_ignore_ascii_case("october") {
        Some(10)
    } else if word.eq_ignore_ascii_case("nov") || word.eq_ignore_ascii_case("november") {
        Some(11)
    } else if word.eq_ignore_ascii_case("dec") || word.eq_ignore_ascii_case("december") {
        Some(12)
    } else {
        None
    }
}

/// Returns 0 for hour, 1 for minute, or 2 for second unit words.
pub fn lookup_hms(word: &str) -> Option<u8> {
    if word.eq_ignore_ascii_case("h")
        || word.eq_ignore_ascii_case("hour")
        || word.eq_ignore_ascii_case("hours")
    {
        Some(0)
    } else if word.eq_ignore_ascii_case("m")
        || word.eq_ignore_ascii_case("minute")
        || word.eq_ignore_ascii_case("minutes")
    {
        Some(1)
    } else if word.eq_ignore_ascii_case("s")
        || word.eq_ignore_ascii_case("second")
        || word.eq_ignore_ascii_case("seconds")
    {
        Some(2)
    } else {
        None
    }
}

/// Returns 0 for AM or 1 for PM tokens.
pub fn lookup_ampm(word: &str) -> Option<u8> {
    if word.eq_ignore_ascii_case("am") || word.eq_ignore_ascii_case("a") {
        Some(0)
    } else if word.eq_ignore_ascii_case("pm") || word.eq_ignore_ascii_case("p") {
        Some(1)
    } else {
        None
    }
}

/// Returns whether `word` is a UTC zone name (case-insensitive).
pub fn is_utczone(word: &str) -> bool {
    word.eq_ignore_ascii_case("utc")
        || word.eq_ignore_ascii_case("gmt")
        || word.eq_ignore_ascii_case("z")
}

/// Returns whether `word` matches an exact entry of `parserinfo.UTCZONE`.
pub fn is_utczone_exact(word: &str) -> bool {
    matches!(word, "UTC" | "GMT" | "Z" | "z")
}

/// Matches `parserinfo.tzoffset` when `TZOFFSET` is empty (case-sensitive check against `_utczone`).
pub fn info_tzoffset(word: &str) -> Option<i64> {
    matches!(word, "utc" | "gmt" | "z").then_some(0)
}

/// Returns whether `word` is in `parserinfo.PERTAIN`.
pub fn is_pertain(word: &str) -> bool {
    word.eq_ignore_ascii_case("of")
}

/// Returns whether Python's `float()` accepts this alphabetic word.
pub fn is_float_word(word: &str) -> bool {
    word.eq_ignore_ascii_case("inf")
        || word.eq_ignore_ascii_case("infinity")
        || word.eq_ignore_ascii_case("nan")
}

#[cfg(test)]
mod tests {
    use super::{
        info_tzoffset, is_float_word, is_jump, is_pertain, is_utczone, is_utczone_exact,
        lookup_ampm, lookup_hms, lookup_month, lookup_weekday,
    };

    #[test]
    fn lookups_match_defaults() {
        assert!(is_jump(" "));
        assert!(is_jump("TH"));
        assert!(is_jump("and"));
        assert!(!is_jump("foo"));
        assert_eq!(lookup_weekday("Thu"), Some(3));
        assert_eq!(lookup_month("Sept"), Some(9));
        assert_eq!(lookup_hms("HOURS"), Some(0));
        assert_eq!(lookup_ampm("PM"), Some(1));
        assert!(is_utczone("gmt"));
        assert!(is_utczone_exact("z"));
        assert!(!is_utczone_exact("gmt"));
        assert_eq!(info_tzoffset("z"), Some(0));
        assert_eq!(info_tzoffset("Z"), None);
        assert!(is_pertain("OF"));
        assert!(is_float_word("Infinity"));
        assert!(is_float_word("NaN"));
    }
}
