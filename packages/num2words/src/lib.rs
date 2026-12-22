//! Rust core of `oxiport-num2words`.
//!
//! [`cardinal`] writes a number for a Python converter object and returns `NotImplemented`
//! whenever it cannot reproduce the original exactly. The Python method then runs the
//! original code.

pub mod engine;
mod home;
pub mod rules;
pub mod speller;
pub mod words;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyType};

use engine::Engine;
use rules::{Inflection, Live, Part, Rule, Suffixes};

const MAX_EXACT_FLOAT: f64 = 9_007_199_254_740_992.0;
const PACKAGE: &str = "oxiport_num2words";
const SHARED: [&str; 4] = ["merge", "splitnum", "clean", "title"];
const DECIMALS: [&str; 3] = ["to_cardinal", "to_cardinal_float", "float2tuple"];
const HELPERS: [&str; 3] = ["pluralize", "genderize", "inflect"];
const SUFFIXES: [&str; 3] = ["MEGA_SUFFIX", "MEGA_SUFFIX_I", "GIGA_SUFFIX_I"];

static DECIMAL: PyOnceLock<(Py<PyType>, Py<PyAny>)> = PyOnceLock::new();

/// A list or dictionary of a converter that the engine copied.
struct Table {
    name: &'static str,
    table: Py<PyAny>,
    copy: Py<PyAny>,
}

impl Table {
    fn read(converter: &Bound<'_, PyAny>, name: &'static str) -> Option<Self> {
        let table = converter.getattr(name).ok()?;
        let copy = table.call_method0("copy").ok()?;
        Some(Self {
            name,
            table: table.unbind(),
            copy: copy.unbind(),
        })
    }

    fn is_unchanged(&self, converter: &Bound<'_, PyAny>) -> bool {
        converter
            .getattr(self.name)
            .is_ok_and(|now| now.is(&self.table) && now.eq(&self.copy).unwrap_or(false))
    }
}

/// The Rust side of one converter object, kept on its `cards`.
#[pyclass(frozen, module = "oxiport_num2words._core")]
struct Compiled {
    class: Py<PyType>,
    methods: Vec<(Py<PyString>, Py<PyAny>)>,
    table: Option<Table>,
    engine: Option<Engine>,
    writes_decimals: bool,
}

impl Compiled {
    fn new(converter: &Bound<'_, PyAny>, cards: &Bound<'_, PyAny>) -> PyResult<Self> {
        let class = converter.get_type();
        let engine = match find_rule(converter, &class) {
            Some(rule) => read_engine(converter, cards, rule),
            None => None,
        };
        let writes_decimals = DECIMALS
            .iter()
            .all(|name| is_original(&class, name, "base", "Num2Word_Base").unwrap_or(false));
        let uses_helpers = engine.as_ref().is_some_and(Engine::uses_helpers);
        let helpers = HELPERS
            .iter()
            .filter(|name| uses_helpers && class.hasattr(**name).unwrap_or(false));
        let watched = SHARED.iter().chain(&DECIMALS).chain(helpers);
        let suffixes = SUFFIXES
            .iter()
            .filter(|name| uses_helpers && class.hasattr(**name).unwrap_or(false));
        let watched = watched.chain(suffixes);
        let table = engine
            .as_ref()
            .and_then(Engine::copied_table)
            .and_then(|name| Table::read(converter, name));
        let methods = watched
            .map(|name| {
                let name = PyString::intern(class.py(), name);
                let method = class.getattr(&name)?.unbind();
                Ok((name.unbind(), method))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            class: class.unbind(),
            methods,
            table,
            engine,
            writes_decimals,
        })
    }

    fn engine_for(&self, converter: &Bound<'_, PyAny>) -> Option<&Engine> {
        let engine = self.engine.as_ref()?;
        let class = &converter.get_type();
        let py = class.py();
        let unchanged = |(name, method): &(Py<PyString>, Py<PyAny>)| {
            class
                .getattr(name.bind(py))
                .is_ok_and(|now| method.is(&now))
        };
        let is_unchanged = self.class.is(class)
            && self.methods.iter().all(unchanged)
            && self
                .table
                .as_ref()
                .is_none_or(|table| table.is_unchanged(converter));
        is_unchanged.then_some(engine)
    }
}

fn is_original(
    class: &Bound<'_, PyType>,
    method: &str,
    module: &str,
    owner: &str,
) -> PyResult<bool> {
    let function = class.getattr(method)?;
    let found: String = function.getattr("__module__")?.extract()?;
    let name: String = function.getattr("__qualname__")?.extract()?;
    Ok(found == format!("{PACKAGE}.{module}") && name == format!("{owner}.{method}"))
}

