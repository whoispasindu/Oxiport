//! Text splitting for `CharacterTextSplitter` and `RecursiveCharacterTextSplitter`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyString};

use crate::length::{AnyMeasure, CharMeasure, LengthKind, Lengths};
use crate::merge::{LONG, MergeConfig, finish_chunks, merge_splits};
use crate::pattern::{LiteralRunner, PyRunner, Runner, is_literal, is_lookaround, split_regex};
use crate::pieces::{Keep, split_literal};
use crate::stop::{Found, Stop, Watch};
use crate::text;

const MAX_DEPTH: usize = 200;

/// Shared references needed by text splitting functions.
pub struct SplitContext<'a, 'py> {
    pub lengths: &'a Lengths,
    pub logger: &'a Bound<'py, PyAny>,
    pub re_search: &'a Bound<'py, PyAny>,
    pub split_fn: &'a Bound<'py, PyAny>,
}

#[derive(Clone, Copy)]
struct SplitConfig {
    keep: Keep,
    is_regex: bool,
    merge: MergeConfig,
}

fn read_bool_attr(me: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> Found<bool> {
    let Ok(value) = me.getattr(name) else {
        return Err(Stop::NotMine);
    };
    Ok(value
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true())
}

fn read_keep<'py>(me: &Bound<'py, PyAny>) -> Found<(Keep, Bound<'py, PyAny>)> {
    let Ok(keep_py) = me.getattr(pyo3::intern!(me.py(), "_keep_separator")) else {
        return Err(Stop::NotMine);
    };
    Ok((Keep::from_py(&keep_py)?, keep_py))
}

struct OnceOpts<'a, 'py> {
    split_fn: &'a Bound<'py, PyAny>,
    sep: &'a str,
    merge_sep: &'a str,
    is_regex: bool,
    keep: Keep,
    keep_py: &'a Bound<'py, PyAny>,
    config: MergeConfig,
}

/// Implements `CharacterTextSplitter.split_text`.
pub fn split_once<'py>(
    ctx: &SplitContext<'_, 'py>,
    me: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = me.py();
    let text_str = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let Ok(sep_obj) = me.getattr(pyo3::intern!(py, "_separator")) else {
        return Err(Stop::NotMine);
    };
    let sep = sep_obj
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)?;
    let is_regex = read_bool_attr(me, pyo3::intern!(py, "_is_separator_regex"))?;
    let (keep, keep_py) = read_keep(me)?;
    let config = MergeConfig::from_py(me)?;
    let kind = ctx.lengths.classify(me)?;
    let merge_sep = if keep.is_kept() || is_lookaround(&sep, is_regex) {
        ""
    } else {
        sep.as_ref()
    };
    let opts = OnceOpts {
        split_fn: ctx.split_fn,
        sep: &sep,
        merge_sep,
        is_regex,
        keep,
        keep_py: &keep_py,
        config,
    };
    let (result, warnings) = run_split_once(&opts, text_str, kind)?;
    finish_chunks(py, ctx.logger, config.chunk_size, &warnings, result)
}

fn run_split_once(
    opts: &OnceOpts<'_, '_>,
    text_str: &Bound<'_, PyString>,
    kind: LengthKind<'_>,
) -> Found<(Found<Vec<String>>, Vec<i64>)> {
    let py = text_str.py();
    if is_literal(opts.sep, opts.is_regex)
        && matches!(kind, LengthKind::BuiltinLen)
        && text_str.len()? >= LONG
    {
        let text_owned = text::read_owned(text_str)?;
        let sep_owned = opts.sep.to_owned();
        let merge_owned = opts.merge_sep.to_owned();
        let (keep, config) = (opts.keep, opts.config);
        return Ok(py.detach(move || {
            let (mut watch, mut warnings) = (Watch::default(), Vec::new());
            let res = split_literal(&text_owned, &sep_owned, keep, &mut watch).and_then(|parts| {
                let mut measurer = CharMeasure { watch };
                merge_splits(parts, &merge_owned, config, &mut measurer, &mut warnings)
            });
            (res, warnings)
        }));
    }
    let text_cow = text::read(text_str)?;
    let (mut warnings, mut measurer) = (Vec::new(), AnyMeasure::from_kind(kind));
    let pieces = if is_literal(opts.sep, opts.is_regex) {
        split_literal(&text_cow, opts.sep, opts.keep, measurer.watch_mut())
    } else {
        split_regex(opts.split_fn, &text_cow, opts.sep, opts.keep_py)
    };
    let res = pieces.and_then(|parts| {
        merge_splits(
            parts,
            opts.merge_sep,
            opts.config,
            &mut measurer,
            &mut warnings,
        )
    });
    Ok((res, warnings))
}

