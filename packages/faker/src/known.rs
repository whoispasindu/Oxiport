//! What the library looked like when it was loaded, to notice what a program has replaced since.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString};

/// Declares the functions that are watched, under their Python names.
macro_rules! watched {
    ($($variant:ident => $name:literal,)*) => {
        /// A method or function that Rust does the work of, or relies on.
        #[derive(Clone, Copy)]
        pub enum Name {
            $($variant,)*
        }

        const NAMES: &[(Name, &str)] = &[$((Name::$variant, $name),)*];
    };
}

watched! {
    RandomElement => "random_element",
    RandomElements => "random_elements",
    RandomChoices => "random_choices",
    Digit => "random_digit",
    DigitNotNull => "random_digit_not_null",
    DigitAboveTwo => "random_digit_above_two",
    DigitOrEmpty => "random_digit_or_empty",
    DigitNotNullOrEmpty => "random_digit_not_null_or_empty",
    Randomize => "randomize_nb_elements",
    Distribution => "choices_distribution",
    WordsList => "get_words_list",
    Words => "words",
    Word => "word",
    Sentence => "sentence",
    Sentences => "sentences",
    Paragraph => "paragraph",
    Random => "random",
    LuhnChecksum => "luhn_checksum",
    Numerify => "numerify",
    Lexify => "lexify",
    Bothify => "bothify",
    Parse => "parse",
    Format => "format",
    GetFormatter => "get_formatter",
    FormatToken => "_Generator__format_token",
    Token => "_re_token",
}

struct Original {
    name: Py<PyString>,
    value: Py<PyAny>,
    globals: Option<Py<PyDict>>,
}

/// The originals, filled in while the Python modules load.
pub struct Known {
    slots: [PyOnceLock<Original>; NAMES.len()],
}

impl Known {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| PyOnceLock::new()),
        }
    }

    /// Remember an attribute of a class.
    pub fn learn_method(&self, class: &Bound<'_, PyAny>, name: &str) -> PyResult<()> {
        let value = class.getattr(name)?;
        self.store(class.py(), name, value.unbind(), None);
        Ok(())
    }

    /// Remember a module's global.
    pub fn learn_global(&self, globals: &Bound<'_, PyDict>, name: &str) -> PyResult<()> {
        if let Some(value) = globals.get_item(name)? {
            self.store(
                globals.py(),
                name,
                value.unbind(),
                Some(globals.clone().unbind()),
            );
        }
        Ok(())
    }

    fn store(&self, py: Python<'_>, name: &str, value: Py<PyAny>, globals: Option<Py<PyDict>>) {
        let slot = NAMES
            .iter()
            .find(|(_, known)| *known == name)
            .and_then(|(id, _)| self.slots.get(*id as usize));
        if let Some(slot) = slot {
            let original = Original {
                name: PyString::intern(py, name).unbind(),
                value,
                globals,
            };
            let _ = slot.set(py, original);
        }
    }

    /// Whether the object still has the original methods of these names.
    pub fn methods(&self, object: &Bound<'_, PyAny>, names: &[Name]) -> PyResult<bool> {
        let py = object.py();
        let class = object.get_type();
        static PLAIN: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let lookup = intern!(py, "__getattribute__");
        let plain = match PLAIN.get(py) {
            Some(plain) => plain,
            None => {
                let value = py.import("builtins")?.getattr("object")?.getattr(lookup)?;
                let _ = PLAIN.set(py, value.unbind());
                return self.methods(object, names);
            }
        };
        if !class.getattr(lookup)?.is(plain) {
            return Ok(false);
        }
        let Ok(own) = object.getattr(intern!(py, "__dict__")) else {
            return Ok(false);
        };
        let Ok(own) = own.cast::<PyDict>() else {
            return Ok(false);
        };
        for id in names {
            let Some(original) = self.slots.get(*id as usize).and_then(|slot| slot.get(py)) else {
                return Ok(false);
            };
            let name = original.name.bind(py);
            if own.contains(name)?
                || !class
                    .getattr_opt(name)?
                    .is_some_and(|found| found.is(&original.value))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether these globals are still the original ones.
    pub fn globals(&self, py: Python<'_>, names: &[Name]) -> PyResult<bool> {
        for id in names {
            let Some(original) = self.slots.get(*id as usize).and_then(|slot| slot.get(py)) else {
                return Ok(false);
            };
            let Some(globals) = &original.globals else {
                return Ok(false);
            };
            let found = globals.bind(py).get_item(original.name.bind(py))?;
            if !found.is_some_and(|found| found.is(&original.value)) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
