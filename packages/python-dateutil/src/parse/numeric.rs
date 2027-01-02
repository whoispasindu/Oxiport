//! Numeric token handling matching `parser._parse_numeric_token` and its helpers.

use crate::parse::engine::adjust_ampm;
use crate::parse::lex::{NumToken, classify_num, parse_digits_u64, parse_ms};
use crate::parse::parsed::Parsed;
use crate::parse::words::{is_jump, lookup_ampm, lookup_hms, lookup_month};
use crate::parse::ymd::{Label, Ymd};

fn find_hms_idx(idx: usize, tokens: &[String], allow_jump: bool) -> Option<usize> {
    let len = tokens.len();
    if tokens.get(idx + 1).is_some_and(|t| lookup_hms(t).is_some()) {
        Some(idx + 1)
    } else if allow_jump
        && tokens.get(idx + 1).is_some_and(|t| t == " ")
        && tokens.get(idx + 2).is_some_and(|t| lookup_hms(t).is_some())
    {
        Some(idx + 2)
    } else if idx > 0 && tokens.get(idx - 1).is_some_and(|t| lookup_hms(t).is_some()) {
        Some(idx - 1)
    } else if idx > 1
        && idx + 1 == len
        && tokens.get(idx - 1).is_some_and(|t| t == " ")
        && tokens.get(idx - 2).is_some_and(|t| lookup_hms(t).is_some())
    {
        Some(idx - 2)
    } else {
        None
    }
}

fn assign_hms(res: &mut Parsed, repr: &str, num: NumToken, hms: u8) -> Option<()> {
    match hms {
        0 => {
            if num.has_nonzero_frac {
                return None;
            }
            res.hour = Some(i64::try_from(num.int_part).ok()?);
        }
        1 => {
            if num.has_nonzero_frac {
                return None;
            }
            res.minute = Some(i64::try_from(num.int_part).ok()?);
            res.second = None;
        }
        2 => {
            let (sec, us) = parse_ms(repr)?;
            res.second = Some(sec);
            res.microsecond = Some(us);
        }
        _ => {}
    }
    Some(())
}

fn parse_compact(s: &str, ymd: &mut Ymd, res: &mut Parsed) -> Option<()> {
    let len = s.len();
    if len == 6 || (len > 6 && s.find('.') == Some(6)) {
        if ymd.is_empty() && !s.contains('.') {
            ymd.append_str(s.get(0..2)?, None)?;
            ymd.append_str(s.get(2..4)?, None)?;
            ymd.append_str(s.get(4..)?, None)?;
        } else {
            res.hour = Some(i64::try_from(parse_digits_u64(s.get(0..2)?)?).ok()?);
            res.minute = Some(i64::try_from(parse_digits_u64(s.get(2..4)?)?).ok()?);
            let (sec, us) = parse_ms(s.get(4..)?)?;
            res.second = Some(sec);
            res.microsecond = Some(us);
        }
        return Some(());
    }
    ymd.append_str(s.get(0..4)?, Some(Label::Year))?;
    ymd.append_str(s.get(4..6)?, None)?;
    ymd.append_str(s.get(6..8)?, None)?;
    if len > 8 {
        res.hour = Some(i64::try_from(parse_digits_u64(s.get(8..10)?)?).ok()?);
        res.minute = Some(i64::try_from(parse_digits_u64(s.get(10..12)?)?).ok()?);
        if len > 12 {
            res.second = Some(i64::try_from(parse_digits_u64(s.get(12..)?)?).ok()?);
        }
    }
    Some(())
}

fn parse_sep_date(tokens: &[String], mut idx: usize, ymd: &mut Ymd) -> Option<usize> {
    let sep = tokens.get(idx + 1)?.as_str();
    ymd.append_str(tokens.get(idx)?, None)?;
    if let Some(t2) = tokens.get(idx + 2)
        && !is_jump(t2)
    {
        if !t2.is_empty() && t2.bytes().all(|b| b.is_ascii_digit()) {
            ymd.append_str(t2, None)?;
        } else {
            ymd.append_int(i64::from(lookup_month(t2)?), Some(Label::Month))?;
        }
        if tokens.get(idx + 3).is_some_and(|t| t == sep) {
            let t4 = tokens.get(idx + 4)?;
            if let Some(m) = lookup_month(t4) {
                ymd.append_int(i64::from(m), Some(Label::Month))?;
            } else {
                ymd.append_str(t4, None)?;
            }
            idx += 2;
        }
        idx += 1;
    }
    Some(idx + 1)
}

