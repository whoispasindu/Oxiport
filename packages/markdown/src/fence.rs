//! Fenced blocks of code.

use std::collections::HashSet;

use crate::chars::is_word;
use crate::doc::Doc;
use crate::serialize::escape_attribute;
use crate::steps::{read_attributes, sanitize};
use crate::text::{Decline, after, line_end, part, run_of};

/// Options that do not stay text.
const CONVERTED: [&str; 5] = [
    "hl_lines",
    "linenums",
    "guess_lang",
    "noclasses",
    "use_pygments",
];

/// The options of the extension.
#[derive(Clone, Debug, Default)]
pub struct FenceSettings {
    pub prefix: String,
    pub has_attributes: bool,
    /// Whether every block goes to the highlighter.
    pub is_highlighted: bool,
}

/// What stands behind the opening fence.
#[derive(Clone, Copy, Debug)]
pub enum Info<'t> {
    Attributes(&'t str),
    Words {
        language: &'t str,
        lines: Option<&'t str>,
    },
}

/// Makes the HTML for code.
pub type Highlighter<'a> = &'a dyn Fn(&Info<'_>, &str) -> Result<String, Decline>;

/// `FencedBlockPreprocessor`.
pub fn fences(
    doc: &mut Doc,
    text: String,
    settings: &FenceSettings,
    highlighter: Highlighter<'_>,
) -> Result<String, Decline> {
    if !text.contains("```") && !text.contains("~~~") {
        return Ok(text);
    }
    let mut output = String::with_capacity(text.len());
    let mut unclosed = HashSet::new();
    let (mut last, mut at) = (0, 0);
    while at < text.len() {
        let end = line_end(&text, at);
        let Some(fence) = opening(part(&text, at..end)).filter(|fence| !unclosed.contains(fence))
        else {
            at = end + 1;
            continue;
        };
        let info = read_info(part(&text, at + fence.len()..end))?;
        let Some(info) = info.filter(|_| end < text.len()) else {
            at = end + 1;
            continue;
        };
        let Some((code_end, block_end)) = closing(&text, end + 1, fence) else {
            unclosed.insert(fence);
            at = end + 1;
            continue;
        };
        if matches!(info, Info::Attributes(list) if !read_attributes(list).1.is_empty()) {
            at = end + 1;
            continue;
        }
        let code = part(&text, end + 1..code_end);
        let html = if settings.is_highlighted {
            highlighter(&info, code)?
        } else {
            write(&info, code, settings)?
        };
        output += part(&text, last..at);
        output.push('\n');
        output += &doc.stash.store(html);
        output.push('\n');
        last = block_end;
        at = block_end + 1;
    }
    output += after(&text, last);
    Ok(output)
}

/// The fence that a line starts with.
fn opening(line: &str) -> Option<&str> {
    let letter = line
        .bytes()
        .next()
        .filter(|letter| matches!(letter, b'`' | b'~'))?;
    let length = run_of(line, 0, letter);
    (length >= 3).then(|| part(line, 0..length))
}

/// Where the code ends, and where the closing fence does.
fn closing(text: &str, start: usize, fence: &str) -> Option<(usize, usize)> {
    let mut at = start;
    while at <= text.len() {
        let end = line_end(text, at);
        if part(text, at..end).trim_end_matches(' ') == fence {
            return Some((at, end));
        }
        at = end + 1;
    }
    None
}

/// Reads what is behind the opening fence, if it is right.
fn read_info(line: &str) -> Result<Option<Info<'_>>, Decline> {
    let line = line.trim_start_matches(' ');
    if let Some(list) = line
        .strip_prefix('{')
        .and_then(|list| list.strip_suffix('}'))
    {
        return Ok(Some(if list.is_empty() {
            Info::Words {
                language: "",
                lines: None,
            }
        } else {
            Info::Attributes(list)
        }));
    }
    let name = line.strip_prefix('.').unwrap_or(line);
    let is_name = |letter: char| is_word(letter) || matches!(letter, '#' | '.' | '+' | '-');
    let end = name.find(|letter| !is_name(letter)).unwrap_or(name.len());
    let (mut language, mut rest) = (part(name, 0..end), after(name, end).trim_start_matches(' '));
    if rest.starts_with('=') && after(name, end).starts_with('=') {
        let Some(shorter) = language.strip_suffix("hl_lines") else {
            return Ok(None);
        };
        (language, rest) = (shorter, after(name, shorter.len()));
    }
    if rest.is_empty() {
        return Ok(Some(Info::Words {
            language,
            lines: None,
        }));
    }
    let Some(lines) = rest.strip_prefix("hl_lines=") else {
        return Ok(None);
    };
    let Some(quote) = lines
        .chars()
        .next()
        .filter(|letter| matches!(letter, '"' | '\''))
    else {
        return Ok(None);
    };
    let lines = after(lines, 1)
        .trim_end_matches(' ')
        .strip_suffix(quote)
        .ok_or(Decline)?;
    Ok(Some(Info::Words {
        language,
        lines: Some(lines),
    }))
}

/// The HTML for code that is not highlighted.
fn write(info: &Info<'_>, code: &str, settings: &FenceSettings) -> Result<String, Decline> {
    let (mut language, mut id, mut classes, mut options) = ("", "", Vec::new(), Vec::new());
    match *info {
        Info::Words {
            lines: Some(lines), ..
        } if settings.has_attributes && !lines.is_empty() => return Err(Decline),
        Info::Words { language: name, .. } => language = name,
        Info::Attributes(list) => {
            for (name, value) in read_attributes(list).0 {
                match (name, value.unwrap_or(name)) {
                    ("id", value) => id = value,
                    (".", value) => classes.push(value),
                    option => options.push(option),
                }
            }
        }
    }
    if !classes.is_empty() {
        language = classes.remove(0);
    }
    let mut html = String::with_capacity(code.len() + 64);
    let attribute = |name: &str, value: &str| format!(" {name}=\"{}\"", escape_attribute(value));
    html += "<pre";
    if !id.is_empty() {
        html += &attribute("id", id);
    }
    if !classes.is_empty() {
        html += &attribute("class", &classes.join(" "));
    }
    html += "><code";
    if !language.is_empty() {
        html += &format!(
            " class=\"{}{}\"",
            settings.prefix,
            escape_attribute(language)
        );
    }
    if settings.has_attributes {
        check(&options)?;
        for (name, value) in options {
            html += &attribute(&sanitize(name), value);
        }
    }
    html.push('>');
    html += &crate::text::escape_code(code).replace('"', "&quot;");
    html += "</code></pre>";
    Ok(html)
}

/// Options that are changed or given twice are left to the original.
fn check(options: &[(&str, &str)]) -> Result<(), Decline> {
    let names: HashSet<_> = options.iter().map(|(name, _)| name).collect();
    let is_plain =
        names.len() == options.len() && !CONVERTED.iter().any(|name| names.contains(name));
    if is_plain { Ok(()) } else { Err(Decline) }
}
