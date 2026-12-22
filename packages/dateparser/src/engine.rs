//! Orchestration of `DateDataParser.get_date_data`.

use std::collections::HashSet;

use pyo3::prelude::*;

use crate::absolute::{Request, read_absolute};
use crate::assemble::LanguageState;
use crate::chars::{Chars, Text, text_of, with_chars};
use crate::clean::{self, Cleaner};
use crate::daypart::{self, Replaced};
use crate::finder::{Candidate, Finder};
use crate::guard;
use crate::locale::Language;
use crate::options::{self, Field, Options, Order, Parser, Parts, Prefer};
use crate::outcome::{self, Resolved};
use crate::relative;
use crate::resolve::Reading;
use crate::stop::{Step, Stop};
use crate::zones::{self, Zone, Zones};

const MAX_ALTERNATIVES: usize = 16;

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

struct Context<'py> {
    py: Python<'py>,
    parser: &'py Bound<'py, PyAny>,
    settings: &'py Bound<'py, PyAny>,
    options: Options,
    cleaner: &'static Cleaner,
    zones: &'static Zones,
    tried_relative: bool,
}

struct Stripped {
    text: Text,
    zone: Option<usize>,
}

struct Translation {
    replaced: Replaced,
    stripped: Option<Stripped>,
}

struct Found {
    resolved: Resolved,
    state: Py<LanguageState>,
}

enum AltResult {
    Found(Found),
    Missed,
    Exhausted,
}