fn parse_colon_time(
    tokens: &[String],
    mut idx: usize,
    num: NumToken,
    res: &mut Parsed,
) -> Option<usize> {
    res.hour = Some(i64::try_from(num.int_part).ok()?);
    let m_tok = match classify_num(tokens.get(idx + 2)?)? {
        Ok(n) if !n.has_nonzero_frac => n,
        _ => return None,
    };
    res.minute = Some(i64::try_from(m_tok.int_part).ok()?);
    res.second = None;
    if tokens.get(idx + 3).is_some_and(|t| t == ":") && idx + 4 < tokens.len() {
        let (sec, us) = parse_ms(tokens.get(idx + 4)?)?;
        res.second = Some(sec);
        res.microsecond = Some(us);
        idx += 2;
    }
    Some(idx + 2)
}

fn parse_jump_or_tail(
    tokens: &[String],
    mut idx: usize,
    num: NumToken,
    ymd: &mut Ymd,
    res: &mut Parsed,
    fuzzy: bool,
) -> Option<usize> {
    if tokens.get(idx + 1).is_none_or(|t| is_jump(t)) {
        if let Some(ampm) = tokens.get(idx + 2).and_then(|t| lookup_ampm(t)) {
            res.hour = Some(adjust_ampm(i64::try_from(num.int_part).ok()?, ampm));
            idx += 1;
        } else {
            ymd.append_num(num)?;
        }
        Some(idx + 1)
    } else if let Some(ampm) = tokens.get(idx + 1).and_then(|t| lookup_ampm(t))
        && num.int_part < 24
    {
        res.hour = Some(adjust_ampm(i64::try_from(num.int_part).ok()?, ampm));
        Some(idx + 1)
    } else if ymd.could_be_day(num)? {
        ymd.append_num(num)?;
        Some(idx)
    } else if fuzzy {
        Some(idx)
    } else {
        None
    }
}

/// Parses one numeric token and advances `idx`, matching `_parse_numeric_token`.
pub fn parse_numeric_token(
    tokens: &[String],
    idx: usize,
    num: NumToken,
    ymd: &mut Ymd,
    res: &mut Parsed,
    fuzzy: bool,
) -> Option<usize> {
    let s = tokens.get(idx)?.as_str();
    let len_li = s.len();
    if ymd.len() == 3
        && (len_li == 2 || len_li == 4)
        && res.hour.is_none()
        && tokens
            .get(idx + 1)
            .is_none_or(|next| next != ":" && lookup_hms(next).is_none())
    {
        res.hour = Some(i64::try_from(parse_digits_u64(s.get(0..2)?)?).ok()?);
        if len_li == 4 {
            res.minute = Some(i64::try_from(parse_digits_u64(s.get(2..)?)?).ok()?);
        }
        return Some(idx);
    }
    if len_li == 6 || (len_li > 6 && s.find('.') == Some(6)) || matches!(len_li, 8 | 12 | 14) {
        parse_compact(s, ymd, res)?;
        return Some(idx);
    }
    if let Some(hms_idx) = find_hms_idx(idx, tokens, true) {
        let (new_idx, hms) = if hms_idx > idx {
            (hms_idx, lookup_hms(tokens.get(hms_idx)?)?)
        } else {
            (idx, lookup_hms(tokens.get(hms_idx)?)? + 1)
        };
        assign_hms(res, s, num, hms)?;
        return Some(new_idx);
    }
    if idx + 2 < tokens.len() && tokens.get(idx + 1).is_some_and(|t| t == ":") {
        return parse_colon_time(tokens, idx, num, res);
    }
    if tokens
        .get(idx + 1)
        .is_some_and(|t| matches!(t.as_str(), "-" | "/" | "."))
    {
        return parse_sep_date(tokens, idx, ymd);
    }
    parse_jump_or_tail(tokens, idx, num, ymd, res, fuzzy)
}