fn find_rule(converter: &Bound<'_, PyAny>, class: &Bound<'_, PyType>) -> Option<Rule> {
    let attributes = converter.getattr("__dict__").ok()?;
    let overridden = SHARED
        .iter()
        .chain(&DECIMALS)
        .any(|name| attributes.contains(*name).unwrap_or(true));
    let shared = SHARED[1..]
        .iter()
        .all(|name| is_original(class, name, "base", "Num2Word_Base").unwrap_or(false));
    if overridden || !shared {
        return None;
    }
    let merge = class.getattr("merge").ok()?;
    let module: String = merge.getattr("__module__").ok()?.extract().ok()?;
    let language = module.strip_prefix(PACKAGE)?.strip_prefix(".lang_")?;
    if !is_original(
        class,
        "merge",
        &format!("lang_{language}"),
        &format!("Num2Word_{language}"),
    )
    .ok()?
    {
        return None;
    }
    let helper = |name: &str| {
        let module = format!("lang_{language}");
        let owner = format!("Num2Word_{language}");
        is_original(class, name, &module, &owner).unwrap_or(false)
    };
    let strings = |name: &str| converter.getattr(name).ok()?.extract::<Vec<String>>().ok();
    let string = |name: &str| converter.getattr(name).ok()?.extract::<String>().ok();
    Some(match language {
        "CA" => Rule::Catalan,
        "DA" => Rule::Danish,
        "NL" => Rule::Dutch,
        "EN" => Rule::English,
        "EO" => Rule::Esperanto,
        "FR" => Rule::French,
        "FR_BE" | "FR_CH" => Rule::FrenchRegional,
        "DE" => Rule::German,
        "KO" => Rule::Korean,
        "NO" => Rule::Norwegian,
        "SL" => Rule::Slovenian,
        "ES" => Rule::Spanish,
        "SV" => Rule::Swedish,
        "KN" => Rule::Indic {
            vowel_signs: strings("modifiers")?,
            link: "ದ",
        },
        "TE" => Rule::Indic {
            vowel_signs: strings("modifiers")?,
            link: "ల",
        },
        "TG" => Rule::Tajik {
            low_words: strings("low_numwords")?,
        },
        "PT" | "PT_BR" => Rule::Portuguese {
            hundreds: read_hundreds(&converter.getattr("hundreds").ok()?)?,
            brazilian: language == "PT_BR",
        },
        "IS" if helper("pluralize") && helper("genderize") => Rule::Icelandic { words: Vec::new() },
        "RO" if helper("pluralize") && helper("inflect") => Rule::Romanian(Suffixes {
            mega: string("MEGA_SUFFIX")?,
            mega_plural: string("MEGA_SUFFIX_I")?,
            giga_plural: string("GIGA_SUFFIX_I")?,
        }),
        _ => return None,
    })
}

fn read_hundreds(table: &Bound<'_, PyAny>) -> Option<Vec<(u128, String)>> {
    let table = table.cast::<PyDict>().ok()?;
    table
        .iter()
        .map(|(digit, word)| Some((digit.extract().ok()?, word.extract().ok()?)))
        .collect()
}

