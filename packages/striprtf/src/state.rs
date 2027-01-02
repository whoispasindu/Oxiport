//! Phase 1 RTF state machine turning input text into text and hex pieces.

use std::collections::HashMap;

use crate::fonts::parse_font_table;
use crate::output::{HexEncoding, Piece, Prepared, push_wtf8};
use crate::scan::{Scanner, Token, needs_prep};
use crate::stop::{Found, Stop, Watch};
use crate::tables::RustTables;

/// Saved group frame on the brace stack.
type Frame<'a> = (i64, bool, bool, Option<&'a str>);

/// Runs Phase 1 without touching Python objects.
pub fn convert_phase1(
    text: &str,
    tables: &RustTables,
    unprepared: bool,
    watch: &mut Option<&mut Watch>,
) -> Found<Prepared> {
    if unprepared && needs_prep(text) {
        return Err(Stop::NotMine);
    }
    let (fonttbl, encodings) = parse_font_table(text, &tables.charset_map, watch)?;
    let mut state = State::new(fonttbl, encodings, text.len().min(65_536));
    let mut scanner = Scanner::new(text);

    while let Some(token) = scanner.next_token()? {
        if let Some(watch) = watch {
            watch.step()?;
        }
        if !state.hexes.is_empty() && !matches!(token, Token::Hex(_)) {
            state.flush_hex();
        }
        match token {
            Token::OpenBrace => state.open_brace()?,
            Token::CloseBrace if state.close_brace()? => break,
            Token::CloseBrace | Token::Newline => {}
            Token::EscapedChar(ch) => state.handle_escaped(tables, ch),
            Token::Word { word, arg } => state.handle_word(tables, word, arg)?,
            Token::Hex(byte) => state.handle_hex(byte),
            Token::Text(slice) => state.handle_text(slice),
        }
    }
    Ok(state.finish())
}

#[derive(Default)]
struct State<'a> {
    fonttbl: HashMap<&'a str, usize>,
    encodings: Vec<HexEncoding>,
    current_enc: usize,
    stack: Vec<Frame<'a>>,
    default_font: Option<&'a str>,
    current_font: Option<&'a str>,
    ignorable: bool,
    suppress_output: bool,
    ucskip: i64,
    curskip: i64,
    depth: i64,
    in_document: bool,
    hexes: Vec<u8>,
    text_buf: Vec<u8>,
    pieces: Vec<Piece>,
    has_surrogate: bool,
}

impl<'a> State<'a> {
    fn new(fonttbl: HashMap<&'a str, usize>, encodings: Vec<HexEncoding>, capacity: usize) -> Self {
        Self {
            fonttbl,
            encodings,
            ucskip: 1,
            text_buf: Vec::with_capacity(capacity),
            ..Self::default()
        }
    }

    fn flush_hex(&mut self) {
        if !self.text_buf.is_empty() {
            self.pieces
                .push(Piece::Text(std::mem::take(&mut self.text_buf)));
        }
        let enc_id = self
            .current_font
            .and_then(|font| self.fonttbl.get(font).copied())
            .unwrap_or(self.current_enc);
        self.pieces.push(Piece::Hex {
            bytes: std::mem::take(&mut self.hexes),
            enc_id,
        });
    }

    fn open_brace(&mut self) -> Found<()> {
        self.curskip = 0;
        self.depth = self.depth.checked_add(1).ok_or(Stop::NotMine)?;
        self.in_document = true;
        self.stack.push((
            self.ucskip,
            self.ignorable,
            self.suppress_output,
            self.current_font,
        ));
        Ok(())
    }

    fn close_brace(&mut self) -> Found<bool> {
        self.curskip = 0;
        self.depth = self.depth.checked_sub(1).ok_or(Stop::NotMine)?;
        if let Some((ucskip, ignorable, suppress_output, current_font)) = self.stack.pop() {
            self.ucskip = ucskip;
            self.ignorable = ignorable;
            self.suppress_output = suppress_output;
            self.current_font = current_font;
        } else {
            self.ucskip = 0;
            self.ignorable = true;
        }
        Ok(self.in_document && self.depth <= 0)
    }

    fn handle_escaped(&mut self, tables: &RustTables, ch: &'a str) {
        self.curskip = 0;
        if let Some(replacement) = tables.specialchars.get(ch) {
            if tables.sectionchars.contains(ch) {
                self.current_font = self.default_font;
            }
            if !self.ignorable {
                self.text_buf.extend_from_slice(replacement.as_bytes());
            }
        } else if ch == "*" {
            self.ignorable = true;
        }
    }

    fn handle_word(
        &mut self,
        tables: &RustTables,
        word: &'a str,
        arg: Option<&'a str>,
    ) -> Found<()> {
        self.curskip = 0;
        if tables.destinations.contains(word) {
            self.ignorable = true;
        } else if word == "ansicpg" {
            self.set_ansicpg(arg);
        }
        if self.ignorable || self.suppress_output {
            return Ok(());
        }
        if let Some(replacement) = tables.specialchars.get(word) {
            self.text_buf.extend_from_slice(replacement.as_bytes());
            return Ok(());
        }
        match word {
            "uc" => {
                self.ucskip = arg
                    .ok_or(Stop::NotMine)?
                    .parse::<i64>()
                    .map_err(|_| Stop::NotMine)?
            }
            "u" => self.handle_unicode(arg)?,
            "f" => self.current_font = arg,
            "deff" => self.default_font = arg,
            "fonttbl" | "colortbl" => self.suppress_output = true,
            _ => {}
        }
        Ok(())
    }

