//! Resolve each font and each glyph only when it is used on this page.

use super::show::Text;
use super::state::Graphics;
use crate::content::ContentClasses;
use crate::stop::{Found, Stop::NotMine, Watch};
use crate::text::matrix::Num;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use std::collections::HashMap;

pub fn string(value: &Bound<'_, PyAny>) -> Found<String> {
    Ok(value
        .cast_exact::<PyString>()
        .map_err(|_| NotMine)?
        .to_cow()
        .map_err(|_| NotMine)?
        .into_owned())
}

/// The text of a glyph. A glyph name that the encoding could not resolve is a `NameObject`.
fn text(value: &Bound<'_, PyAny>, classes: &ContentClasses) -> Found<String> {
    if !value.get_type().is(&classes.name_object) {
        return string(value);
    }
    let name = value.cast::<PyString>().map_err(|_| NotMine)?;
    Ok(name.to_cow().map_err(|_| NotMine)?.into_owned())
}

fn number(value: &Bound<'_, PyAny>, classes: &ContentClasses) -> Found<f64> {
    if value.get_type().is(&classes.float_object) {
        return value.extract().map_err(|_| NotMine);
    }
    if value.get_type().is(&classes.number_object) {
        return Num::Int(value.extract().map_err(|_| NotMine)?).as_exact_f64();
    }
    Num::from_py(value)?.as_exact_f64()
}

pub fn dict<'py>(obj: Bound<'py, PyAny>) -> Found<Bound<'py, PyDict>> {
    obj.cast_into_exact::<PyDict>().map_err(|_| NotMine)
}

struct Glyph {
    text: String,
    split: bool,
    width: f64,
}

struct Tables<'py> {
    encoding: Option<Bound<'py, PyDict>>,
    map: Bound<'py, PyDict>,
    widths: Bound<'py, PyDict>,
    default: f64,
    space: String,
    space_width: f64,
}

impl Tables<'_> {
    fn glyph(&self, code: char, classes: &ContentClasses) -> Found<Glyph> {
        let key = code.to_string();
        let width = if key == self.space {
            self.space_width
        } else if let Some(v) = self.widths.get_item(&key)? {
            number(&v, classes)?
        } else {
            self.default
        };
        let (text, split) = if let Some(v) = self.map.get_item(&key)? {
            (text(&v, classes)?, false)
        } else if let Some(enc) = &self.encoding
            && let Some(v) = enc.get_item(u32::from(code))?
        {
            (text(&v, classes)?, true)
        } else {
            (key, false)
        };
        Ok(Glyph { text, split, width })
    }
}

pub struct Font<'py> {
    tables: Tables<'py>,
    low: Vec<Option<Glyph>>,
    high: HashMap<char, Glyph>,
}

impl<'py> Font<'py> {
    fn new(obj: Bound<'py, PyAny>, classes: &ContentClasses) -> Found<Self> {
        if !obj.get_type().is(&classes.font) {
            return Err(NotMine);
        }
        let attrs = dict(obj.getattr("__dict__")?)?;
        for method in [
            "get_spacing",
            "get_unicode_characters",
            "get_advance",
            "decode",
        ] {
            if attrs.contains(method)? {
                return Err(NotMine);
            }
        }
        let attr = |name: &str| attrs.get_item(name)?.ok_or(NotMine);
        let enc = attr("encoding")?;
        let encoding = if enc.is_exact_instance_of::<PyDict>() {
            Some(dict(enc)?)
        } else if string(&enc)? == "utf-16-be" {
            None
        } else {
            return Err(NotMine);
        };
        let widths = dict(attr("character_widths")?)?;
        let tables = Tables {
            default: number(&widths.get_item("default")?.ok_or(NotMine)?, classes)?,
            space_width: number(&attr("space_width")?, classes)?,
            space: string(&attr("space_char")?)?,
            map: dict(attr("character_map")?)?,
            encoding,
            widths,
        };
        Ok(Self {
            tables,
            low: std::iter::repeat_with(|| None).take(256).collect(),
            high: HashMap::new(),
        })
    }

    pub fn threshold(&self) -> f64 {
        0.475 * self.tables.space_width
    }

    fn glyph(&mut self, code: char, classes: &ContentClasses) -> Found<&Glyph> {
        if let Some(slot) = self.low.get_mut(code as usize) {
            if slot.is_none() {
                *slot = Some(self.tables.glyph(code, classes)?)
            }
            return slot.as_ref().ok_or(NotMine);
        }
        Ok(match self.high.entry(code) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(self.tables.glyph(code, classes)?)
            }
        })
    }

    pub fn show(
        &mut self,
        data: &[u8],
        text: &mut Text,
        g: &Graphics,
        classes: &ContentClasses,
        watch: &mut Watch,
    ) -> Found<f64> {
        let mut width = 0.;
        let simple = self.tables.encoding.is_some();
        let mut show = |code: char| -> Found<()> {
            watch.step()?;
            let glyph = self.glyph(code, classes)?;
            width += glyph.width;
            if glyph.split && glyph.text.len() > 1 {
                for ch in glyph.text.chars() {
                    text.piece(ch.encode_utf8(&mut [0; 4]))
                }
            } else {
                text.piece(&glyph.text)
            }
            Ok(())
        };
        let spacing = if simple {
            let mut spaces = 0usize;
            for &byte in data {
                show(char::from(byte))?;
                spaces += usize::from(byte == 32);
            }
            g.character * data.len() as f64 + g.word * spaces as f64
        } else {
            if !data.len().is_multiple_of(2) {
                return Err(NotMine);
            }
            for ch in char::decode_utf16(
                data.as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(u16::from_be_bytes),
            ) {
                show(ch.map_err(|_| NotMine)?)?;
            }
            g.character * (data.len() / 2) as f64
        };
        Ok((width * g.size + spacing * 1000.) * g.scale)
    }

    pub fn literal(&mut self, value: &str, g: &Graphics, classes: &ContentClasses) -> Found<f64> {
        let mut width = 0.;
        for ch in value.chars() {
            width += self.glyph(ch, classes)?.width
        }
        Ok((width * g.size + 0.) * g.scale)
    }
}

pub struct Fonts<'a, 'py> {
    pub classes: &'a ContentClasses,
    pub resources: Bound<'py, PyDict>,
    pub fonts: Bound<'py, PyDict>,
    pub cache: HashMap<String, Font<'py>>,
}

impl<'py> Fonts<'_, 'py> {
    pub fn get(&mut self, name: &str) -> Found<&mut Font<'py>> {
        if !self.cache.contains_key(name) {
            let py = self.fonts.py();
            let obj = if name.starts_with('/') {
                self.fonts.get_item(name)?
            } else {
                None
            };
            let obj = match obj {
                Some(font) => font,
                None => {
                    let extractor = self.classes.extractor.bind(py).call0()?;
                    if !name.is_empty() {
                        extractor.call_method1("_handle_tf", ((),))?;
                    }
                    extractor.getattr("font")?
                }
            };
            self.cache
                .insert(name.to_string(), Font::new(obj, self.classes)?);
        }
        self.cache.get_mut(name).ok_or(NotMine)
    }
}
