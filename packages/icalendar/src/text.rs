//! Line unfolding, backslash escaping, comma splitting, and line folding.

use std::borrow::Cow;

fn find_break(bytes: &[u8], mut i: usize) -> Option<usize> {
    while let Some(&b) = bytes.get(i) {
        if b == b'\n' || (b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn break_run_end(bytes: &[u8], mut i: usize) -> usize {
    while let Some(&b) = bytes.get(i) {
        if b == b'\n' {
            i += 1;
        } else if b == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i += 2;
        } else {
            break;
        }
    }
    i
}

fn append_segment(text: &str, start: usize, end: usize, buf: &mut Option<String>) {
    let seg = text.get(start..end).unwrap_or("");
    if let Some(owned) = buf {
        owned.push_str(seg);
    } else if !seg.is_empty() {
        *buf = Some(seg.to_owned());
    }
}

fn finish_line(
    text: &str,
    start: usize,
    end: usize,
    buf: Option<String>,
    bare_lf: bool,
) -> Option<Cow<'_, str>> {
    let seg = text.get(start..end).unwrap_or("");
    if let Some(mut owned) = buf {
        owned.push_str(seg);
        if bare_lf && owned.ends_with('\r') {
            owned.pop();
        }
        (!owned.is_empty()).then_some(Cow::Owned(owned))
    } else {
        (!seg.is_empty()).then_some(Cow::Borrowed(seg))
    }
}

struct Lines<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> Iterator for Lines<'a> {
    type Item = Cow<'a, str>;

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.text.as_bytes();
        let mut buf: Option<String> = None;
        let mut seg_start = self.pos;
        let mut i = self.pos;
        while let Some(brk) = find_break(bytes, i) {
            let end = break_run_end(bytes, brk);
            if matches!(bytes.get(end), Some(b' ' | b'\t')) {
                append_segment(self.text, seg_start, brk, &mut buf);
                seg_start = end + 1;
                i = seg_start;
            } else {
                self.pos = end;
                let bare_lf = bytes.get(brk) == Some(&b'\n');
                if let Some(line) = finish_line(self.text, seg_start, brk, buf.take(), bare_lf) {
                    return Some(line);
                }
                seg_start = end;
                i = end;
            }
        }
        self.pos = bytes.len();
        finish_line(self.text, seg_start, bytes.len(), buf, false)
    }
}

/// Yields every non-empty unfolded line of `text`.
pub fn lines(text: &str) -> impl Iterator<Item = Cow<'_, str>> {
    Lines { text, pos: 0 }
}

fn unescape_at(bytes: &[u8], i: usize) -> Option<u8> {
    if bytes.get(i) != Some(&b'\\') {
        return None;
    }
    match *bytes.get(i + 1)? {
        b @ (b'\\' | b',' | b';' | b':') => Some(b),
        b'n' | b'N' => Some(b'\n'),
        _ => None,
    }
}

/// Unescapes iCalendar backslash sequences, borrowing when unchanged.
pub fn unescape(value: &str) -> Cow<'_, str> {
    let bytes = value.as_bytes();
    let mut out = String::new();
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        if let Some(rep) = unescape_at(bytes, i) {
            if out.is_empty() {
                out.reserve(value.len());
            }
            if let Some(chunk) = value.get(copied..i) {
                out.push_str(chunk);
            }
            out.push(rep as char);
            i += 2;
            copied = i;
        } else {
            i += 1;
        }
    }
    if copied == 0 {
        return Cow::Borrowed(value);
    }
    if let Some(tail) = value.get(copied..) {
        out.push_str(tail);
    }
    Cow::Owned(out)
}

fn escape_at(bytes: &[u8], i: usize) -> Option<(&'static str, usize)> {
    match bytes.get(i).copied()? {
        b'\\' if bytes.get(i + 1) == Some(&b'N') => Some((r"\n", 2)),
        b'\\' => Some((r"\\", 1)),
        b';' => Some((r"\;", 1)),
        b',' => Some((r"\,", 1)),
        b'\n' => Some((r"\n", 1)),
        b'\r' if bytes.get(i + 1) == Some(&b'\n') => Some((r"\n", 2)),
        b'\r' if bytes.get(i + 1) == Some(&b'\\') && bytes.get(i + 2) == Some(&b'N') => {
            Some((r"\n", 3))
        }
        b'\r' => Some((r"\n", 1)),
        _ => None,
    }
}