    fn handle_unicode(&mut self, arg: Option<&'a str>) -> Found<()> {
        if let Some(raw) = arg {
            let mut code = raw.parse::<i64>().map_err(|_| Stop::NotMine)?;
            if code < 0 {
                code = code.checked_add(0x10000).ok_or(Stop::NotMine)?;
            }
            if !(0..=0x10_FFFF).contains(&code) {
                return Err(Stop::NotMine);
            }
            let cp = u32::try_from(code).map_err(|_| Stop::NotMine)?;
            if push_wtf8(&mut self.text_buf, cp) {
                self.has_surrogate = true;
            }
        }
        self.curskip = self.ucskip;
        Ok(())
    }

    fn set_ansicpg(&mut self, arg: Option<&'a str>) {
        let name = arg.map_or_else(|| "cpNone".to_string(), |digits| format!("cp{digits}"));
        if let Some(id) = self
            .encodings
            .iter()
            .position(|enc| matches!(enc, HexEncoding::Ansicpg(saved) if saved == &name))
        {
            self.current_enc = id;
            return;
        }
        self.current_enc = self.encodings.len();
        self.encodings.push(HexEncoding::Ansicpg(name));
    }

    fn handle_hex(&mut self, byte: u8) {
        if self.curskip > 0 {
            self.curskip -= 1;
        } else if !self.ignorable {
            self.hexes.push(byte);
        }
    }

    fn handle_text(&mut self, slice: &'a str) {
        let mut rest = slice;
        if self.curskip > 0 {
            if rest.is_ascii() {
                let to_skip =
                    usize::try_from(self.curskip).map_or(rest.len(), |skip| skip.min(rest.len()));
                self.curskip -= i64::try_from(to_skip).unwrap_or(self.curskip);
                rest = rest.get(to_skip..).unwrap_or("");
            } else {
                let mut offset = 0;
                for ch in rest.chars() {
                    if self.curskip <= 0 {
                        break;
                    }
                    offset += ch.len_utf8();
                    self.curskip -= 1;
                }
                rest = rest.get(offset..).unwrap_or("");
            }
        }
        if !rest.is_empty() && !self.ignorable && !self.suppress_output {
            self.text_buf.extend_from_slice(rest.as_bytes());
        }
    }

    fn finish(mut self) -> Prepared {
        if !self.text_buf.is_empty() {
            self.pieces.push(Piece::Text(self.text_buf));
        }
        Prepared {
            pieces: self.pieces,
            encodings: self.encodings,
            has_surrogate: self.has_surrogate,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::convert_phase1;
    use crate::output::{HexEncoding, Piece};
    use crate::stop::Stop;
    use crate::tables::RustTables;

    fn sample_tables() -> RustTables {
        RustTables {
            destinations: ["fonttbl", "pict", "colortbl"]
                .into_iter()
                .map(String::from)
                .collect(),
            specialchars: [("par", "\n"), ("cell", "|"), ("~", "\u{00A0}")]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            sectionchars: ["par"].into_iter().map(String::from).collect(),
            charset_map: HashMap::from([(128, "cp932".to_string())]),
        }
    }

    #[test]
    fn converts_text_unicode_surrogates_and_ansicpg() {
        let tables = sample_tables();
        let res = convert_phase1(
            r"{\rtf1\ansi Hi\u8364?\'e9\par}TAIL",
            &tables,
            true,
            &mut None,
        );
        assert!(res.is_ok());
        if let Ok(prep) = res {
            assert!(!prep.has_surrogate);
            assert_eq!(
                prep.pieces,
                vec![
                    Piece::Text("Hi€".into()),
                    Piece::Hex {
                        bytes: vec![0xE9],
                        enc_id: 0
                    },
                    Piece::Text(b"\n".to_vec())
                ]
            );
        }
        let res = convert_phase1(r"{\rtf1\u-10179?\u-8704?\'e9", &tables, false, &mut None);
        assert!(res.is_ok());
        if let Ok(prep) = res {
            assert!(prep.has_surrogate);
            assert_eq!(
                prep.pieces,
                vec![Piece::Text(vec![0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80])]
            );
        }
        let res = convert_phase1(r"{\rtf1{\*\ansicpg1251}\'e0}", &tables, false, &mut None);
        assert!(res.is_ok());
        if let Ok(prep) = res {
            assert_eq!(
                prep.encodings,
                vec![
                    HexEncoding::Initial,
                    HexEncoding::Ansicpg("cp1251".to_string())
                ]
            );
            assert_eq!(
                prep.pieces,
                vec![Piece::Hex {
                    bytes: vec![0xE0],
                    enc_id: 1
                }]
            );
        }
    }

    #[test]
    fn declines_bad_uc_and_u() {
        let tables = sample_tables();
        assert!(matches!(
            convert_phase1(r"{\rtf1\uc x}", &tables, false, &mut None),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            convert_phase1(r"{\rtf1\u-70000?}", &tables, false, &mut None),
            Err(Stop::NotMine)
        ));
        assert!(matches!(
            convert_phase1(r"{\rtf1\u1114112?}", &tables, false, &mut None),
            Err(Stop::NotMine)
        ));
    }
}
