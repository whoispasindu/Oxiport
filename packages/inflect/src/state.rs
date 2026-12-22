//! Reads the Python `engine` state and validates arguments for the Rust core.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PySet, PyString, PyType};

use crate::engine::{self, Count, Engine, Modes, Rule};
use crate::numbers::Style;

/// The `engine` class as the package defines it.
struct Original {
    class: Py<PyType>,
    contents: Py<PyAny>,
    size: usize,
    methods: Vec<(Py<PyString>, Py<PyAny>)>,
}

static ENGINE: PyOnceLock<Original> = PyOnceLock::new();
static ORIGINAL: AtomicBool = AtomicBool::new(false);
static KEYS: PyOnceLock<Vec<Py<PyString>>> = PyOnceLock::new();

const ENGINE_ATTRS: [&str; 11] = [
    "classical_dict",
    "persistent_count",
    "mill_count",
    "pl_sb_user_defined",
    "pl_sb_preserve_case",
    "pl_v_user_defined",
    "pl_adj_user_defined",
    "si_sb_user_defined",
    "A_a_user_defined",
    "thegender",
    "_engine__number_args",
];

/// The methods that other methods call, those for plurals first.
const METHODS: [&str; 5] = [
    "plural",
    "plural_noun",
    "plural_verb",
    "plural_adj",
    "number_to_words",
];

/// Which of [`METHODS`] the original's code would call.
#[derive(Clone, Copy)]
pub enum Calls {
    Nothing,
    Plurals,
    Numbers,
}

const GENDERS: [&str; 6] = [
    "neuter",
    "feminine",
    "masculine",
    "gender-neutral",
    "feminine or masculine",
    "masculine or feminine",
];

#[derive(Clone, Copy)]
pub struct Need {
    pub preserve: bool,
    pub nouns: bool,
    pub singulars: bool,
    pub verbs: bool,
    pub adjectives: bool,
    pub articles: bool,
}

const NONE: Need = Need {
    preserve: false,
    nouns: false,
    singulars: false,
    verbs: false,
    adjectives: false,
    articles: false,
};
pub const PLURAL: Need = Need {
    preserve: true,
    nouns: true,
    verbs: true,
    adjectives: true,
    ..NONE
};
pub const NOUN: Need = Need {
    preserve: true,
    nouns: true,
    ..NONE
};
pub const VERB: Need = Need {
    preserve: true,
    verbs: true,
    ..NONE
};
pub const ADJ: Need = Need {
    preserve: true,
    nouns: true,
    adjectives: true,
    ..NONE
};
pub const SINGULAR: Need = Need {
    preserve: true,
    singulars: true,
    ..NONE
};
pub const ARTICLE: Need = Need {
    articles: true,
    ..NONE
};

pub fn register(class: &Bound<'_, PyType>) -> PyResult<()> {
    let py = class.py();
    let contents = class.getattr(intern!(py, "__dict__"))?;
    let method = |name| {
        let name = PyString::intern(py, name);
        Ok((name.clone().unbind(), class.getattr(name)?.unbind()))
    };
    let original = Original {
        class: class.clone().unbind(),
        size: contents.len()?,
        contents: contents.unbind(),
        methods: METHODS.into_iter().map(method).collect::<PyResult<_>>()?,
    };
    ENGINE.get_or_init(py, || original);
    Ok(())
}