type Parsed = (Py<PyAny>, &'static str, Parts);

/// Fast-path implementation of `DateDataParser.get_date_data`.
pub fn date_data(
    parser: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    formats: &Bound<'_, PyAny>,
) -> Step<Py<PyAny>> {
    let py = parser.py();
    let settings = outcome::check_parser_call(parser, formats)?;
    let raw = outcome::extract_text(text)?;
    let options = options::read_options(&settings)?;
    guard::check(py)?;
    guard::check_parser(parser)?;
    let cleaner = clean::cleaner()?;
    let zones = zones::zones(py)?;
    let sanitized = with_chars(py, &[&raw], |chars| cleaner.sanitize(chars, &raw))?;
    let (date_text, is_quarter) =
        maybe_replace_quarter(py, &settings, &options, cleaner, sanitized)?;
    let mut ctx = Context {
        py,
        parser,
        settings: &settings,
        options,
        cleaner,
        zones,
        tried_relative: false,
    };
    if let Some(mut found) = parse_text(&mut ctx, &date_text)? {
        if is_quarter {
            found.resolved.period = "quarter";
            found.resolved.parts = Parts::default().with(Field::Year);
        }
        return outcome::build_date_data(py, found.resolved);
    }
    if ctx.options.ignore_surrounding || (!ctx.options.plain_zone && ctx.tried_relative) {
        return Err(Stop::Decline);
    }
    outcome::build_empty_date_data(py)
}

fn maybe_replace_quarter(
    py: Python<'_>,
    settings: &Bound<'_, PyAny>,
    options: &Options,
    cleaner: &Cleaner,
    sanitized: Text,
) -> Step<(Text, bool)> {
    let quarter = with_chars(py, &[&sanitized], |chars| {
        cleaner.quarter(chars, &sanitized)
    })?;
    let Some((year, num)) = quarter else {
        return Ok((sanitized, false));
    };
    let now = match options.base {
        Some(base) => base,
        None => outcome::date_now(py, settings)?,
    };
    let offset = match options.month_of_year {
        Prefer::First => 0,
        Prefer::Last => 2,
        Prefer::Current => now.month.saturating_sub(1) % 3,
    };
    let month = num
        .saturating_mul(3)
        .saturating_sub(2)
        .saturating_add(offset);
    Ok((text_of(&format!("{year}-{month:02}")), true))
}

fn parse_text(ctx: &mut Context<'_>, text: &[char]) -> Step<Option<Found>> {
    if let Some(found) = parse_with_locales(ctx, text)? {
        return Ok(Some(found));
    }
    parse_short_roman(ctx, text)
}

fn parse_short_roman(ctx: &mut Context<'_>, text: &[char]) -> Step<Option<Found>> {
    let hit = with_chars(ctx.py, &[text], |chars| {
        ctx.cleaner.short_roman_year(chars, text)
    })?;
    let Some((start, end, year)) = hit else {
        return Ok(None);
    };
    let prefix = text.get(..start).ok_or(Stop::Decline)?;
    let suffix = text.get(end..).ok_or(Stop::Decline)?;
    let mut rest_text =
        Vec::with_capacity(prefix.len().saturating_add(suffix.len()).saturating_add(1));
    rest_text.extend_from_slice(prefix);
    rest_text.push(' ');
    rest_text.extend_from_slice(suffix);
    let Some(rest) = parse_with_locales(ctx, &rest_text)? else {
        return Ok(None);
    };
    if rest.resolved.parts.with(Field::Year) == rest.resolved.parts {
        return Ok(None);
    }
    let has_month = with_chars(ctx.py, &[&rest_text], |chars| {
        let lang = &rest.state.get().language;
        let Some(translated) = lang.translate(chars, &rest_text, false, 0)? else {
            return Ok(false);
        };
        Ok(has_month_word(chars, &translated))
    })?;
    if !has_month {
        return Ok(None);
    }
    let year_text = text_of(&year.to_string());
    let mut expanded = Vec::with_capacity(
        prefix
            .len()
            .saturating_add(year_text.len())
            .saturating_add(suffix.len()),
    );
    expanded.extend_from_slice(prefix);
    expanded.extend_from_slice(&year_text);
    expanded.extend_from_slice(suffix);
    parse_with_locales(ctx, &expanded)
}

fn has_month_word(chars: &Chars, text: &[char]) -> bool {
    text.split(|&c| chars.is_space(c))
        .any(|word| MONTHS.iter().any(|m| m.chars().eq(word.iter().copied())))
}

fn parse_with_locales(ctx: &mut Context<'_>, text: &[char]) -> Step<Option<Found>> {
    let mut finder = Finder::new(ctx.parser, &ctx.options, text.to_vec())?;
    let mut failed: HashSet<(Text, Order)> = HashSet::new();
    let mut tried: Vec<Candidate> = Vec::new();
    while let Some(cand) = finder.next_candidate()? {
        if let Some(found) = try_candidate(ctx, &cand, text, &mut failed)? {
            return Ok(Some(found));
        }
        tried.push(cand);
    }
    for cand in &tried {
        for alt in 1..MAX_ALTERNATIVES {
            match try_alternative(ctx, cand, text, alt, &mut failed)? {
                AltResult::Found(found) => return Ok(Some(found)),
                AltResult::Exhausted => break,
                AltResult::Missed => {}
            }
        }
    }
    Ok(None)
}

fn try_candidate(
    ctx: &mut Context<'_>,
    cand: &Candidate,
    text: &[char],
    failed: &mut HashSet<(Text, Order)>,
) -> Step<Option<Found>> {
    let order = locale_order(&cand.state.get().language, &ctx.options)?;
    let mut trans: Option<Translation> = None;
    if !failed.is_empty() {
        let t = translate_and_daypart(ctx, cand, text, 0)?.ok_or(Stop::Decline)?;
        if failed.contains(&(t.replaced.text.clone(), order)) {
            return Ok(None);
        }
        trans = Some(t);
    }
    if let Some(found) = run_parsers(ctx, cand, text, order, &mut trans)? {
        return Ok(Some(found));
    }
    if trans.is_none() {
        trans = Some(translate_and_daypart(ctx, cand, text, 0)?.ok_or(Stop::Decline)?);
    }
    if let Some(t) = trans {
        failed.insert((t.replaced.text, order));
    }
    Ok(None)
}

fn try_alternative(
    ctx: &mut Context<'_>,
    cand: &Candidate,
    text: &[char],
    alt: usize,
    failed: &mut HashSet<(Text, Order)>,
) -> Step<AltResult> {
    let Some(t) = translate_and_daypart(ctx, cand, text, alt)? else {
        return Ok(AltResult::Exhausted);
    };
    let order = locale_order(&cand.state.get().language, &ctx.options)?;
    if !failed.is_empty() && failed.contains(&(t.replaced.text.clone(), order)) {
        return Ok(AltResult::Missed);
    }
    let mut trans = Some(t);
    if let Some(found) = run_parsers(ctx, cand, text, order, &mut trans)? {
        return Ok(AltResult::Found(found));
    }
    if let Some(t) = trans {
        failed.insert((t.replaced.text, order));
    }
    Ok(AltResult::Missed)
}

fn locale_order(lang: &Language, options: &Options) -> Step<Order> {
    if options.prefer_locale_order
        && !options.order_is_set
        && let Some(name) = lang.date_order.as_deref()
    {
        return Order::from_name(name).ok_or(Stop::Decline);
    }
    Ok(options.order)
}

fn translate_and_daypart(
    ctx: &Context<'_>,
    cand: &Candidate,
    text: &[char],
    alt: usize,
) -> Step<Option<Translation>> {
    let mut needed = None;
    let mut saved: Option<Text> = None;
    let first = with_chars(ctx.py, &[text], |chars| {
        let lang = &cand.state.get().language;
        let words = match &cand.words {
            Some(words) => words.clone(),
            None => lang.split(chars, text, false)?,
        };
        let Some(translated) = lang.translate_words(chars, words, false, alt)? else {
            return Ok(None);
        };
        let copy = translated.clone();
        let replaced = daypart::replace_part(chars, translated, |part| {
            needed = Some(part);
            Ok(String::new())
        })?;
        if needed.is_some() {
            saved = Some(copy);
        }
        Ok(Some(replaced))
    })?;
    let Some(mut replaced) = first else {
        return Ok(None);
    };
    if let Some(part) = needed {
        let base = saved.ok_or(Stop::Decline)?;
        let time_str = outcome::part_time(ctx.py, ctx.settings, part)?;
        replaced = with_chars(ctx.py, &[&base], |chars| {
            daypart::replace_part(chars, base.clone(), |_| Ok(time_str))
        })?;
    }
    Ok(Some(Translation {
        replaced,
        stripped: None,
    }))
}

fn ensure_stripped<'a>(ctx: &Context<'_>, trans: &'a mut Translation) -> Step<&'a Stripped> {
    if trans.stripped.is_none() {
        let (text, zone) = with_chars(ctx.py, &[&trans.replaced.text], |chars| {
            let no_braces = clean::strip_braces(&trans.replaced.text);
            ctx.zones.pop(chars, &no_braces)
        })?;
        trans.stripped = Some(Stripped { text, zone });
    }
    trans.stripped.as_ref().ok_or(Stop::Decline)
}

fn run_parsers(
    ctx: &mut Context<'_>,
    cand: &Candidate,
    raw: &[char],
    order: Order,
    trans: &mut Option<Translation>,
) -> Step<Option<Found>> {
    let parsers = ctx.options.parsers.clone();
    for kind in parsers {
        let parsed = match kind {
            Parser::Timestamp => try_timestamp(ctx, raw)?,
            Parser::Formats => None,
            Parser::Relative => {
                let t = ensure_translation(ctx, cand, raw, trans)?;
                ctx.tried_relative = true;
                try_relative(ctx, t)?
            }
            Parser::Absolute => {
                let t = ensure_translation(ctx, cand, raw, trans)?;
                try_absolute(ctx, t, order)?
            }
        };
        if let Some((date_obj, mut period, parts)) = parsed {
            let part_of_day = trans.as_ref().and_then(|t| t.replaced.part);
            if part_of_day.is_some()
                && trans.as_ref().is_some_and(|t| t.replaced.sets_time)
                && ctx.options.time_as_period
            {
                period = "part_of_day";
            }
            let locale = cand.state.get().language.shortname.clone();
            return Ok(Some(Found {
                resolved: Resolved {
                    date_obj,
                    period,
                    parts,
                    locale,
                    part_of_day,
                },
                state: cand.state.clone_ref(ctx.py),
            }));
        }
    }
    Ok(None)
}

fn ensure_translation<'a>(
    ctx: &Context<'_>,
    cand: &Candidate,
    raw: &[char],
    trans: &'a mut Option<Translation>,
) -> Step<&'a mut Translation> {
    if trans.is_none() {
        *trans = Some(translate_and_daypart(ctx, cand, raw, 0)?.ok_or(Stop::Decline)?);
    }
    trans.as_mut().ok_or(Stop::Decline)
}