/// Escapes `text` using iCalendar TEXT rules and appends to `out`.
pub fn escape_into(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        if let Some((rep, step)) = escape_at(bytes, i) {
            if let Some(chunk) = text.get(copied..i) {
                out.push_str(chunk);
            }
            out.push_str(rep);
            i += step;
            copied = i;
        } else {
            i += 1;
        }
    }
    if let Some(tail) = text.get(copied..) {
        out.push_str(tail);
    }
}

/// Splits `value` on unescaped commas and unescapes each part.
pub fn split_commas(value: &str) -> Vec<Cow<'_, str>> {
    let bytes = value.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'\\' && i + 1 < bytes.len() {
            i += 2;
        } else if b == b',' {
            parts.push(unescape(value.get(start..i).unwrap_or("")));
            i += 1;
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push(unescape(value.get(start..).unwrap_or("")));
    parts
}

/// Folds `line` at 75 UTF-8 bytes with CRLF-space continuations into `out`.
pub fn fold_into(line: &str, out: &mut String) {
    let mut rest = line;
    while rest.len() >= 75 {
        let mut cut = 74;
        while cut > 0 && !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        if cut > 1 && matches!(rest.as_bytes().get(cut - 1), Some(b'\\' | b'^')) {
            cut -= 1;
        }
        let Some((head, tail)) = rest.split_at_checked(cut) else {
            break;
        };
        out.push_str(head);
        out.push_str("\r\n ");
        rest = tail;
    }
    out.push_str(rest);
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{escape_into, fold_into, lines, split_commas, unescape};

    #[test]
    fn lines_unfolds_and_borrows() {
        let raw = "BEGIN:VCALENDAR\r\nSUMMARY:a\r\n b\n\tc\r\n\r\nEND\r\n";
        let items: Vec<_> = lines(raw).collect();
        assert_eq!(items, vec!["BEGIN:VCALENDAR", "SUMMARY:abc", "END"]);
        assert!(matches!(
            items.first(),
            Some(Cow::Borrowed("BEGIN:VCALENDAR"))
        ));
        assert!(matches!(items.get(1), Some(Cow::Owned(_))));
        let tricky = "a\r\n\r\n b\n\r\n\tc\r\nd\re\r\r\n \nf";
        assert_eq!(lines(tricky).collect::<Vec<_>>(), vec!["abc", "d\re", "f"]);
        assert_eq!(lines("\r\n a\r\n \r\n").collect::<Vec<_>>(), vec!["a"]);
        assert!(lines("\r\n\n\r\n ").next().is_none());
    }

    #[test]
    fn unescape_and_split_commas() {
        assert!(matches!(
            unescape("plain text"),
            Cow::Borrowed("plain text")
        ));
        assert!(matches!(unescape(r"keep\x"), Cow::Borrowed(r"keep\x")));
        assert_eq!(unescape(r"a\,b\;c\:d\\e\nf\Ng"), "a,b;c:d\\e\nf\ng");
        assert_eq!(unescape(r"\\n"), r"\n");
        assert_eq!(
            split_commas(r"Work,Personal\,Urgent,a\\,b\nc"),
            vec!["Work", "Personal,Urgent", r"a\", "b\nc"]
        );
        assert_eq!(split_commas(""), vec![""]);
    }

    #[test]
    fn escape_order_matches_python() {
        let mut out = String::new();
        escape_into("a;b,c\\d\\Ne\\\\N\r\nf\ng\rh\r\\N", &mut out);
        assert_eq!(out, r"a\;b\,c\\d\ne\\\n\nf\ng\nh\n");
    }

    #[test]
    fn fold_respects_utf8_and_escape_prefixes() {
        let mut out = String::new();
        let exact = "a".repeat(74);
        fold_into(&exact, &mut out);
        assert_eq!(out, exact);

        out.clear();
        fold_into(&"a".repeat(75), &mut out);
        assert_eq!(out, format!("{}\r\n a", "a".repeat(74)));

        out.clear();
        let escaped = format!("{}\\n", "a".repeat(73));
        fold_into(&escaped, &mut out);
        assert_eq!(out, format!("{}\r\n \\n", "a".repeat(73)));

        out.clear();
        let caret = format!("{}^n", "a".repeat(73));
        fold_into(&caret, &mut out);
        assert_eq!(out, format!("{}\r\n ^n", "a".repeat(73)));

        out.clear();
        let utf8 = format!("{}é!", "a".repeat(73));
        fold_into(&utf8, &mut out);
        assert_eq!(out, format!("{}\r\n é!", "a".repeat(73)));
    }
}