/// Tell whether the class has the package's own methods, as far as the called ones go.
fn is_own(class: &Bound<'_, PyType>, original: &Original, calls: Calls) -> PyResult<bool> {
    let py = class.py();
    if original.contents.bind(py).len()? != original.size {
        return Ok(false);
    }
    let methods = match calls {
        Calls::Nothing => &[],
        Calls::Plurals => original.methods.get(..4).unwrap_or_default(),
        Calls::Numbers => original.methods.get(4..).unwrap_or_default(),
    };
    for (name, method) in methods {
        if !class.getattr(name.bind(py))?.is(method) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn use_original() {
    ORIGINAL.store(true, Ordering::Relaxed);
}

pub fn engine_dict<'py>(obj: &Bound<'py, PyAny>, calls: Calls) -> Option<Bound<'py, PyDict>> {
    let py = obj.py();
    if ORIGINAL.load(Ordering::Relaxed) {
        return None;
    }
    let original = ENGINE.get(py)?;
    let class = original.class.bind(py);
    if !obj.get_type().is(class.as_any()) || !is_own(class, original, calls).ok()? {
        return None;
    }
    let dict = obj
        .getattr(intern!(py, "__dict__"))
        .ok()?
        .cast_into_exact::<PyDict>()
        .ok()?;
    if dict.len() != ENGINE_ATTRS.len() {
        return None;
    }
    let keys = KEYS.get_or_init(py, || {
        ENGINE_ATTRS
            .iter()
            .map(|key| PyString::intern(py, key).unbind())
            .collect()
    });
    for key in keys {
        if !dict.contains(key.bind(py)).ok()? {
            return None;
        }
    }
    Some(dict)
}

pub fn load<'py>(
    obj: &Bound<'py, PyAny>,
    need: Need,
) -> Option<(Engine, Option<Bound<'py, PyInt>>)> {
    let py = obj.py();
    let calls = if need.preserve {
        Calls::Plurals
    } else {
        Calls::Nothing
    };
    let dict = engine_dict(obj, calls)?;
    let modes = read_modes(py, &dict)?;
    let persistent = read_persistent(py, &dict)?;
    let default = persistent
        .as_ref()
        .map_or(Count::Unset, |n| ParsedCount::from_int(n, modes.zero).kind);
    let gender = read_gender(&dict.get_item(intern!(py, "thegender")).ok()??)?.to_owned();
    let engine = Engine {
        modes,
        default,
        gender,
        preserve: if need.preserve {
            read_preserve(py, &dict)?
        } else {
            Vec::new()
        },
        nouns: if need.nouns {
            read_rules(&dict, intern!(py, "pl_sb_user_defined"))?
        } else {
            Vec::new()
        },
        singulars: if need.singulars {
            read_rules(&dict, intern!(py, "si_sb_user_defined"))?
        } else {
            Vec::new()
        },
        verbs: if need.verbs {
            read_rules(&dict, intern!(py, "pl_v_user_defined"))?
        } else {
            Vec::new()
        },
        adjectives: if need.adjectives {
            read_rules(&dict, intern!(py, "pl_adj_user_defined"))?
        } else {
            Vec::new()
        },
        articles: if need.articles {
            read_rules(&dict, intern!(py, "A_a_user_defined"))?
        } else {
            Vec::new()
        },
    };
    Some((engine, persistent))
}

/// Leave the private attributes that `number_to_words` changes as the original does.
pub fn remember_number(
    dict: &Bound<'_, PyDict>,
    andword: &Bound<'_, PyAny>,
    zero: &Bound<'_, PyAny>,
    one: &Bound<'_, PyAny>,
    mill_count: Option<usize>,
) -> PyResult<()> {
    let py = dict.py();
    let args = PyDict::new(py);
    args.set_item(intern!(py, "andword"), andword)?;
    args.set_item(intern!(py, "zero"), zero)?;
    args.set_item(intern!(py, "one"), one)?;
    dict.set_item(intern!(py, "_engine__number_args"), args)?;
    match mill_count {
        Some(count) => dict.set_item(intern!(py, "mill_count"), count),
        None => Ok(()),
    }
}

fn read_bool(dict: &Bound<'_, PyDict>, key: &Bound<'_, PyString>) -> Option<bool> {
    Some(
        dict.get_item(key)
            .ok()??
            .cast_exact::<PyBool>()
            .ok()?
            .is_true(),
    )
}