fn try_timestamp(ctx: &Context<'_>, text: &[char]) -> Step<Option<Parsed>> {
    let is_ts = with_chars(ctx.py, &[text], |chars| {
        ctx.cleaner.is_timestamp(chars, text)
    })?;
    if !is_ts {
        return Ok(None);
    }
    let Some(dt) = outcome::timestamp_date(ctx.py, text, ctx.settings)? else {
        return Ok(None);
    };
    let period = if ctx.options.time_as_period {
        "time"
    } else {
        "day"
    };
    let parts = Parts::default()
        .with(Field::Year)
        .with(Field::Month)
        .with(Field::Day)
        .with_time();
    Ok(Some((dt, period, parts)))
}

fn try_relative(ctx: &Context<'_>, trans: &mut Translation) -> Step<Option<Parsed>> {
    let stripped = ensure_stripped(ctx, trans)?;
    let shift = with_chars(ctx.py, &[&stripped.text], |chars| {
        relative::read_shift(chars, &stripped.text, &ctx.options)
    })?;
    let Some(shift) = shift else {
        return Ok(None);
    };
    let zone = lookup_zone(ctx.zones, stripped.zone)?;
    let ptz = outcome::make_tz(ctx.py, zone)?;
    let (now, now_tz) = match outcome::relative_now(ctx.py, ctx.settings, &ptz) {
        Ok(pair) => pair,
        Err(Stop::Raise(err)) if outcome::is_value_or_overflow(ctx.py, &err) => return Ok(None),
        Err(err) => return Err(err),
    };
    let Some(reading) = shift.apply(now, &ctx.options)? else {
        return Ok(None);
    };
    let plain = ctx.options.plain_zone && zone.is_none();
    let dt = match outcome::finish_relative(
        ctx.py,
        reading.moment,
        &now_tz,
        &ptz,
        ctx.settings,
        plain,
    ) {
        Ok(dt) => dt,
        Err(Stop::Raise(err)) if outcome::is_value_or_overflow(ctx.py, &err) => return Ok(None),
        Err(err) => return Err(err),
    };
    Ok(Some((dt, reading.period, reading.parts)))
}

