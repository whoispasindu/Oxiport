//! Match the headers that sit outside hunk bodies.

use crate::hunks::{Range, numbers};
use crate::stop::{Found, Stop};

/// The information carried by a header line.
pub enum Header<'a> {
    Git(&'a str, &'a str),
    NewFile(&'a str),
    DeletedFile(&'a str),
    SourceMode(&'a str),
    TargetMode(&'a str),
    IndexMode(&'a str),
    Source(&'a str, Option<&'a str>),
    Target(&'a str, Option<&'a str>),
    Hunk(Range<'a>),
    Marker,
    Empty,
    Binary(&'a str, Option<&'a str>),
    GitBinary,
    Other,
}

pub fn read(line: &str, git: bool) -> Found<Header<'_>> {
    if let Some(text) = line.strip_prefix("diff --git ") {
        if let Some((source, target)) = git_names(text)? {
            return Ok(Header::Git(source, target));
        }
    } else if let Some(text) = line.strip_prefix("--- ") {
        let (name, timestamp) = filename(text);
        return Ok(Header::Source(name, timestamp));
    } else if let Some(text) = line.strip_prefix("+++ ") {
        let (name, timestamp) = filename(text);
        return Ok(Header::Target(name, timestamp));
    } else if let Some(text) = line.strip_prefix("@@ -") {
        if let Some(range) = numbers(text)? {
            return Ok(Header::Hunk(range));
        }
    } else if let Some(mode) = mode(line, "new file mode ")? {
        return Ok(Header::NewFile(mode));
    } else if let Some(mode) = mode(line, "deleted file mode ")? {
        return Ok(Header::DeletedFile(mode));
    } else if git && let Some(header) = git_mode(line)? {
        return Ok(header);
    }
    if line.starts_with("\\ No newline at end of file") {
        return Ok(Header::Marker);
    }
    match line {
        "\n" => Ok(Header::Empty),
        "GIT binary patch\n" => Ok(Header::GitBinary),
        _ => Ok(binary(line)?.unwrap_or(Header::Other)),
    }
}

fn mode<'a>(line: &'a str, prefix: &str) -> Found<Option<&'a str>> {
    let Some(text) = line.strip_prefix(prefix) else {
        return Ok(None);
    };
    let text = text.strip_suffix('\n').unwrap_or(text);
    if !text.is_ascii() {
        return Err(Stop::NotMine);
    }
    Ok((!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())).then_some(text))
}

fn git_mode(line: &str) -> Found<Option<Header<'_>>> {
    if let Some(text) = mode(line, "old mode ")? {
        return Ok(Some(Header::SourceMode(text)));
    }
    if let Some(text) = mode(line, "new mode ")? {
        return Ok(Some(Header::TargetMode(text)));
    }
    let Some((hashes, _)) = line
        .strip_prefix("index ")
        .and_then(|text| text.split_once(' '))
    else {
        return Ok(None);
    };
    let hex = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    };
    if hashes
        .split_once("..")
        .is_some_and(|(a, b)| hex(a) && hex(b))
    {
        let prefix = "index ".len() + hashes.len() + 1;
        if let Some(text) = line.get(prefix..) {
            return Ok(mode(text, "")?.map(Header::IndexMode));
        }
    }
    Ok(None)
}

fn before<'a>(text: &'a str, chars: &[char]) -> &'a str {
    text.split(chars).next().unwrap_or_default()
}

fn filename(text: &str) -> (&str, Option<&str>) {
    let (name, stamp) = match before(text, &['\n']).split_once('\t') {
        Some((name, stamp)) => (name, (!stamp.is_empty()).then_some(stamp)),
        None => (before(text, &['\n']), None),
    };
    (name, stamp)
}

fn prefixed(text: &str) -> Option<(&str, &str)> {
    let source = text.strip_prefix('"').unwrap_or(text).strip_prefix("a/")?;
    let minimum = text.len() - source.len();
    for (at, _) in text.rmatch_indices(' ') {
        if at <= minimum {
            break;
        }
        let target = text.get(at + 1..)?;
        if target
            .strip_prefix('"')
            .unwrap_or(target)
            .strip_prefix("b/")
            .is_some_and(|name| !name.is_empty())
        {
            return Some((text.get(..at)?, target));
        }
    }
    None
}

fn uri(text: &str) -> Found<Option<(&str, &str)>> {
    let Some(first) = text.find("://") else {
        return Ok(None);
    };
    if text.contains('\t') {
        return Err(Stop::NotMine);
    }
    let text_head = text
        .strip_suffix(text.chars().next_back().unwrap_or_default())
        .unwrap_or(text);
    let Some(last) = text_head.rfind("://") else {
        return Ok(None);
    };
    let Some((source, target_head)) = text.get(..last).and_then(|head| head.rsplit_once(' '))
    else {
        return Ok(None);
    };
    if source.len() <= first + 3 {
        return Ok(None);
    }
    let start = last - target_head.len();
    Ok(text.get(start..).map(|target| (source, target)))
}

fn git_names(text: &str) -> Found<Option<(&str, &str)>> {
    let head = before(text, &['\n']);
    let names = before(head, &['\t']);
    if let Some(pair) = prefixed(names) {
        return Ok(Some(pair));
    }
    if let Some(pair) = uri(head)? {
        return Ok(Some(pair));
    }
    for (at, _) in names.rmatch_indices(' ') {
        if at != 0 && at + 1 < names.len() {
            return Ok(names.get(..at).zip(names.get(at + 1..)));
        }
    }
    Ok(None)
}

fn ending(text: &str) -> Option<usize> {
    [" differ", " has changed"]
        .into_iter()
        .filter_map(|end| text.find(end))
        .min()
}

fn binary(line: &str) -> Found<Option<Header<'_>>> {
    let Some(text) = line
        .strip_prefix("Binary files ")
        .or_else(|| line.strip_prefix("Binary file "))
    else {
        return Ok(None);
    };
    if text.contains('\t') {
        return Err(Stop::NotMine);
    }
    let Some(head) = text
        .chars()
        .next()
        .and_then(|first| text.get(first.len_utf8()..))
    else {
        return Ok(None);
    };
    let start = text.len() - head.len();
    let Some(end) = ending(head).map(|end| start + end) else {
        return Ok(None);
    };
    if let Some(at) = head
        .find(" and ")
        .map(|at| at + start)
        .filter(|at| *at < end)
        && let Some(target) = text.get(at + " and ".len()..)
        && let Some(first) = target.chars().next()
        && let Some(end) = target.get(first.len_utf8()..).and_then(ending)
        && let Some(target) = target.get(..first.len_utf8() + end)
        && let Some(source) = text.get(..at)
    {
        return Ok(Some(Header::Binary(source, Some(target))));
    }
    Ok(text.get(..end).map(|source| Header::Binary(source, None)))
}