fn read_modes(py: Python<'_>, dict: &Bound<'_, PyDict>) -> Option<Modes> {
    let raw = dict.get_item(intern!(py, "classical_dict")).ok()??;
    let modes = raw.cast_exact::<PyDict>().ok()?;
    if modes.len() != 6 {
        return None;
    }
    Some(Modes {
        all: read_bool(modes, intern!(py, "all"))?,
        zero: read_bool(modes, intern!(py, "zero"))?,
        herd: read_bool(modes, intern!(py, "herd"))?,
        names: read_bool(modes, intern!(py, "names"))?,
        persons: read_bool(modes, intern!(py, "persons"))?,
        ancient: read_bool(modes, intern!(py, "ancient"))?,
    })
}

fn read_persistent<'py>(
    py: Python<'py>,
    dict: &Bound<'py, PyDict>,
) -> Option<Option<Bound<'py, PyInt>>> {
    let raw = dict.get_item(intern!(py, "persistent_count")).ok()??;
    if raw.is_none() {
        return Some(None);
    }
    Some(Some(raw.cast_into_exact::<PyInt>().ok()?))
}

fn read_preserve(py: Python<'_>, dict: &Bound<'_, PyDict>) -> Option<Vec<String>> {
    let raw = dict.get_item(intern!(py, "pl_sb_preserve_case")).ok()??;
    let set = raw.cast_exact::<PySet>().ok()?;
    let mut words = Vec::with_capacity(set.len());
    for item in set.iter() {
        words.push(
            item.cast_exact::<PyString>()
                .ok()?
                .to_cow()
                .ok()?
                .into_owned(),
        );
    }
    Some(words)
}

fn plain_pattern(pattern: &str) -> bool {
    !pattern.is_empty()
        && pattern.len() <= 200
        && pattern
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'-')
}

fn read_rules(dict: &Bound<'_, PyDict>, key: &Bound<'_, PyString>) -> Option<Vec<Rule>> {
    let raw = dict.get_item(key).ok()??;
    let list = raw.cast_exact::<PyList>().ok()?;
    if list.is_empty() {
        return Some(Vec::new());
    }
    if list.len() % 2 != 0 {
        return None;
    }
    let mut rules = Vec::with_capacity(list.len() / 2);
    let mut items = list.iter();
    while let (Some(pat), Some(rep)) = (items.next(), items.next()) {
        let pattern = pat.cast_exact::<PyString>().ok()?.to_cow().ok()?;
        if !plain_pattern(&pattern) {
            return None;
        }
        let replacement = if rep.is_none() {
            None
        } else {
            let text = rep.cast_exact::<PyString>().ok()?.to_cow().ok()?;
            if text.is_empty() || !engine::plain(&text) || text.contains(['\\', '$']) {
                return None;
            }
            Some(text.into_owned())
        };
        rules.push(Rule {
            pattern: pattern.into_owned(),
            replacement,
        });
    }
    Some(rules)
}

