//! Linear-time extraction of the RTF font table group and font charsets.

use std::collections::HashMap;

use crate::output::HexEncoding;
use crate::stop::{Found, Stop, Watch};

/// Maximum number of ASCII digits accepted for a `\fcharset` number.
const MAX_CHARSET_DIGITS: usize = 18;

/// Returns the first `{\fonttbl ...}` group, or `""` when none is present.
pub fn font_table_group(text: &str) -> &str {
    let Some((open_pos, after_tag)) = find_fonttbl_start(text) else {
        return "";
    };
    let mut depth: usize = 1;
    let bytes = text.as_bytes();
    let mut pos = after_tag;
    while let Some(&byte) = bytes.get(pos) {
        if byte == b'{' {
            depth = depth.saturating_add(1);
        } else if byte == b'}' {
            depth -= 1;
            if depth == 0 {
                return text.get(open_pos..=pos).unwrap_or("");
            }
        }
        pos += 1;
    }
    text.get(open_pos..).unwrap_or("")
}

/// Parses font ids and their charset encodings from the font table group.
pub fn parse_font_table<'a>(
    text: &'a str,
    charset_map: &HashMap<i64, String>,
    watch: &mut Option<&mut Watch>,
) -> Found<(HashMap<&'a str, usize>, Vec<HexEncoding>)> {
    let mut encodings = vec![HexEncoding::Initial];
    let mut fonttbl = HashMap::new();
    let group = font_table_group(text);
    if group.is_empty() {
        return Ok((fonttbl, encodings));
    }

    let mut cursor = FontCursor::new(group);
    let mut pos = 0;
    while let Some(rel_f) = group.get(pos..).and_then(|s| s.find("\\f")) {
        tick(watch)?;
        let digits_start = pos + rel_f + 2;
        let Some((font_id, after_f)) = read_font_id(group, digits_start)? else {
            pos = digits_start;
            continue;
        };
        let Some((fc_pos, after_fc, charset)) = cursor.next_fcharset(after_f, watch)? else {
            break;
        };
        if let Some(nl) = cursor.next_newline(after_f)
            && nl < fc_pos
        {
            pos = nl + 1;
            continue;
        }
        if group.as_bytes().get(after_fc) == Some(&b';') {
            return Err(Stop::NotMine);
        }
        let Some(rel_semi) = group.get(after_fc..).and_then(|s| s.find(';')) else {
            break;
        };
        fonttbl.insert(
            font_id,
            charset_encoding_id(&mut encodings, charset_map, charset),
        );
        pos = after_fc + rel_semi + 1;
    }
    Ok((fonttbl, encodings))
}

fn find_fonttbl_start(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut search_from = 0;
    let mut min_back = 0;
    while let Some(rel) = text.get(search_from..).and_then(|s| s.find("\\fonttbl")) {
        let tag_pos = search_from + rel;
        let mut back = tag_pos;
        while back > min_back {
            back -= 1;
            match bytes.get(back) {
                Some(b'{') => return Some((back, tag_pos + 8)),
                Some(b'}') => break,
                _ => {}
            }
        }
        min_back = tag_pos + 8;
        search_from = tag_pos + 8;
    }
    None
}

fn read_font_id(group: &str, start: usize) -> Found<Option<(&str, usize)>> {
    let bytes = group.as_bytes();
    let mut end = start;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if next_is_non_ascii_numeric(group, end) {
        return Err(Stop::NotMine);
    }
    Ok((end > start).then(|| (group.get(start..end).unwrap_or(""), end)))
}

struct FontCursor<'a> {
    group: &'a str,
    cached_fc: Option<(usize, usize, i64)>,
    fc_done: bool,
    cached_nl: Option<usize>,
    nl_done: bool,
}

impl<'a> FontCursor<'a> {
    fn new(group: &'a str) -> Self {
        Self {
            group,
            cached_fc: None,
            fc_done: false,
            cached_nl: None,
            nl_done: false,
        }
    }

    fn next_fcharset(
        &mut self,
        from: usize,
        watch: &mut Option<&mut Watch>,
    ) -> Found<Option<(usize, usize, i64)>> {
        if let Some(fc) = self.cached_fc
            && fc.0 >= from
        {
            return Ok(Some(fc));
        }
        if self.fc_done {
            return Ok(None);
        }
        self.cached_fc = find_fcharset(self.group, from, watch)?;
        self.fc_done = self.cached_fc.is_none();
        Ok(self.cached_fc)
    }