fn read_separators(separators: &Bound<'_, PyAny>) -> Found<Vec<String>> {
    let sep_list = separators
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    if sep_list.is_empty() {
        return Err(Stop::NotMine);
    }
    let mut seps = Vec::with_capacity(sep_list.len());
    for item in sep_list.iter() {
        let s = item.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
        seps.push(s.to_cow().map_err(|_| Stop::NotMine)?.into_owned());
    }
    Ok(seps)
}

/// Implements `RecursiveCharacterTextSplitter._split_text`.
pub fn split<'py>(
    ctx: &SplitContext<'_, 'py>,
    me: &Bound<'py, PyAny>,
    text: &Bound<'py, PyAny>,
    separators: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyList>> {
    let py = me.py();
    let text_str = text.cast_exact::<PyString>().map_err(|_| Stop::NotMine)?;
    let seps = read_separators(separators)?;
    let is_regex = read_bool_attr(me, pyo3::intern!(py, "_is_separator_regex"))?;
    let (keep, keep_py) = read_keep(me)?;
    let merge = MergeConfig::from_py(me)?;
    let cfg = SplitConfig {
        keep,
        is_regex,
        merge,
    };
    let kind = ctx.lengths.classify(me)?;
    let (result, warnings) = run_split(ctx, text_str, seps, &keep_py, cfg, kind)?;
    finish_chunks(py, ctx.logger, merge.chunk_size, &warnings, result)
}

fn run_split(
    ctx: &SplitContext<'_, '_>,
    text_str: &Bound<'_, PyString>,
    seps: Vec<String>,
    keep_py: &Bound<'_, PyAny>,
    cfg: SplitConfig,
    kind: LengthKind<'_>,
) -> Found<(Found<Vec<String>>, Vec<i64>)> {
    let py = text_str.py();
    let all_literal = seps.iter().all(|s| is_literal(s, cfg.is_regex));
    if all_literal && matches!(kind, LengthKind::BuiltinLen) && text_str.len()? >= LONG {
        let text_owned = text::read_owned(text_str)?;
        return Ok(py.detach(move || {
            let (mut runner, mut warnings) = (LiteralRunner::default(), Vec::new());
            let res = split_recursive(&text_owned, &seps, cfg, 0, &mut runner, &mut warnings);
            (res, warnings)
        }));
    }
    let text_cow = text::read(text_str)?;
    let mut runner = PyRunner {
        measure: AnyMeasure::from_kind(kind),
        is_regex: cfg.is_regex,
        re_search: ctx.re_search,
        split_fn: ctx.split_fn,
        keep_py,
    };
    let mut warnings = Vec::new();
    let res = split_recursive(&text_cow, &seps, cfg, 0, &mut runner, &mut warnings);
    Ok((res, warnings))
}

fn pick_separator<'a, R: Runner>(
    text: &str,
    separators: &'a [String],
    runner: &mut R,
) -> Found<(&'a str, &'a [String])> {
    let Some(last) = separators.last() else {
        return Err(Stop::NotMine);
    };
    for (index, candidate) in separators.iter().enumerate() {
        if candidate.is_empty() {
            return Ok(("", &[]));
        }
        if runner.search(candidate, text)? {
            return Ok((
                candidate.as_str(),
                separators.get(index + 1..).unwrap_or(&[]),
            ));
        }
    }
    Ok((last.as_str(), &[]))
}

fn split_recursive<R: Runner>(
    text: &str,
    separators: &[String],
    cfg: SplitConfig,
    depth: usize,
    runner: &mut R,
    warnings: &mut Vec<i64>,
) -> Found<Vec<String>> {
    if depth > MAX_DEPTH {
        return Err(Stop::NotMine);
    }
    runner.step()?;
    let (separator, new_seps) = pick_separator(text, separators, runner)?;
    let splits = runner.split_by(text, separator, cfg.keep)?;
    let merge_sep = if cfg.keep.is_kept() { "" } else { separator };
    let (mut final_chunks, mut good_splits) = (Vec::new(), Vec::new());
    for mut piece in splits {
        runner.step()?;
        let len = runner.measure(&piece.text)?;
        if len < cfg.merge.chunk_size {
            piece.length = Some(len);
            good_splits.push(piece);
            continue;
        }
        if !good_splits.is_empty() {
            let taken = std::mem::take(&mut good_splits);
            final_chunks.extend(merge_splits(taken, merge_sep, cfg.merge, runner, warnings)?);
        }
        if new_seps.is_empty() {
            final_chunks.push(piece.text.into_owned());
        } else {
            let sub = split_recursive(&piece.text, new_seps, cfg, depth + 1, runner, warnings)?;
            final_chunks.extend(sub);
        }
    }
    if !good_splits.is_empty() {
        final_chunks.extend(merge_splits(
            good_splits,
            merge_sep,
            cfg.merge,
            runner,
            warnings,
        )?);
    }
    Ok(final_chunks)
}