pub fn read_gender(value: &Bound<'_, PyAny>) -> Option<&'static str> {
    let text = value.cast_exact::<PyString>().ok()?.to_cow().ok()?;
    GENDERS.into_iter().find(|&g| g == text.as_ref())
}

pub fn plain_text<'a>(value: &'a Bound<'_, PyAny>) -> Option<Cow<'a, str>> {
    let text = value.cast_exact::<PyString>().ok()?.to_cow().ok()?;
    (!text.is_empty() && engine::plain(&text)).then_some(text)
}

pub fn plain_str<'a>(value: &'a Bound<'_, PyAny>) -> Option<Cow<'a, str>> {
    let text = value.cast_exact::<PyString>().ok()?.to_cow().ok()?;
    engine::plain(&text).then_some(text)
}

pub fn str_plain(value: &Bound<'_, PyAny>) -> Option<String> {
    let text = value.str().ok()?.to_cow().ok()?.into_owned();
    engine::plain(&text).then_some(text)
}

fn is_count_one(text: &str) -> bool {
    matches!(
        text,
        "1" | "a" | "an" | "one" | "each" | "every" | "this" | "that"
    )
}

fn is_count_zero(text: &str) -> bool {
    text == "0"
        || text.eq_ignore_ascii_case("no")
        || text.eq_ignore_ascii_case("zero")
        || text.eq_ignore_ascii_case("nil")
}

#[derive(Clone, Copy)]
pub struct ParsedCount {
    pub kind: Count,
    pub zero: bool,
}

impl ParsedCount {
    const ONE: Self = Self {
        kind: Count::One,
        zero: false,
    };
    const MANY: Self = Self {
        kind: Count::Many,
        zero: false,
    };

    fn zero(zero_mode: bool) -> Self {
        Self {
            kind: if zero_mode { Count::One } else { Count::Many },
            zero: true,
        }
    }

    fn from_int(value: &Bound<'_, PyInt>, zero_mode: bool) -> Self {
        match value.extract::<i64>().ok() {
            Some(1) => Self::ONE,
            Some(0) => Self::zero(zero_mode),
            _ => Self::MANY,
        }
    }

    pub fn parse(count: &Bound<'_, PyAny>, engine: &Engine) -> Option<Self> {
        if count.is_none() {
            return Some(Self {
                kind: engine.default,
                zero: false,
            });
        }
        if count.cast_exact::<PyBool>().is_ok() {
            return Some(Self::MANY);
        }
        if let Ok(i) = count.cast_exact::<PyInt>() {
            return Some(Self::from_int(i, engine.modes.zero));
        }
        if let Ok(f) = count.cast_exact::<PyFloat>() {
            return Some(if f.value() == 1.0 {
                Self::ONE
            } else {
                Self::MANY
            });
        }
        let text = count.cast_exact::<PyString>().ok()?.to_cow().ok()?;
        if is_count_zero(&text) {
            return Some(Self::zero(engine.modes.zero));
        }
        Some(if is_count_one(&text) {
            Self::ONE
        } else {
            Self::MANY
        })
    }

    pub fn parse_no<'a>(
        count: &'a Bound<'_, PyAny>,
        persistent: Option<&Bound<'_, PyInt>>,
        zero_mode: bool,
    ) -> Option<(Self, Cow<'a, str>)> {
        if count.is_none() {
            return match persistent {
                Some(i) => Self::no_int(i, zero_mode),
                None => Some((Self::zero(zero_mode), Cow::Borrowed("no"))),
            };
        }
        if let Ok(b) = count.cast_exact::<PyBool>() {
            let shown = if b.is_true() { "True" } else { "False" };
            return Some((Self::MANY, Cow::Borrowed(shown)));
        }
        if let Ok(i) = count.cast_exact::<PyInt>() {
            return Self::no_int(i, zero_mode);
        }
        let text = count.cast_exact::<PyString>().ok()?.to_cow().ok()?;
        if is_count_zero(&text) {
            return Some((Self::zero(zero_mode), Cow::Borrowed("no")));
        }
        if !engine::plain(&text) {
            return None;
        }
        let parsed = if is_count_one(&text) {
            Self::ONE
        } else {
            Self::MANY
        };
        Some((parsed, text))
    }

    fn no_int<'a>(value: &Bound<'_, PyInt>, zero_mode: bool) -> Option<(Self, Cow<'a, str>)> {
        let parsed = Self::from_int(value, zero_mode);
        let shown = if parsed.zero {
            Cow::Borrowed("no")
        } else if parsed.kind == Count::One {
            Cow::Borrowed("1")
        } else {
            Cow::Owned(str_plain(value.as_any())?)
        };
        Some((parsed, shown))
    }
}

