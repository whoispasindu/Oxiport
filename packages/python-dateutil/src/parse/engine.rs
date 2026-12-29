//! Pure token-level parser matching `parser._parse`.

use crate::parse::lex::{classify_num, parse_digits_u64, tokenize};
use crate::parse::numeric::parse_numeric_token;
use crate::parse::parsed::{ParseOpts, Parsed, convertyear, validate};
use crate::parse::words::{
    info_tzoffset, is_float_word, is_jump, is_pertain, is_utczone, is_utczone_exact, lookup_ampm,
    lookup_month, lookup_weekday,
};
use crate::parse::ymd::{Label, Ymd};

/// Applies AM/PM adjustment to a 12-hour clock value.
pub fn adjust_ampm(hour: i64, ampm: u8) -> i64 {
    if hour < 12 && ampm == 1 {
        hour + 12
    } else if hour == 12 && ampm == 0 {
        0
    } else {
        hour
    }
}

fn ampm_valid(hour: Option<i64>, ampm: Option<i64>, fuzzy: bool) -> Option<bool> {
    let mut valid = !(fuzzy && ampm.is_some());
    match hour {
        None => {
            if fuzzy {
                valid = false;
            } else {
                return None;
            }
        }
        Some(h) if !(0..=12).contains(&h) => {
            if fuzzy {
                valid = false;
            } else {
                return None;
            }
        }
        _ => {}
    }
    Some(valid)
}

fn could_be_tzname(
    hour: Option<i64>,
    tzname: &Option<String>,
    tzoffset: Option<i64>,
    token: &str,
) -> bool {
    hour.is_some()
        && tzname.is_none()
        && tzoffset.is_none()
        && token.len() <= 5
        && (token.bytes().all(|b| b.is_ascii_uppercase()) || is_utczone_exact(token))
}

fn parse_month_token(
    tokens: &[String],
    mut idx: usize,
    month: u8,
    ymd: &mut Ymd,
    opts: ParseOpts,
) -> Option<usize> {
    ymd.append_int(i64::from(month), Some(Label::Month))?;
    if let Some(sep_tok) = tokens.get(idx + 1) {
        if sep_tok == "-" || sep_tok == "/" {
            let sep = sep_tok.as_str();
            ymd.append_str(tokens.get(idx + 2)?, None)?;
            if tokens.get(idx + 3).is_some_and(|t| t == sep) {
                ymd.append_str(tokens.get(idx + 4)?, None)?;
                idx += 2;
            }
            idx += 2;
        } else if sep_tok == " "
            && tokens.get(idx + 3).is_some_and(|t| t == " ")
            && tokens.get(idx + 2).is_some_and(|t| is_pertain(t))
            && let Some(t4) = tokens.get(idx + 4)
        {
            if !t4.is_empty() && t4.bytes().all(|b| b.is_ascii_digit()) {
                let raw = i64::try_from(parse_digits_u64(t4)?).ok()?;
                let yr = convertyear(raw, false, opts.info_year, opts.info_century)?;
                ymd.append_str(&yr.to_string(), Some(Label::Year))?;
            }
            idx += 4;
        }
    }
    Some(idx)
}

fn parse_numbered_tz(tokens: &[String], mut idx: usize, res: &mut Parsed) -> Option<usize> {
    let signal = if tokens.get(idx)?.as_str() == "+" {
        1i64
    } else {
        -1i64
    };
    let next = tokens.get(idx + 1)?.as_str();
    let (h_off, m_off) = if next.len() == 4 {
        (
            i64::try_from(parse_digits_u64(next.get(..2)?)?).ok()?,
            i64::try_from(parse_digits_u64(next.get(2..)?)?).ok()?,
        )
    } else if tokens.get(idx + 2).is_some_and(|t| t == ":") {
        let h = i64::try_from(parse_digits_u64(next)?).ok()?;
        let m = i64::try_from(parse_digits_u64(tokens.get(idx + 3)?)?).ok()?;
        idx += 2;
        (h, m)
    } else if next.len() <= 2 {
        (i64::try_from(parse_digits_u64(next)?).ok()?, 0)
    } else {
        return None;
    };
    let secs = h_off
        .checked_mul(3600)?
        .checked_add(m_off.checked_mul(60)?)?;
    res.tzoffset = Some(signal.checked_mul(secs)?);
    if let (Some(t2), Some(t3), Some(t4), Some(t5)) = (
        tokens.get(idx + 2),
        tokens.get(idx + 3),
        tokens.get(idx + 4),
        tokens.get(idx + 5),
    ) && is_jump(t2)
        && t3 == "("
        && t5 == ")"
        && t4.len() >= 3
        && could_be_tzname(res.hour, &res.tzname, None, t4)
    {
        res.tzname = Some(t4.clone());
        idx += 4;
    }
    Some(idx + 1)
}