fn read_engine(
    converter: &Bound<'_, PyAny>,
    cards: &Bound<'_, PyAny>,
    mut rule: Rule,
) -> Option<Engine> {
    let mut words = Vec::new();
    for entry in cards.call_method0("items").ok()?.try_iter().ok()? {
        let (value, text): (Bound<'_, PyAny>, String) = entry.ok()?.extract().ok()?;
        let value = value.cast_exact::<PyInt>().ok()?;
        if value.lt(0).ok()? {
            return None;
        }
        if let Ok(value) = value.extract::<u128>() {
            words.push(Part::new(text, value));
        }
    }
    if let Rule::Icelandic { words: known } = &mut rule {
        known.extend(words.iter().map(|word| word.value));
    }
    let limit = converter.getattr("MAXVAL").ok()?;
    let limit = limit.cast_exact::<PyInt>().ok()?;
    if limit.lt(0).ok()? {
        return None;
    }
    Engine::new(words, limit.extract().ok(), rule)
}

enum Number {
    Whole { magnitude: u128, negative: bool },
    Fraction(f64),
}

fn read_number(value: &Bound<'_, PyAny>) -> PyResult<Option<Number>> {
    if value.is_exact_instance_of::<PyInt>() || value.is_instance_of::<PyBool>() {
        return Ok(read_int(value));
    }
    if let Ok(value) = value.cast_exact::<PyFloat>() {
        let value = value.value();
        return Ok(if !value.is_finite() || value.abs() >= MAX_EXACT_FLOAT {
            None
        } else if value.fract() == 0.0 {
            Some(Number::Whole {
                magnitude: value.abs() as u128,
                negative: value < 0.0,
            })
        } else {
            Some(Number::Fraction(value))
        });
    }
    read_decimal(value)
}

fn read_int(value: &Bound<'_, PyAny>) -> Option<Number> {
    if let Ok(value) = value.extract::<i64>() {
        return Some(Number::Whole {
            magnitude: value.unsigned_abs().into(),
            negative: value < 0,
        });
    }
    let value = value.extract::<i128>().ok()?;
    Some(Number::Whole {
        magnitude: value.unsigned_abs(),
        negative: value < 0,
    })
}

fn read_decimal(value: &Bound<'_, PyAny>) -> PyResult<Option<Number>> {
    let py = value.py();
    let (decimal, context) = DECIMAL.get_or_try_init(py, || {
        let module = py.import("decimal")?;
        let class = module.getattr("Decimal")?.cast_into::<PyType>()?;
        PyResult::Ok((class.unbind(), module.getattr("getcontext")?.unbind()))
    })?;
    if !value.get_type().is(decimal)
        || !value.call_method0(intern!(py, "is_finite"))?.is_truthy()?
    {
        return Ok(None);
    }
    let adjusted: i64 = value.call_method0(intern!(py, "adjusted"))?.extract()?;
    let precision: i64 = context
        .bind(py)
        .call0()?
        .getattr(intern!(py, "prec"))?
        .extract()?;
    if adjusted >= precision {
        return Ok(None);
    }
    let whole = value.call_method0(intern!(py, "__int__"))?;
    if whole.eq(value)? {
        return Ok(read_int(&whole));
    }
    let number: f64 = value.call_method0(intern!(py, "__float__"))?.extract()?;
    let usable = number.is_finite() && number.abs() < MAX_EXACT_FLOAT && number.fract() != 0.0;
    Ok(usable.then_some(Number::Fraction(number)))
}

fn attribute(object: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> PyResult<Option<String>> {
    let Some(value) = object.getattr_opt(name)? else {
        return Ok(None);
    };
    Ok(value.extract().ok())
}

fn read_inflection(table: &Bound<'_, PyAny>, noun: u128, digit: u128) -> Option<Inflection> {
    let table = table.cast::<PyDict>().ok()?;
    let Some(words) = table.get_item(noun).ok()? else {
        return Some(Inflection::NotInflected);
    };
    let words = words.cast::<PyList>().ok()?;
    let word = words.get_item(usize::try_from(digit).ok()?).ok()?;
    Some(Inflection::Word(word.extract().ok()?))
}

fn write(
    converter: &Bound<'_, PyAny>,
    compiled: &Compiled,
    engine: &Engine,
    number: Number,
) -> PyResult<Option<String>> {
    let py = converter.py();
    if converter.getattr(intern!(py, "is_title"))?.is_truthy()? {
        return Ok(None);
    }
    let ordinal = match converter.getattr_opt(intern!(py, "ordflag"))? {
        Some(flag) => match flag.cast::<PyBool>() {
            Ok(flag) => flag.is_true(),
            Err(_) => return Ok(None),
        },
        None => false,
    };
    let gender_stem = attribute(converter, intern!(py, "gender_stem"))?.unwrap_or_default();
    let table = converter.getattr_opt(intern!(py, "numwords_inflections"))?;
    let live = Live {
        ordinal,
        gender_stem: &gender_stem,
        inflection: &|noun, digit| read_inflection(table.as_ref()?, noun, digit),
    };
    let minus = || -> PyResult<Option<String>> {
        let word = attribute(converter, intern!(py, "negword"))?;
        Ok(word.map(|word| format!("{} ", word.trim())))
    };
    match number {
        Number::Whole {
            magnitude,
            negative,
        } => {
            let Some(words) = engine.cardinal(magnitude, &live) else {
                return Ok(None);
            };
            if negative {
                return Ok(minus()?.map(|minus| minus + &words));
            }
            Ok(Some(words))
        }
        Number::Fraction(number) => {
            if !compiled.writes_decimals {
                return Ok(None);
            }
            let (Some(minus), Some(point)) =
                (minus()?, attribute(converter, intern!(py, "pointword"))?)
            else {
                return Ok(None);
            };
            let Some((text, places)) = engine.decimal(number, &minus, &point, &live) else {
                return Ok(None);
            };
            converter.setattr(intern!(py, "precision"), places)?;
            Ok(Some(text))
        }
    }
}

/// Writes `value` in words for `converter`, or returns `NotImplemented`.
#[pyfunction]
#[pyo3(signature = (converter, value, /))]
fn cardinal<'py>(
    converter: &Bound<'py, PyAny>,
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = converter.py();
    let unsupported = || py.NotImplemented().into_bound(py);
    let Some(cards) = converter.getattr_opt(intern!(py, "cards"))? else {
        return Ok(unsupported());
    };
    let Some(compiled) = cards.getattr_opt(intern!(py, "compiled"))? else {
        return Ok(unsupported());
    };
    let is_untouched = compiled.is(PyBool::new(py, false));
    let compiled = if is_untouched || compiled.is_none() {
        let compiled = Bound::new(py, Compiled::new(converter, &cards)?)?;
        cards.setattr(intern!(py, "compiled"), &compiled)?;
        compiled
    } else {
        compiled.cast_into::<Compiled>()?
    };
    let compiled = compiled.get();
    let Some(engine) = compiled.engine_for(converter) else {
        return Ok(unsupported());
    };
    let Some(number) = read_number(value)? else {
        return Ok(unsupported());
    };
    Ok(match write(converter, compiled, engine, number)? {
        Some(words) => PyString::new(py, &words).into_any(),
        None => unsupported(),
    })
}

#[pymodule(gil_used = false)]
fn _core(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<speller::Speller>()?;
    module.add_function(wrap_pyfunction!(cardinal, module)?)?;
    module.add_function(wrap_pyfunction!(home::is_home, module)?)
}