fn try_absolute(ctx: &Context<'_>, trans: &mut Translation, order: Order) -> Step<Option<Parsed>> {
    let blank = with_chars(ctx.py, &[&trans.replaced.text], |chars| {
        Ok(trans.replaced.text.iter().all(|&c| chars.is_space(c)))
    })?;
    if blank {
        return Ok(None);
    }
    let stripped = ensure_stripped(ctx, trans)?;
    if stripped.text.is_empty() {
        return Err(Stop::Decline);
    }
    let zone = lookup_zone(ctx.zones, stripped.zone)?;
    let orders = candidate_orders(order, &ctx.options);
    let mut ptz_cache: Option<Py<PyAny>> = None;
    for cand_order in orders {
        if let Some(parsed) =
            try_absolute_order(ctx, &stripped.text, cand_order, zone, &mut ptz_cache)?
        {
            return Ok(Some(parsed));
        }
    }
    Ok(None)
}

fn lookup_zone(zones: &Zones, index: Option<usize>) -> Step<Option<&Zone>> {
    match index {
        Some(idx) => Ok(Some(zones.zone(idx).ok_or(Stop::Decline)?)),
        None => Ok(None),
    }
}

fn candidate_orders(primary: Order, options: &Options) -> Vec<Order> {
    let mut orders = Vec::with_capacity(3);
    orders.push(primary);
    if !options.order_is_set
        && options.require.contains(&Field::Year)
        && !options.require.contains(&Field::Day)
    {
        for extra in [Order::Myd, Order::Ymd] {
            if !orders.contains(&extra) {
                orders.push(extra);
            }
        }
    }
    orders
}

fn try_absolute_order(
    ctx: &Context<'_>,
    text: &[char],
    order: Order,
    zone: Option<&Zone>,
    ptz_cache: &mut Option<Py<PyAny>>,
) -> Step<Option<Parsed>> {
    let Some(reading) = read_absolute_step(ctx, text, order, zone, ptz_cache)? else {
        return Ok(None);
    };
    if ctx.options.plain_zone && zone.is_none() {
        outcome::check_local_zone(ctx.py)?;
        let dt = outcome::finish_plain(ctx.py, reading.moment)?;
        return Ok(Some((dt, reading.period, reading.parts)));
    }
    let ptz = cached_tz(ctx.py, zone, ptz_cache)?;
    match outcome::finish_absolute(ctx.py, reading.moment, ptz, ctx.settings) {
        Ok(dt) => Ok(Some((dt, reading.period, reading.parts))),
        Err(Stop::Raise(err)) if outcome::is_value_error(ctx.py, &err) => Ok(None),
        Err(err) => Err(err),
    }
}

fn read_absolute_step(
    ctx: &Context<'_>,
    text: &[char],
    order: Order,
    zone: Option<&Zone>,
    ptz_cache: &mut Option<Py<PyAny>>,
) -> Step<Option<Reading>> {
    let mut needs_now = false;
    let base = ctx.options.base;
    let first = with_chars(ctx.py, &[text], |chars| {
        let mut now_fn = || match base {
            Some(m) => Ok(m),
            None => {
                needs_now = true;
                Err(Stop::Decline)
            }
        };
        let req = Request {
            text,
            order,
            options: &ctx.options,
            now: &mut now_fn,
        };
        read_absolute(chars, req)
    });
    match first {
        Ok(reading) => Ok(reading),
        Err(Stop::Decline) if needs_now => {
            let ptz = cached_tz(ctx.py, zone, ptz_cache)?;
            let now = match outcome::absolute_now(ctx.py, ctx.settings, ptz) {
                Ok(m) => m,
                Err(Stop::Raise(err)) if outcome::is_value_error(ctx.py, &err) => return Ok(None),
                Err(err) => return Err(err),
            };
            with_chars(ctx.py, &[text], |chars| {
                let mut now_fn = || Ok(now);
                let req = Request {
                    text,
                    order,
                    options: &ctx.options,
                    now: &mut now_fn,
                };
                read_absolute(chars, req)
            })
        }
        Err(err) => Err(err),
    }
}

fn cached_tz<'a>(
    py: Python<'_>,
    zone: Option<&Zone>,
    cache: &'a mut Option<Py<PyAny>>,
) -> Step<&'a Py<PyAny>> {
    if cache.is_none() {
        *cache = Some(outcome::make_tz(py, zone)?);
    }
    cache.as_ref().ok_or(Stop::Decline)
}