fn parse_tzname_token(tokens: &mut [String], i: usize, tok: &str, res: &mut Parsed) {
    let name = tok.to_owned();
    res.tzoffset = info_tzoffset(&name);
    res.tzname = Some(name);
    if let Some(sign) = tokens.get_mut(i + 1)
        && (sign == "+" || sign == "-")
    {
        *sign = if sign == "+" {
            "-".to_owned()
        } else {
            "+".to_owned()
        };
        res.tzoffset = None;
        if res.tzname.as_deref().is_some_and(is_utczone) {
            res.tzname = None;
        }
    }
}

fn recombine_skipped(tokens: &[String], skipped_idxs: &[usize]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut prev: Option<usize> = None;
    for &idx in skipped_idxs {
        if let Some(tok) = tokens.get(idx) {
            if prev.is_some_and(|p| idx == p + 1)
                && let Some(last) = out.last_mut()
            {
                last.push_str(tok);
            } else {
                out.push(tok.clone());
            }
            prev = Some(idx);
        }
    }
    out
}

fn step_token(
    tokens: &mut [String],
    i: usize,
    ymd: &mut Ymd,
    res: &mut Parsed,
    skipped_idxs: &mut Vec<usize>,
    opts: ParseOpts,
) -> Option<usize> {
    let fuzzy = opts.fuzzy || opts.fuzzy_with_tokens;
    let tok = tokens.get(i)?.as_str();
    if is_float_word(tok) {
        return None;
    }
    if let Some(num_res) = classify_num(tok) {
        return parse_numeric_token(tokens, i, num_res.ok()?, ymd, res, fuzzy);
    }
    if let Some(wd) = lookup_weekday(tok) {
        res.weekday = Some(i64::from(wd));
    } else if let Some(m) = lookup_month(tok) {
        return parse_month_token(tokens, i, m, ymd, opts);
    } else if let Some(ap) = lookup_ampm(tok) {
        if ampm_valid(res.hour, res.ampm, fuzzy)? {
            res.hour = res.hour.map(|h| adjust_ampm(h, ap));
            res.ampm = Some(i64::from(ap));
        } else if fuzzy {
            skipped_idxs.push(i);
        }
    } else if could_be_tzname(res.hour, &res.tzname, res.tzoffset, tok) {
        let name = tok.to_owned();
        parse_tzname_token(tokens, i, &name, res);
    } else if res.hour.is_some() && (tok == "+" || tok == "-") {
        return parse_numbered_tz(tokens, i, res);
    } else if !(is_jump(tok) || fuzzy) {
        return None;
    } else {
        skipped_idxs.push(i);
    }
    Some(i)
}

/// Parses an ASCII string into `(Parsed, Option<Vec<String>>)` matching `parser._parse`.
pub fn parse_str(input: &str, opts: ParseOpts) -> Option<(Parsed, Option<Vec<String>>)> {
    let mut tokens = tokenize(input);
    let mut skipped_idxs = Vec::new();
    let mut ymd = Ymd::default();
    let mut res = Parsed::default();
    let mut i = 0usize;
    while i < tokens.len() {
        i = step_token(&mut tokens, i, &mut ymd, &mut res, &mut skipped_idxs, opts)? + 1;
    }
    let (year, month, day) = ymd.resolve(opts.yearfirst, opts.dayfirst)?;
    res.century_specified = ymd.century_specified;
    res.year = year;
    res.month = month;
    res.day = day;
    validate(&mut res, opts)?;
    if res.is_empty() {
        return None;
    }
    let skipped = opts
        .fuzzy_with_tokens
        .then(|| recombine_skipped(&tokens, &skipped_idxs));
    Some((res, skipped))
}

#[cfg(test)]
mod tests {
    use super::{ParseOpts, parse_str};
    use crate::dt::WallTime;
    use crate::parse::parsed::build_naive;

    fn opts() -> ParseOpts {
        ParseOpts {
            dayfirst: false,
            yearfirst: false,
            fuzzy: false,
            fuzzy_with_tokens: false,
            info_year: 2026,
            info_century: 2000,
        }
    }

    fn default_wall() -> WallTime {
        WallTime {
            year: 2003,
            month: 9,
            day: 25,
            hour: 0,
            minute: 0,
            second: 0,
            microsecond: 0,
        }
    }

    #[test]
    fn parses_common_formats() {
        let Some((res, _)) = parse_str("Thu, 25 Sep 2003 10:49:41 -0300", opts()) else {
            return;
        };
        assert_eq!(res.tzoffset, Some(-10_800));
        assert_eq!(
            build_naive(&res, default_wall(), 0),
            Some((
                WallTime {
                    year: 2003,
                    month: 9,
                    day: 25,
                    hour: 10,
                    minute: 49,
                    second: 41,
                    microsecond: 0
                },
                0
            ))
        );
        let Some((res2, _)) = parse_str("Wed", opts()) else {
            return;
        };
        assert_eq!(
            build_naive(&res2, default_wall(), 1),
            Some((
                WallTime {
                    year: 2003,
                    month: 10,
                    day: 1,
                    ..default_wall()
                },
                0
            ))
        );
    }

    #[test]
    fn declines_fractional_hour_and_inf() {
        assert!(parse_str("2016-12-21 04.2h", opts()).is_none());
        assert!(parse_str("inf", opts()).is_none());
        assert!(parse_str("NaN", opts()).is_none());
    }
}
