//! Build direct PDF objects in private containers. Commit the position only on success.

use crate::content::{
    ContentClasses,
    build::{make_name, make_number, make_string},
    classes::EncodingMode,
    tokens,
};
use crate::scan::{self, Scan};
use crate::stop::{Found, Stop::NotMine, Watch};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

pub struct Options<'a, 'py> {
    pub classes: &'a ContentClasses,
    pub pdf: &'a Bound<'py, PyAny>,
    pub encoding: EncodingMode,
    pub array: usize,
    pub dictionary: usize,
}

pub struct Reader<'a, 'py> {
    pub options: &'a Options<'a, 'py>,
    pub data: &'a [u8],
    pub pos: usize,
    pub budget: usize,
    pub watch: Watch,
}

impl<'py> Reader<'_, 'py> {
    fn rest(&self) -> Found<&[u8]> {
        self.data.get(self.pos..).ok_or(NotMine)
    }

    fn skip(&mut self) -> Found<u8> {
        self.pos = tokens::skip_pdf_ws(self.data, self.pos);
        self.data.get(self.pos).copied().ok_or(NotMine)
    }

    fn charge(&mut self, n: usize) -> Found<()> {
        self.watch.step()?;
        self.budget = self.budget.checked_sub(n).ok_or(NotMine)?;
        Ok(())
    }

    fn name(&mut self) -> Found<Bound<'py, PyAny>> {
        let decoded;
        let (name, end) = if let Some(pair) = tokens::scan_simple_name(self.data, self.pos) {
            pair
        } else {
            let (name, end) = tokens::escaped_name(self.data, self.pos).ok_or(NotMine)?;
            decoded = name;
            (decoded.as_str(), end)
        };
        self.pos = end;
        Ok(make_name(
            self.options.pdf.py(),
            self.options.classes,
            name,
        )?)
    }

    fn number(&mut self) -> Found<Bound<'py, PyAny>> {
        let py = self.options.pdf.py();
        let classes = self.options.classes;
        if let Some((id, generation, used)) = super::reference::parse(self.rest()?) {
            if self.options.pdf.is_none() {
                return Err(NotMine);
            }
            self.pos += used;
            return Ok(classes
                .indirect
                .bind(py)
                .call1((id, generation, self.options.pdf))?);
        }
        let (num, end) = tokens::scan_number(self.data, self.pos).ok_or(NotMine)?;
        self.pos = end;
        Ok(make_number(py, classes, num)?)
    }

    fn string(&mut self, hex: bool) -> Found<Bound<'py, PyAny>> {
        let data = self.rest()?;
        let result = if hex {
            scan::hex_string::scan(data, false)
        } else {
            scan::string::scan(data, false)
        };
        let (raw, used) = match result {
            Scan::Done(raw, n) => (raw, n),
            Scan::NeedMore => {
                self.pos = self.data.len();
                return Err(NotMine);
            }
            Scan::NotMine => return Err(NotMine),
        };
        self.pos += used;
        make_string(
            self.options.pdf.py(),
            self.options.classes,
            &raw,
            self.options.encoding,
        )
    }

    fn value(&mut self, depth: usize) -> Found<Bound<'py, PyAny>> {
        let py = self.options.pdf.py();
        let classes = self.options.classes;
        let rest = self.rest()?;
        match rest.first().ok_or(NotMine)? {
            b'/' => self.name(),
            b'+' | b'-' | b'.' | b'0'..=b'9' => self.number(),
            b'[' if depth < 16 => self.array(depth + 1),
            b'<' if rest.starts_with(b"<<") => {
                if depth >= 16 {
                    return Err(NotMine);
                }
                self.pos += 2;
                let result = self.dictionary(depth + 1)?;
                let next = tokens::skip_pdf_ws(self.data, self.pos);
                if self
                    .data
                    .get(next..)
                    .is_some_and(|s| s.starts_with(b"stream"))
                {
                    return Err(NotMine);
                }
                Ok(result)
            }
            b'(' => self.string(false),
            b'<' => self.string(true),
            b'n' if rest.starts_with(b"null") => {
                self.pos += 4;
                Ok(classes.null.bind(py).call0()?)
            }
            b't' | b'f' if rest.starts_with(b"true") || rest.starts_with(b"false") => {
                let value = rest.starts_with(b"true");
                self.pos += if value { 4 } else { 5 };
                Ok(classes.boolean.bind(py).call1((value,))?)
            }
            _ => Err(NotMine),
        }
    }

    pub fn array(&mut self, depth: usize) -> Found<Bound<'py, PyAny>> {
        if self.rest()?.first() != Some(&b'[') {
            return Err(NotMine);
        }
        self.pos += 1;
        let obj = self
            .options
            .classes
            .array_object
            .bind(self.options.pdf.py())
            .call0()?;
        let array = obj.cast::<PyList>().map_err(|_| NotMine)?;
        while self.skip()? != b']' {
            if array.len() >= self.options.array {
                return Err(NotMine);
            }
            self.charge(1)?;
            array.append(self.value(depth)?)?;
        }
        self.pos += 1;
        Ok(obj)
    }

    pub fn dictionary(&mut self, depth: usize) -> Found<Bound<'py, PyAny>> {
        let py = self.options.pdf.py();
        let obj = if depth == 1 {
            PyDict::new(py).into_any()
        } else {
            self.options.classes.dictionary.bind(py).call0()?
        };
        let dict = obj.cast::<PyDict>().map_err(|_| NotMine)?;
        while self.skip()? != b'>' {
            if dict.len() >= self.options.dictionary {
                return Err(NotMine);
            }
            self.charge(2)?;
            let key = self.name()?;
            self.skip()?;
            let value = self.value(depth)?;
            let before = dict.len();
            dict.set_item(key, value)?;
            if dict.len() == before {
                return Err(NotMine);
            }
        }
        if !self.rest()?.starts_with(b">>") {
            return Err(NotMine);
        }
        self.pos += 2;
        Ok(obj)
    }
}
