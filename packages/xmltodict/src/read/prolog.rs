//! What comes before the first element.

use crate::read::cursor::Cursor;
use crate::read::scanner::Odd;
use crate::read::value;

/// Reads the XML declaration, if there is one. An encoding other than UTF-8 is left to Python, unless `is_utf8` says that
/// the declared one does not count.
pub fn declaration(cursor: &mut Cursor<'_>, is_utf8: bool) -> Result<(), Odd> {
    cursor.eat("\u{FEFF}");
    if !cursor.rest.starts_with("<?xml") || cursor.rest.starts_with("<?xml-") {
        return Ok(());
    }
    cursor.expect("<?xml")?;
    let mut spaced = cursor.space();
    if !spaced || setting(cursor, "version")? != "1.0" {
        return Err(Odd);
    }
    spaced = cursor.space();
    if spaced && cursor.rest.starts_with('e') {
        let encoding = setting(cursor, "encoding")?;
        if !encoding.eq_ignore_ascii_case("utf-8") && !(is_utf8 && is_encoding(encoding)) {
            return Err(Odd);
        }
        spaced = cursor.space();
    }
    if spaced && cursor.rest.starts_with('s') {
        if !matches!(setting(cursor, "standalone")?, "yes" | "no") {
            return Err(Odd);
        }
        cursor.space();
    }
    cursor.expect("?>")
}

fn setting<'a>(cursor: &mut Cursor<'a>, name: &str) -> Result<&'a str, Odd> {
    cursor.expect(name)?;
    cursor.equals()?;
    cursor.quoted()
}

fn is_encoding(name: &str) -> bool {
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-');
    name.starts_with(|first: char| first.is_ascii_alphabetic()) && name.bytes().all(is_allowed)
}

/// Reads the rest of a document type that declares nothing itself.
pub fn document_type(cursor: &mut Cursor<'_>, namespaces: bool) -> Result<(), Odd> {
    if !cursor.space() || (cursor.name()?.contains(':') && namespaces) {
        return Err(Odd);
    }
    if cursor.space() {
        if cursor.eat("PUBLIC") {
            let is_public_id = |byte: u8| {
                byte.is_ascii_alphanumeric() || b" \r\n-'()+,./:=?;!*#@$_%".contains(&byte)
            };
            if !cursor.space() || !cursor.quoted()?.bytes().all(is_public_id) || !cursor.space() {
                return Err(Odd);
            }
            value::raw(cursor.quoted()?)?;
        } else if cursor.eat("SYSTEM") {
            if !cursor.space() {
                return Err(Odd);
            }
            value::raw(cursor.quoted()?)?;
        }
        cursor.space();
    }
    cursor.expect(">")
}