pub fn number_text<'a, 'py>(
    value: &'a Bound<'py, PyAny>,
) -> Option<(Cow<'a, str>, Option<&'a Bound<'py, PyInt>>)> {
    if let Ok(i) = value.cast_exact::<PyInt>() {
        return Some((Cow::Owned(str_plain(value)?), Some(i)));
    }
    if value.cast_exact::<PyFloat>().is_ok() {
        let text = str_plain(value)?;
        return (!text.contains(['e', 'E', 'i', 'n', 'I', 'N']))
            .then_some((Cow::Owned(text), None));
    }
    plain_text(value).map(|text| (text, None))
}

pub fn ordinal_text<'a>(value: &'a Bound<'_, PyAny>) -> Option<(Cow<'a, str>, bool)> {
    if value.cast_exact::<PyInt>().is_ok() {
        return Some((Cow::Owned(str_plain(value)?), true));
    }
    if let Ok(f) = value.cast_exact::<PyFloat>() {
        let number = f.value();
        if !number.is_finite() || number.fract() == 0.0 {
            return None;
        }
        let text = str_plain(value)?;
        return (!text.contains(['e', 'E'])).then_some((Cow::Owned(text), false));
    }
    plain_text(value).map(|text| (text, false))
}

fn parse_comma<'a>(value: &'a Bound<'_, PyAny>) -> Option<Cow<'a, str>> {
    if value.is_none() {
        return Some(Cow::Borrowed(""));
    }
    if let Ok(b) = value.cast_exact::<PyBool>() {
        return (!b.is_true()).then_some(Cow::Borrowed(""));
    }
    plain_str(value)
}

fn parse_decimal<'a>(value: &'a Bound<'_, PyAny>) -> Option<Option<Cow<'a, str>>> {
    if value.is_none() {
        return Some(None);
    }
    plain_text(value).map(Some)
}

pub struct NumberArgs<'a> {
    pub shown: Cow<'a, str>,
    pub wantlist: bool,
    pub group: u8,
    pub comma: Cow<'a, str>,
    pub andword: Cow<'a, str>,
    pub zero: Cow<'a, str>,
    pub one: Cow<'a, str>,
    pub decimal: Option<Cow<'a, str>>,
    pub over_threshold: bool,
}

impl<'a> NumberArgs<'a> {
    pub fn style(&self) -> Style<'_> {
        Style {
            group: self.group,
            comma: &self.comma,
            andword: &self.andword,
            zero: &self.zero,
            one: &self.one,
            decimal: self.decimal.as_deref(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn parse<'py>(
        num: &'a Bound<'py, PyAny>,
        wantlist: &'a Bound<'py, PyAny>,
        group: &'a Bound<'py, PyAny>,
        comma: &'a Bound<'py, PyAny>,
        andword: &'a Bound<'py, PyAny>,
        zero: &'a Bound<'py, PyAny>,
        one: &'a Bound<'py, PyAny>,
        decimal: &'a Bound<'py, PyAny>,
        threshold: &'a Bound<'py, PyAny>,
    ) -> Option<Self> {
        let (shown, num_int) = number_text(num)?;
        let wantlist = wantlist.cast_exact::<PyBool>().ok()?.is_true();
        let group = group.cast_exact::<PyInt>().ok()?.extract::<u8>().ok()?;
        if group > 3 {
            return None;
        }
        let comma = parse_comma(comma)?;
        let over_threshold = if threshold.is_none() {
            false
        } else {
            let limit = threshold
                .cast_exact::<PyInt>()
                .ok()?
                .extract::<i64>()
                .ok()?;
            let value = num_int?.extract::<i64>().ok()?;
            if value.unsigned_abs() > (1u64 << 53) {
                return None;
            }
            value > limit
        };
        Some(Self {
            shown,
            wantlist,
            group,
            comma,
            andword: plain_str(andword)?,
            zero: plain_str(zero)?,
            one: plain_str(one)?,
            decimal: parse_decimal(decimal)?,
            over_threshold,
        })
    }
}