    fn next_newline(&mut self, from: usize) -> Option<usize> {
        if let Some(nl) = self.cached_nl
            && nl >= from
        {
            return Some(nl);
        }
        if self.nl_done {
            return None;
        }
        self.cached_nl = self
            .group
            .get(from..)
            .and_then(|s| s.find('\n'))
            .map(|r| from + r);
        self.nl_done = self.cached_nl.is_none();
        self.cached_nl
    }
}

fn find_fcharset(
    group: &str,
    mut from: usize,
    watch: &mut Option<&mut Watch>,
) -> Found<Option<(usize, usize, i64)>> {
    let bytes = group.as_bytes();
    while let Some(rel) = group.get(from..).and_then(|s| s.find("\\fcharset")) {
        tick(watch)?;
        let fc_pos = from + rel;
        let digits_start = fc_pos + 9;
        let mut end = digits_start;
        let mut value: i64 = 0;
        let mut count = 0usize;
        while let Some(&byte) = bytes.get(end) {
            if !byte.is_ascii_digit() {
                break;
            }
            count += 1;
            if count > MAX_CHARSET_DIGITS {
                return Err(Stop::NotMine);
            }
            value = value
                .checked_mul(10)
                .and_then(|n| n.checked_add(i64::from(byte - b'0')))
                .ok_or(Stop::NotMine)?;
            end += 1;
        }
        if next_is_non_ascii_numeric(group, end) {
            return Err(Stop::NotMine);
        }
        if count > 0 {
            return Ok(Some((fc_pos, end, value)));
        }
        from = digits_start;
    }
    Ok(None)
}

fn charset_encoding_id(
    encodings: &mut Vec<HexEncoding>,
    charset_map: &HashMap<i64, String>,
    charset: i64,
) -> usize {
    let Some(name) = charset_map.get(&charset) else {
        return 0;
    };
    if let Some(id) = encodings
        .iter()
        .position(|enc| matches!(enc, HexEncoding::Charset(saved) if saved == name))
    {
        return id;
    }
    encodings.push(HexEncoding::Charset(name.clone()));
    encodings.len() - 1
}

fn next_is_non_ascii_numeric(text: &str, pos: usize) -> bool {
    text.get(pos..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|ch| !ch.is_ascii() && ch.is_numeric())
}

fn tick(watch: &mut Option<&mut Watch>) -> Found<()> {
    if let Some(watch) = watch {
        watch.step()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{font_table_group, parse_font_table};
    use crate::output::HexEncoding;
    use crate::stop::Stop;

    #[test]
    fn extracts_font_table_group() {
        assert_eq!(font_table_group(r"{\rtf1 hello}"), "");
        assert_eq!(
            font_table_group(r"{\rtf1{\fonttbl{\f0 Arial;}}body}"),
            r"{\fonttbl{\f0 Arial;}}"
        );
        assert_eq!(
            font_table_group(r"plain\fonttbl{a\fonttbl{nested}end}tail"),
            r"{a\fonttbl{nested}end}"
        );
        assert_eq!(
            font_table_group(r"{\rtf1{\fonttbl{\f0 unclosed"),
            r"{\fonttbl{\f0 unclosed"
        );
    }

    #[test]
    fn parses_fonts_and_overrides() {
        let map = HashMap::from([(128, "cp932".to_string()), (204, "cp1251".to_string())]);
        let doc =
            r"{\rtf1{\fonttbl{\f0\fcharset128 MS;}{\f1\fcharset999 X;}{\f0\fcharset204 Cyr;}}}";
        let parsed = parse_font_table(doc, &map, &mut None);
        assert!(parsed.is_ok());
        if let Ok((fonts, encodings)) = parsed {
            assert_eq!(
                fonts.get("0").and_then(|&id| encodings.get(id)),
                Some(&HexEncoding::Charset("cp1251".to_string()))
            );
            assert_eq!(
                fonts.get("1").and_then(|&id| encodings.get(id)),
                Some(&HexEncoding::Initial)
            );
        }
    }

    #[test]
    fn declines_edge_cases_and_stays_linear() {
        let map = HashMap::new();
        assert!(matches!(
            parse_font_table(r"{\fonttbl\f0\fcharset12;}", &map, &mut None),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            parse_font_table(
                r"{\fonttbl\f0\fcharset1234567890123456789 A;}",
                &map,
                &mut None
            ),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            parse_font_table("{\\fonttbl\\f\u{0660}\\fcharset0 A;}", &map, &mut None),
            Err(Stop::NotMine)
        ));
        let doc = format!(
            "{{\\fonttbl{}\\f9\\fcharset0 Arial;}}",
            "\\f1 ".repeat(5000)
        );
        assert!(parse_font_table(&doc, &map, &mut None).is_ok());
    }
}
