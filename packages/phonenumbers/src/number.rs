//! Phone numbers in Rust, and their Python objects.

use std::ops::Deref;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyInt, PyString};

use crate::stop::{Step, Stop};

/// Where a country code came from, with the values of `CountryCodeSource`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Unspecified = 0,
    PlusSign = 1,
    Idd = 5,
    WithoutPlusSign = 10,
    DefaultCountry = 20,
}

/// The fields of a `PhoneNumber` that the Rust code works with.
#[derive(Clone, Debug, Default)]
pub struct Number {
    pub country: i64,
    pub national: u64,
    pub extension: Option<String>,
    pub leading_zero: bool,
    pub zeros: Option<i64>,
    pub source: Source,
    pub carrier: Option<String>,
}

/// The digits of a national number.
#[derive(Clone, Copy, Debug)]
pub struct Digits {
    text: [u8; 32],
    start: usize,
}

impl Deref for Digits {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.text.get(self.start..).unwrap_or_default()
    }
}

impl Digits {
    /// The digits as text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(self).unwrap_or_default()
    }

    fn new(mut value: u64, zeros: usize) -> Self {
        let mut digits = Self {
            text: [b'0'; 32],
            start: 32,
        };
        loop {
            digits.start -= 1;
            if let Some(place) = digits.text.get_mut(digits.start) {
                *place = b'0' + (value % 10) as u8;
            }
            value /= 10;
            if value == 0 {
                break;
            }
        }
        digits.start -= zeros.min(10);
        digits
    }
}

/// Read an attribute that has to be exactly an integer.
fn whole_number<'a, 'py>(value: &'a Bound<'py, PyAny>) -> Step<&'a Bound<'py, PyInt>> {
    if value.is_exact_instance_of::<PyInt>() {
        return value.cast::<PyInt>().map_err(|_| Stop::Decline);
    }
    Err(Stop::Decline)
}

/// Read an argument that has to be exactly an integer.
pub fn integer(value: &Bound<'_, PyAny>) -> Step<i64> {
    whole_number(value)?.extract().map_err(|_| Stop::Decline)
}

/// Read an argument that has to be exactly a string.
pub fn string(value: &Bound<'_, PyAny>) -> Step<String> {
    if !value.is_exact_instance_of::<PyString>() {
        return Err(Stop::Decline);
    }
    let text = value.cast::<PyString>().map_err(|_| Stop::Decline)?;
    Ok(text.to_cow().map_err(|_| Stop::Decline)?.into_owned())
}

/// Read an argument that has to be exactly a string or None.
pub fn optional_string(value: &Bound<'_, PyAny>) -> Step<Option<String>> {
    if value.is_none() {
        return Ok(None);
    }
    string(value).map(Some)
}

fn truth(value: &Bound<'_, PyAny>) -> Step<bool> {
    if value.is_none() {
        return Ok(false);
    }
    let value = value.cast::<PyBool>().map_err(|_| Stop::Decline)?;
    Ok(value.is_true())
}

/// Get an attribute. The original's code raises the right error if there is none.
fn attribute<'py>(
    object: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> Step<Bound<'py, PyAny>> {
    object.getattr(name).map_err(|_| Stop::Decline)
}

impl Number {
    /// Read the country code and the national number.
    pub fn read(object: &Bound<'_, PyAny>) -> Step<Self> {
        let py = object.py();
        let national = attribute(object, intern!(py, "national_number"))?;
        let leading_zero = truth(&attribute(object, intern!(py, "italian_leading_zero"))?)?;
        let zeros = if leading_zero {
            let zeros = attribute(object, intern!(py, "number_of_leading_zeros"))?;
            if zeros.is_none() {
                None
            } else {
                Some(integer(&zeros)?)
            }
        } else {
            None
        };
        Ok(Self {
            country: integer(&attribute(object, intern!(py, "country_code"))?)?,
            national: whole_number(&national)?
                .extract()
                .map_err(|_| Stop::Decline)?,
            leading_zero,
            zeros,
            ..Self::default()
        })
    }

    /// Read the extension too.
    pub fn read_with_extension(object: &Bound<'_, PyAny>) -> Step<Self> {
        let extension = attribute(object, intern!(object.py(), "extension"))?;
        Ok(Self {
            extension: optional_string(&extension)?,
            ..Self::read(object)?
        })
    }

    /// The national number with its leading zeros.
    pub fn national_significant(&self) -> Digits {
        let zeros = if self.leading_zero {
            self.zeros.unwrap_or(1).clamp(0, 10)
        } else {
            0
        };
        Digits::new(self.national, zeros as usize)
    }

    /// The country code and the national number without a plus sign.
    pub fn international_digits(&self) -> String {
        self.digits_after("")
    }

    /// The number in the E164 style.
    pub fn e164(&self) -> String {
        self.digits_after("+")
    }

    fn digits_after(&self, start: &str) -> String {
        let country = Digits::new(self.country.unsigned_abs(), 0);
        let sign = if self.country < 0 { "-" } else { "" };
        [
            start,
            sign,
            country.as_str(),
            self.national_significant().as_str(),
        ]
        .concat()
    }

    /// Build the Python object, with the text that was parsed if it is kept.
    pub fn build<'py>(
        &self,
        py: Python<'py>,
        raw: Option<&Bound<'py, PyAny>>,
    ) -> Step<Bound<'py, PyAny>> {
        static CLASS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        static INIT: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let class = CLASS.import(py, "oxiport_phonenumbers.phonenumber", "PhoneNumber")?;
        let init = class.getattr(intern!(py, "__init__"))?;
        if !init.is(INIT.get_or_init(py, || init.clone().unbind())) {
            return Err(Stop::Decline);
        }
        let object = class.call_method1(intern!(py, "__new__"), (class,))?;
        object.setattr(intern!(py, "country_code"), self.country)?;
        object.setattr(intern!(py, "national_number"), self.national)?;
        object.setattr(intern!(py, "extension"), self.extension.as_deref())?;
        let leading_zero = self.leading_zero.then_some(true);
        object.setattr(intern!(py, "italian_leading_zero"), leading_zero)?;
        object.setattr(intern!(py, "number_of_leading_zeros"), self.zeros)?;
        object.setattr(intern!(py, "raw_input"), raw)?;
        let source = if raw.is_some() {
            self.source
        } else {
            Source::Unspecified
        };
        object.setattr(intern!(py, "country_code_source"), source as i32)?;
        let carrier = raw.and(self.carrier.as_deref());
        object.setattr(intern!(py, "preferred_domestic_carrier_code"), carrier)?;
        Ok(object)
    }
}
